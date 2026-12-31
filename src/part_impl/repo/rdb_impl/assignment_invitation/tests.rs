#![allow(
    clippy::unwrap_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

// assignment_invitation_roundtrip_uses_testcontainer(CreateAssignmentInvitation, ListAssignmentInvitationInfos, MarkAssignmentInvitationUsed)(positive): assignment invitation repo creates, lists, and marks invitations used in an isolated PostgreSQL container.

use std::sync::{Arc, Mutex};

use diesel::connection::InstrumentationEvent;
use diesel_async::AsyncConnection as _;
use poprako_orchestra::nucl::Error as NuclError;
use poprako_orchestra::{Nucl, Run as _, Step as _};

use crate::config::repo::RepoConfig;
use crate::data::instr::assignment_invitation::JoinAssignmentInvitationInstr;
use crate::model::read::spec::assignment_invitation::AssignmentInvitationListSpec;
use crate::model::shared::user::UserToken;
use crate::model::write::assignment_invitation::AssignmentInvitationEntry;
use crate::model::write::member::MemberEntry;
use crate::part::nucl::ReptRead;
use crate::part::repo::oper::assignment_invitation::{
    CreateAssignmentInvitation, ListAssignmentInvitationInfos,
    MarkAssignmentInvitationUsed,
};
use crate::part::repo::oper::member::{CreateMember, GetMemberInfo};
use crate::part_impl::nucl::rdb_impl::RdbNucl;
use crate::part_impl::obj_dept::tests::rdb::ArtworkTestPool;
use crate::part_impl::obj_dept::{NormObjDept, RdbObjDeptProm};
use crate::part_impl::repo::RdbRepo;
use crate::part_impl::repo::rdb_impl::test_shared;
use crate::result::BaseError;
use crate::shared::RdbContext;
use crate::usecase::assignment as assignment_usecase;
use crate::usecase::assignment_invitation::join as assignment_invitation_usecase;
use crate::value::member::{MemberInclOpt, MemberWorkingState};
use crate::value::role::{RoleField, RoleMask};
use poprako_rdb_core::RdbCore;

const PREFIX: &str = "rdb-test-assignment-invitation-domain-";

/// Verifies the locks taken by invitation acceptance and its committed workload.
pub async fn accepting_invitation_locks_chapter_before_invitation(
    shared: RdbCore,
) {
    let fixture = test_shared::seed_chapter(&shared, PREFIX).await;

    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<ReptRead>::new(shared.clone());

    let roles = RoleMask::from(RoleField::TRANSLATOR);

    let member_entry = MemberEntry {
        id: [PREFIX, "member"].concat(),

        user_id: fixture.creator_form.id.clone(),
        user_nickname: fixture.creator_form.nickname,
        team_id: fixture.team_entry.id,

        roles,
    };

    let invitation_entry = AssignmentInvitationEntry {
        id: [PREFIX, "invitation"].concat(),
        chapter_id: fixture.chapter_info.id,
        inviter_id: fixture.creator_form.id.clone(),
        invitee_qid: fixture.creator_form.qid,
        code: [PREFIX, "code"].concat(),
        roles,
    };

    nucl.coord(async |context| {
        repo.step(
            context,
            &CreateMember {
                entry: &member_entry,
            },
        )
        .await?;

        repo.step(
            context,
            &CreateAssignmentInvitation {
                entry: &invitation_entry,
            },
        )
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    let obj_dept = NormObjDept::new(
        shared.clone(),
        ArtworkTestPool,
        RdbObjDeptProm::new(shared.clone()),
    );

    let lock_recording_nucl = LockRecordingNucl {
        nucl,
        locks: Arc::default(),
    };

    let token = UserToken {
        user_id: fixture.creator_form.id,
    };

    let instr = JoinAssignmentInvitationInstr {
        code: invitation_entry.code,
    };

    let assignment = assignment_invitation_usecase::join(
        (&lock_recording_nucl, &repo, &obj_dept),
        token.clone(),
        instr,
    )
    .await
    .unwrap();

    assert_eq!(
        *lock_recording_nucl.locks.lock().unwrap(),
        ["t_chapter", "t_assignment_invitation", "t_user (key share)"],
    );

    let member_info = repo
        .run(&GetMemberInfo {
            id: &member_entry.id,
            incls: &[MemberInclOpt::WorkingState],
        })
        .await
        .unwrap();

    assert_eq!(member_info.working_state, Some(MemberWorkingState::Busy));

    assignment_usecase::delete(
        (&lock_recording_nucl.nucl, &repo),
        token,
        assignment.id,
    )
    .await
    .unwrap();

    test_shared::cleanup(&shared, PREFIX).await.unwrap();
}

struct LockRecordingNucl {
    nucl: RdbNucl<ReptRead>,
    locks: Arc<Mutex<Vec<&'static str>>>,
}

impl Nucl for LockRecordingNucl {
    type Level = ReptRead;

    type Error = BaseError;

    type Context = RdbContext;

    async fn coord<F, T, E>(
        &self,
        step: F,
    ) -> Result<T, NuclError<BaseError, E>>
    where
        F: AsyncFnOnce(&mut RdbContext) -> Result<T, E> + Send,
        T: Send,
        E: Send,
    {
        let locks = Arc::clone(&self.locks);

        self.nucl
            .coord(async move |context| {
                context.conn().set_instrumentation(
                    move |event: InstrumentationEvent<'_>| {
                        let InstrumentationEvent::StartQuery { query, .. } =
                            event
                        else {
                            return;
                        };

                        let query = query.to_string();

                        if query.contains("FOR KEY SHARE")
                            && query.contains("FROM \"t_user\"")
                        {
                            locks.lock().unwrap().push("t_user (key share)");

                            return;
                        }

                        if !query.contains("FOR UPDATE") {
                            return;
                        }

                        let table =
                            ["t_chapter", "t_assignment_invitation", "t_user"]
                                .into_iter()
                                .find(|table| {
                                    query.contains(&format!("FROM \"{table}\""))
                                })
                                .unwrap_or("other");

                        locks.lock().unwrap().push(table);
                    },
                );

                let result = step(context).await;

                context
                    .conn()
                    .set_instrumentation(|_: InstrumentationEvent<'_>| ());

                result
            })
            .await
    }
}

/// Verifies assignment invitation roundtrip via testcontainers.
/// Verifies assignment invitation roundtrip via testcontainers.
/// # Panics
/// Panics if fixture setup fails or a scenario assertion is violated.
pub async fn assignment_invitation_roundtrip_uses_testcontainer(
    shared: RdbCore,
) {
    //
    test_shared::reset(&shared, PREFIX).await;

    let chapter_fixture = test_shared::seed_chapter(&shared, PREFIX).await;

    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<ReptRead>::new(shared.clone());

    let assignment_invitation_entry = AssignmentInvitationEntry {
        id: [PREFIX, "assignment-invitation"].concat(),
        chapter_id: chapter_fixture.chapter_info.id.clone(),
        inviter_id: chapter_fixture.creator_form.id.clone(),
        invitee_qid: [PREFIX, "invitee"].concat(),
        code: [PREFIX, "code"].concat(),
        roles: RoleMask::from(RoleField::REVIEWER),
    };

    nucl.coord(async |context| {
        //
        repo.step(
            context,
            &CreateAssignmentInvitation {
                entry: &assignment_invitation_entry,
            },
        )
        .await?;

        repo.step(
            context,
            &MarkAssignmentInvitationUsed {
                id: &assignment_invitation_entry.id,
            },
        )
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    let assignment_invitation_list_spec = AssignmentInvitationListSpec {
        chapter_id: chapter_fixture.chapter_info.id.clone(),
        is_pending: Some(false),
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
    };

    let assignment_invitation_infos = repo
        .run(&ListAssignmentInvitationInfos {
            spec: &assignment_invitation_list_spec,
        })
        .await
        .unwrap();

    assert_eq!(assignment_invitation_infos.len(), 1);

    assert!(
        !assignment_invitation_infos
            .as_slice()
            .first()
            .unwrap()
            .is_pending
    );

    test_shared::cleanup(&shared, PREFIX).await.unwrap();

    test_shared::assert_no_leftovers(&shared, PREFIX)
        .await
        .unwrap();
}

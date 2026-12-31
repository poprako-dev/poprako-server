#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

use poprako_orchestra::{Nucl as _, Run as _, Step as _};
use poprako_rdb_core::RdbCore;
use std::time::Duration;

use crate::config::repo::RepoConfig;
use crate::data::instr::assignment::{
    JoinChapterAssignmentInstr, UpdateAssignmentRolesInstr,
};
use crate::model::read::proj::member::MemberParticipationInfo;
use crate::model::read::spec::member::MemberListSpec;
use crate::model::shared::user::UserToken;
use crate::model::write::chapter::ChapterStageRepl;
use crate::model::write::member::MemberEntry;
use crate::part::nucl::ReptRead;
use crate::part::repo::oper::assignment::{
    CreateAssignment, DeleteAssignments,
};
use crate::part::repo::oper::chapter::{
    CreateChapter, GetChapterInfoExcluded, UpdateChapterStage,
};
use crate::part::repo::oper::member::{
    CreateMember, GetMemberInfo, ListMemberInfos, ListMemberParticipations,
};
use crate::part::repo::oper::team::CreateTeam;
use crate::part::repo::oper::user::GetUserInfoExcluded;
use crate::part_impl::nucl::rdb_impl::RdbNucl;
use crate::part_impl::repo::RdbRepo;
use crate::part_impl::repo::rdb_impl::test_shared::{self, ChapterFixture};
use crate::result::BaseError;
use crate::shape::write::assignment::AssignmentEntryShape;
use crate::shape::write::chapter::ChapterEntryShape;
use crate::usecase::assignment as assignment_usecase;
use crate::usecase::assignment::update_roles as assignment_role_usecase;
use crate::value::chapter::mask::StageMask;
use crate::value::chapter::stage::{Stage, StagePhase};
use crate::value::member::{MemberInclOpt, MemberWorkingState};
use crate::value::pagination::PubListLimit;
use crate::value::role::{RoleField, RoleMask};

const PREFIX: &str = "rdb-test-member-work-";

/// Exercises workload scoping and completion through the real member repository.
pub async fn member_work_state_and_participations_follow_team_and_stage_state(
    shared: RdbCore,
) {
    let fixture = test_shared::seed_chapter(&shared, PREFIX).await;

    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<ReptRead>::new(shared.clone());

    let (member_id, other_member_id) =
        seed_members(&repo, &nucl, &fixture).await;

    assert_workload_scope(
        &repo,
        fixture.creator_form.id.clone(),
        &member_id,
        &other_member_id,
    )
    .await;

    assert_assignment_mutations(&repo, &nucl, &fixture, &member_id).await;

    assert_role_completion(&repo, &nucl, &member_id, &fixture.chapter_info.id)
        .await;

    test_shared::cleanup(&shared, PREFIX).await.unwrap();
}

async fn seed_members(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    fixture: &ChapterFixture,
) -> (String, String) {
    let other_team =
        test_shared::form::team_entry("rdb-test-member-work-other-");

    repo.run(&CreateTeam { entry: &other_team }).await.unwrap();

    let member_entry = MemberEntry {
        id: [PREFIX, "member"].concat(),

        user_id: fixture.creator_form.id.clone(),
        user_nickname: fixture.creator_form.nickname.clone(),
        team_id: fixture.team_entry.id.clone(),

        roles: worker_roles(),
    };

    let other_member_entry = MemberEntry {
        id: [PREFIX, "other-member"].concat(),
        team_id: other_team.id,
        ..member_entry.clone()
    };

    let assignment_entry = AssignmentEntryShape {
        id: [PREFIX, "assignment"].concat(),
        chapter_id: &fixture.chapter_info.id,
        user_id: &fixture.creator_form.id,
        roles: worker_roles(),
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
            &CreateMember {
                entry: &other_member_entry,
            },
        )
        .await?;

        repo.step(
            context,
            &CreateAssignment {
                entry: &assignment_entry,
            },
        )
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    (member_entry.id, other_member_entry.id)
}

fn worker_roles() -> RoleMask {
    RoleMask::from(RoleField::TRANSLATOR)
        .union(RoleMask::from(RoleField::PROOFREADER))
}

async fn assert_assignment_mutations(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    fixture: &ChapterFixture,
    member_id: &str,
) {
    let chapter_id = &fixture.chapter_info.id;

    let token = UserToken {
        user_id: fixture.creator_form.id.clone(),
    };

    let translated = fixture
        .chapter_info
        .stages
        .try_set_phase(Stage::Translate, StagePhase::Completed)
        .unwrap();

    update_stages(repo, nucl, chapter_id, translated).await;

    let edit = UpdateAssignmentRolesInstr {
        chapter_id: chapter_id.clone(),
        user_id: token.user_id.clone(),
        roles: RoleMask::from(RoleField::TRANSLATOR),
    };

    assignment_role_usecase::update_roles((nucl, repo), token.clone(), edit)
        .await
        .unwrap();

    assert_working_state(repo, member_id, MemberWorkingState::Idle).await;

    assert!(participations(repo, member_id, true).await.is_empty());

    let proofreader = RoleMask::from(RoleField::PROOFREADER);

    let first = assignment_usecase::join(
        (nucl, repo),
        token.clone(),
        JoinChapterAssignmentInstr {
            chapter_id: chapter_id.clone(),
            roles: proofreader,
        },
    )
    .await
    .unwrap();

    assert_working_state(repo, member_id, MemberWorkingState::Busy).await;

    let other_chapter_id = create_other_chapter(repo, nucl, fixture).await;

    let second = assignment_usecase::join(
        (nucl, repo),
        token.clone(),
        JoinChapterAssignmentInstr {
            chapter_id: other_chapter_id,
            roles: proofreader,
        },
    )
    .await
    .unwrap();

    assignment_usecase::delete((nucl, repo), token.clone(), first.id)
        .await
        .unwrap();

    assert_working_state(repo, member_id, MemberWorkingState::Busy).await;

    let remaining = participations(repo, member_id, false).await;

    assert_eq!(remaining.len(), 1);

    assert_eq!(remaining.first().unwrap().assignment_id, second.id);

    assignment_usecase::delete((nucl, repo), token.clone(), second.id)
        .await
        .unwrap();

    assert_working_state(repo, member_id, MemberWorkingState::Idle).await;

    assert!(participations(repo, member_id, false).await.is_empty());

    let reopened_id =
        join_while_profile_locked(repo, nucl, &token, chapter_id).await;

    assert_committed_delete_visibility(
        repo,
        nucl,
        member_id,
        chapter_id,
        &reopened_id,
    )
    .await;

    let restored_entry = AssignmentEntryShape {
        id: [PREFIX, "assignment"].concat(),
        chapter_id,
        user_id: &token.user_id,
        roles: worker_roles(),
    };

    nucl.coord(async |context| {
        repo.step(
            context,
            &CreateAssignment {
                entry: &restored_entry,
            },
        )
        .await
    })
    .await
    .unwrap();
}

async fn join_while_profile_locked(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    token: &UserToken,
    chapter_id: &str,
) -> String {
    nucl.coord(async |context| {
        repo.step(context, &GetUserInfoExcluded { id: &token.user_id })
            .await?;

        let instr = JoinChapterAssignmentInstr {
            chapter_id: chapter_id.into(),
            roles: worker_roles(),
        };

        let assignment = tokio::time::timeout(
            Duration::from_secs(2),
            assignment_usecase::join((nucl, repo), token.clone(), instr),
        )
        .await
        .unwrap()?;

        Ok::<_, BaseError>(assignment.id)
    })
    .await
    .unwrap()
}

async fn create_other_chapter(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    fixture: &ChapterFixture,
) -> String {
    let entry = ChapterEntryShape {
        index: 1,
        is_pinned: false,
        ..test_shared::form::chapter_entry(
            "rdb-test-member-work-other-",
            &fixture.comic_info,
            &fixture.creator_form,
        )
    };

    nucl.coord(async |context| {
        repo.step(context, &CreateChapter { entry: &entry }).await
    })
    .await
    .unwrap()
    .id
}

async fn assert_committed_delete_visibility(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    member_id: &str,
    chapter_id: &str,
    assignment_id: &str,
) {
    nucl.coord(async |context| {
        repo.step(
            context,
            &GetChapterInfoExcluded {
                id: chapter_id,
                incls: &[],
            },
        )
        .await?;

        repo.step(context, &DeleteAssignments::Id { id: assignment_id })
            .await?;

        tokio::time::timeout(Duration::from_secs(2), async {
            assert_working_state(repo, member_id, MemberWorkingState::Busy)
                .await;

            let open = participations(repo, member_id, true).await;

            assert_eq!(open.len(), 1);

            assert_eq!(open.first().unwrap().assignment_id, assignment_id);
        })
        .await
        .unwrap();

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    assert_working_state(repo, member_id, MemberWorkingState::Idle).await;

    assert!(participations(repo, member_id, true).await.is_empty());
}

async fn assert_working_state(
    repo: &RdbRepo,
    member_id: &str,
    expected: MemberWorkingState,
) {
    let member = repo
        .run(&GetMemberInfo {
            id: member_id,
            incls: &[MemberInclOpt::WorkingState],
        })
        .await
        .unwrap();

    assert_eq!(member.working_state, Some(expected));
}

async fn assert_workload_scope(
    repo: &RdbRepo,
    owner_id: String,
    member_id: &str,
    other_member_id: &str,
) {
    let spec = MemberListSpec::User {
        owner_id,
        incl: vec![MemberInclOpt::WorkingState],
        offset: 0,
        limit: PubListLimit::new(10).unwrap(),
    };

    let members = repo
        .run(&ListMemberInfos::Spec { spec: &spec })
        .await
        .unwrap();

    assert_eq!(members.len(), 2);

    assert!(members.iter().any(|member| {
        member.id == member_id
            && member.working_state == Some(MemberWorkingState::Busy)
    }));

    assert!(members.iter().any(|member| {
        member.id == other_member_id
            && member.working_state == Some(MemberWorkingState::Idle)
    }));

    assert!(
        participations(repo, other_member_id, false)
            .await
            .is_empty()
    );
}

async fn assert_role_completion(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    member_id: &str,
    chapter_id: &str,
) {
    let translated = StageMask::try_from(0u32)
        .unwrap()
        .try_set_phase(Stage::Translate, StagePhase::Completed)
        .unwrap();

    update_stages(repo, nucl, chapter_id, translated).await;

    let open = participations(repo, member_id, true).await;

    assert_eq!(open.len(), 1);

    let roles = &open.first().unwrap().roles;

    assert_eq!(roles.len(), 2);

    assert!(roles.iter().any(|role| {
        role.role == RoleField::TRANSLATOR && role.completed_at.is_some()
    }));

    assert!(roles.iter().any(|role| {
        role.role == RoleField::PROOFREADER && role.completed_at.is_none()
    }));

    let proofread = translated
        .try_set_phase(Stage::Proofread, StagePhase::Completed)
        .unwrap();

    update_stages(repo, nucl, chapter_id, proofread).await;

    assert!(participations(repo, member_id, true).await.is_empty());

    let published = translated
        .try_set_phase(Stage::Publish, StagePhase::Completed)
        .unwrap();

    update_stages(repo, nucl, chapter_id, published).await;

    let closed = participations(repo, member_id, false).await;

    let proofreader = closed
        .first()
        .unwrap()
        .roles
        .iter()
        .find(|role| role.role == RoleField::PROOFREADER)
        .unwrap();

    assert!(proofreader.completed_at.is_some());

    let idle = repo
        .run(&GetMemberInfo {
            id: member_id,
            incls: &[MemberInclOpt::WorkingState],
        })
        .await
        .unwrap();

    assert_eq!(idle.working_state, Some(MemberWorkingState::Idle));

    assert!(participations(repo, member_id, true).await.is_empty());
}

async fn update_stages(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    chapter_id: &str,
    stages: StageMask,
) {
    let update = ChapterStageRepl {
        id: chapter_id.into(),
        stages,
    };

    nucl.coord(async |context| {
        repo.step(context, &UpdateChapterStage { update: &update })
            .await
    })
    .await
    .unwrap();
}

async fn participations(
    repo: &RdbRepo,
    member_id: &str,
    unfinished_only: bool,
) -> Vec<MemberParticipationInfo> {
    repo.run(&ListMemberParticipations {
        member_id,
        unfinished_only,
        offset: 0,
        limit: PubListLimit::new(10).unwrap(),
    })
    .await
    .unwrap()
}

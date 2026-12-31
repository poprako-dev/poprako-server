#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

/// Tests for the member workload queries.
pub mod work;

// member_roundtrip_uses_testcontainer(MemberRepo)(positive): member repo creates, lists, fetches, and updates roles in an isolated PostgreSQL container.
// concurrent_admin_role_removals_are_serialized(MemberRepo)(concurrency): overlapping admin removals leave one admin and surface one retryable conflict.

use super::*;

use std::sync::Arc;
use std::time::Duration;

use poprako_orchestra::{Nucl as _, OperStep as _, Step as _};
use tokio::sync::{Semaphore, mpsc};

use poprako_rdb_core::RdbCore;

use crate::complex::member as member_complex;
use crate::config::repo::RepoConfig;
use crate::model::read::spec::member::MemberListSpec;
use crate::model::write::member::{MemberEntry, MemberRoleRepl};
use crate::model::write::user::UserEntry;
use crate::part::nucl::{ReptRead, Serial};
use crate::part::repo::oper::member::{
    CreateMember, DeleteMemberTags, GetMemberInfo, ListMemberInfos,
    UpdateMember, UpsertMemberTags,
};
use crate::part::repo::oper::user::{GetUserInfo, UpdateUser};
use crate::part_impl::nucl::rdb_impl::RdbNucl;
use crate::part_impl::repo::RdbRepo;
use crate::part_impl::repo::rdb_impl::test_shared;
use crate::result::BaseError;
use crate::shared::test_rdb::start;
use crate::value::member::MemberInclOpt;
use crate::value::role::{RoleField, RoleMask};

const PREFIX: &str = "rdb-test-member-domain-";

// Persist both administrators before the concurrent snapshot reads begin.
async fn create_admin_members(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    first_member_entry: &MemberEntry,
    second_member_entry: &MemberEntry,
) {
    nucl.coord(async |context| {
        //
        repo.step(
            context,
            &CreateMember {
                entry: first_member_entry,
            },
        )
        .await?;

        repo.step(
            context,
            &CreateMember {
                entry: second_member_entry,
            },
        )
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();
}

// Verify membership activity projections reflect a touched owning user.
async fn verify_member_activity(
    repo: &RdbRepo,
    member_id: &str,
    user_id: &str,
) {
    repo.run(&UpdateUser::TouchLastActive { id: user_id })
        .await
        .unwrap();

    let touched_user_info =
        repo.run(&GetUserInfo { id: user_id }).await.unwrap();

    let touched_member_info = repo
        .run(&GetMemberInfo {
            id: member_id,
            incls: &[],
        })
        .await
        .unwrap();

    assert_eq!(
        touched_member_info.user_last_active_at,
        touched_user_info.last_active_at
    );
}

/// Verifies member roundtrip via testcontainers.
/// # Panics
/// Panics if fixture setup fails or a scenario assertion is violated.
pub async fn member_roundtrip_uses_testcontainer(shared: RdbCore) {
    //
    test_shared::reset(&shared, PREFIX).await;

    let team_fixture = test_shared::seed_user_and_team(&shared, PREFIX).await;

    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<ReptRead>::new(shared.clone());

    let admin_role = RoleMask::from(RoleField::ADMIN);

    let member_role = RoleMask::from(RoleField::TRANSLATOR);

    let entry = MemberEntry {
        id: [PREFIX, "member"].concat(),
        user_id: team_fixture.user_entry.id.clone(),
        user_nickname: team_fixture.user_entry.nickname.clone(),
        team_id: team_fixture.team_entry.id.clone(),
        roles: admin_role,
    };

    nucl.coord(async |context| {
        //
        repo.step(context, &CreateMember { entry: &entry }).await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    verify_member_activity(&repo, &entry.id, &team_fixture.user_entry.id).await;

    let member_list_spec = MemberListSpec::Team {
        team_id: team_fixture.team_entry.id.clone(),
        fuzzy_nickname: Some("RDB".into()),
        qid: None,
        role: Some(RoleField::ADMIN),
        incl: vec![MemberInclOpt::User],
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
    };

    let member_infos = repo
        .run(&ListMemberInfos::Spec {
            spec: &member_list_spec,
        })
        .await
        .unwrap();

    assert_eq!(member_infos.len(), 1);

    assert_eq!(
        member_infos
            .as_slice()
            .first()
            .unwrap()
            .user
            .as_ref()
            .unwrap()
            .id,
        team_fixture.user_entry.id
    );

    verify_member_qid_filter(
        &repo,
        &team_fixture.team_entry.id,
        &team_fixture.user_entry.id,
        &team_fixture.user_entry.qid,
    )
    .await;

    let member_role_update = MemberRoleRepl {
        id: entry.id.clone(),
        roles: member_role,
    };

    nucl.coord(async |context| {
        //

        repo.step(
            context,
            &UpdateMember::Role {
                update: &member_role_update,
            },
        )
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    let member_info = repo
        .run(&GetMemberInfo {
            id: &entry.id,
            incls: &[MemberInclOpt::User],
        })
        .await
        .unwrap();

    assert_eq!(member_info.roles, member_role);

    test_shared::cleanup(&shared, PREFIX).await.unwrap();

    test_shared::assert_no_leftovers(&shared, PREFIX)
        .await
        .unwrap();
}

// Verify exact qid filtering returns the matching member and no rows for a
// missing qid.
async fn verify_member_qid_filter(
    repo: &RdbRepo,
    team_id: &str,
    user_id: &str,
    qid: &str,
) {
    //
    let qid_member_list_spec = MemberListSpec::Team {
        team_id: team_id.into(),
        fuzzy_nickname: None,
        qid: Some(qid.into()),
        role: None,
        incl: Vec::new(),
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
    };

    let qid_member_infos = repo
        .run(&ListMemberInfos::Spec {
            spec: &qid_member_list_spec,
        })
        .await
        .unwrap();

    assert_eq!(qid_member_infos.len(), 1);

    assert_eq!(qid_member_infos.first().unwrap().user_id, user_id);

    let missing_qid_member_list_spec = MemberListSpec::Team {
        team_id: team_id.into(),
        fuzzy_nickname: None,
        qid: Some("missing-qid".into()),
        role: None,
        incl: Vec::new(),
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
    };

    let missing_qid_member_infos = repo
        .run(&ListMemberInfos::Spec {
            spec: &missing_qid_member_list_spec,
        })
        .await
        .unwrap();

    assert!(missing_qid_member_infos.is_empty());
}

/// Verifies concurrent admin removals preserve one team administrator.
/// # Panics
/// Panics if fixture setup fails or a scenario assertion is violated.
pub async fn concurrent_admin_role_removals_are_serialized(shared: RdbCore) {
    //
    test_shared::reset(&shared, PREFIX).await;

    let team_fixture = test_shared::seed_user_and_team(&shared, PREFIX).await;

    let second_user_entry = UserEntry {
        id: [PREFIX, "second-user"].concat(),
        qid: [PREFIX, "second-qid"].concat(),
        nickname: "RDB second admin".into(),
        password_hash: "password-hash".into(),
    };

    test_shared::create_user(&shared, &second_user_entry).await;

    let first_member_entry = MemberEntry {
        id: [PREFIX, "first-admin-member"].concat(),
        user_id: team_fixture.user_entry.id.clone(),
        user_nickname: team_fixture.user_entry.nickname.clone(),
        team_id: team_fixture.team_entry.id.clone(),
        roles: RoleMask::from(RoleField::ADMIN),
    };

    let second_member_entry = MemberEntry {
        id: [PREFIX, "second-admin-member"].concat(),
        user_id: second_user_entry.id,
        user_nickname: second_user_entry.nickname,
        team_id: team_fixture.team_entry.id.clone(),
        roles: RoleMask::from(RoleField::ADMIN),
    };

    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<ReptRead>::new(shared.clone());

    create_admin_members(
        &repo,
        &nucl,
        &first_member_entry,
        &second_member_entry,
    )
    .await;

    let (ready_sink, mut ready_stream) = mpsc::channel(2);

    let write_permits = Arc::new(Semaphore::new(0));

    let first_removal = tokio::spawn(remove_admin_role_after_read(
        shared.clone(),
        team_fixture.team_entry.id.clone(),
        first_member_entry.id.clone(),
        ready_sink.clone(),
        Arc::clone(&write_permits),
    ));

    let second_removal = tokio::spawn(remove_admin_role_after_read(
        shared.clone(),
        team_fixture.team_entry.id.clone(),
        second_member_entry.id.clone(),
        ready_sink,
        Arc::clone(&write_permits),
    ));

    tokio::time::timeout(Duration::from_secs(10), async {
        ready_stream
            .recv()
            .await
            .expect("first transaction must report its completed read");

        ready_stream
            .recv()
            .await
            .expect("second transaction must report its completed read");
    })
    .await
    .expect("both transactions must complete their reads");

    write_permits.add_permits(2);

    let (first_outcome, second_outcome) =
        tokio::join!(first_removal, second_removal);

    let first_outcome =
        first_outcome.expect("first transaction task must join");

    let second_outcome =
        second_outcome.expect("second transaction task must join");

    let outcomes = [first_outcome, second_outcome];

    assert_eq!(outcomes.iter().filter(|outcome| outcome.is_ok()).count(), 1);

    let error = outcomes
        .into_iter()
        .find_map(Result::err)
        .expect("one concurrent admin removal must fail");

    assert!(matches!(error, BaseError::Retryable { .. }));

    let member_list_spec = MemberListSpec::Team {
        team_id: team_fixture.team_entry.id,
        fuzzy_nickname: None,
        qid: None,
        role: Some(RoleField::ADMIN),
        incl: Vec::new(),
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
    };

    let admin_member_infos = repo
        .run(&ListMemberInfos::Spec {
            spec: &member_list_spec,
        })
        .await
        .unwrap();

    assert_eq!(admin_member_infos.len(), 1);

    test_shared::cleanup(&shared, PREFIX).await.unwrap();

    test_shared::assert_no_leftovers(&shared, PREFIX)
        .await
        .unwrap();
}

// Removes one admin role after the test releases both completed reads.
async fn remove_admin_role_after_read(
    shared: RdbCore,
    team_id: String,
    member_id: String,
    ready_sink: mpsc::Sender<()>,
    write_permits: Arc<Semaphore>,
) -> Result<(), BaseError> {
    //
    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<Serial>::new(shared);

    nucl.coord(async move |context| {
        //
        let member_list_spec = MemberListSpec::Team {
            team_id,
            fuzzy_nickname: None,
            qid: None,
            role: None,
            incl: Vec::new(),
            offset: 0,
            limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
        };

        let member_infos = ListMemberInfos::Spec {
            spec: &member_list_spec,
        }
        .step_on(&repo, context)
        .await?;

        let subject_member_info = member_infos
            .iter()
            .find(|member_info| member_info.id == member_id)
            .expect("subject admin member must exist");

        let roles = RoleMask::from(RoleField::REVIEWER);

        assert!(member_complex::team_has_admin_after_role_update(
            &member_infos,
            subject_member_info,
            roles,
        ));

        ready_sink
            .send(())
            .await
            .expect("test read coordinator must remain available");

        write_permits
            .acquire()
            .await
            .expect("test write coordinator must remain available")
            .forget();

        let member_role_update = MemberRoleRepl {
            id: member_id,
            roles,
        };

        UpdateMember::Role {
            update: &member_role_update,
        }
        .step_on(&repo, context)
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .map_err(Into::into)
}

// Verify ordered array replacement, optional reads, and idempotent clearing.
#[tokio::test]
#[serial_test::serial(repo_rdb)]
async fn member_tags_roundtrip_uses_testcontainer() {
    let test_rdb = start().await;

    let shared = test_rdb.core();

    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<ReptRead>::new(shared.clone());

    let team = test_shared::seed_user_and_team(&shared, PREFIX).await;

    let entry = MemberEntry {
        id: [PREFIX, "tags"].concat(),
        user_id: team.user_entry.id,
        user_nickname: team.user_entry.nickname,
        team_id: team.team_entry.id,
        roles: RoleMask::from(RoleField::TRANSLATOR),
    };

    nucl.coord(async |context| {
        repo.step(context, &CreateMember { entry: &entry }).await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    let id = &entry.id;

    let tags = vec!["A,B".to_owned(), "日语".to_owned(), "a,b".to_owned()];

    nucl.coord(async |context| {
        repo.step(
            context,
            &UpsertMemberTags {
                id,
                tags: &["old".into()],
            },
        )
        .await?;

        repo.step(context, &UpsertMemberTags { id, tags: &tags })
            .await
    })
    .await
    .unwrap();

    let plain = repo.run(&GetMemberInfo { id, incls: &[] }).await.unwrap();

    assert!(plain.tags.is_none());

    let incls = &[MemberInclOpt::Tags];

    let tagged = repo.run(&GetMemberInfo { id, incls }).await.unwrap();

    assert_eq!(tagged.tags, Some(tags));

    nucl.coord(async |context| {
        repo.step(context, &DeleteMemberTags { id }).await?;

        repo.step(context, &DeleteMemberTags { id }).await
    })
    .await
    .unwrap();

    let cleared = repo.run(&GetMemberInfo { id, incls }).await.unwrap();

    assert_eq!(cleared.tags, Some(Vec::new()));
}

#![allow(
    clippy::unwrap_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

// list_infos(list_infos)(positive): reviewer should list chapter invitations.
// list_infos(list_infos)(negative): non-reviewer should be rejected.
// create(create)(positive): reviewer should create a pending assignment invitation.
// create(create)(negative): invitee with existing assignment should be rejected.
// delete(delete)(positive): reviewer should delete an invitation.
// delete(delete)(negative): non-reviewer should be rejected without deleting invitation.
// join(join)(positive): invited user should create assignment and consume invitation.
// join(join)(positive): invited user should merge roles into existing assignment.
// join(join)(negative): mismatched user qid should be rejected without consuming invitation.

mod create;
mod extra;
mod list;
mod readonly;

use super::*;

use crate::data::instr::assignment_invitation::{
    CreateAssignmentInvitationInstr, JoinAssignmentInvitationInstr,
    ListAssignmentInvitationInfosInstr,
};
use crate::model::read::proj::assignment::AssignmentInfo;
use crate::model::read::proj::assignment_invitation::AssignmentInvitationInfo;
use crate::model::read::proj::chapter::ChapterInfo;
use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::proj::member::MemberInfo;
use crate::model::read::proj::team::TeamInfo;
use crate::model::read::proj::user::{UserCredential, UserInfo};
use crate::model::read::proj::workset::WorksetInfo;
use crate::model::shared::user::UserToken;
use crate::part::prom::payload::PromPayload;
use crate::part::prom::payload::invitation::InvitationPayload;
use crate::part_impl::repo::mock_impl::Mock;
use crate::result::ExpectedVariant;
use crate::test_util::{assert_expected_variant, now};
use crate::value::chapter::mask::StageMask;
use crate::value::chapter::stage::{Stage, StagePhase};
use crate::value::role::{RoleField, RoleMask};

// Build a token fixture for invitation test requests.
fn token(user_id: &str) -> UserToken {
    // Build a caller token for assignment-invitation API tests.
    UserToken {
        user_id: user_id.into(),
    }
}

// Build a stable credential fixture for authentication setup.
fn credential(user_id: &str) -> UserCredential {
    // Build a credential fixture with fixed digest for login assertions.
    UserCredential {
        user_id: user_id.into(),
        password_hash: "hash".into(),
    }
}

// Build a user fixture used by invitation creator/invitee flows.
fn user(id: &str, qid: &str, nickname: &str) -> UserInfo {
    //
    // Build a minimal user fixture used by invitation creator/invitee paths.
    let time = now();

    UserInfo {
        id: id.into(),
        qid: qid.into(),
        nickname: nickname.into(),
        is_sadmin: false,
        last_active_at: time,
        created_at: time,
        updated_at: time,
    }
}

// Build a team fixture used as owner context for invitations.
fn team(id: &str) -> TeamInfo {
    //
    // Build a team fixture used as ownership anchor for invitations.
    let time = now();

    TeamInfo {
        id: id.into(),
        name: id.into(),
        description: "description".into(),
        created_at: time,
        updated_at: time,
    }
}

// Build a workset fixture with fixed team ownership.
fn workset(id: &str, team_id: &str) -> WorksetInfo {
    //
    // Build a workset fixture shared by comic and chapter test entities.
    let time = now();

    WorksetInfo {
        id: id.into(),
        team_id: team_id.into(),
        index: 0,
        name: id.into(),
        description: None,
        comic_count: 0,
        created_at: time,
        updated_at: time,
    }
}

// Build a comic fixture attached to given workset.
fn comic(id: &str, workset_id: &str) -> ComicInfo {
    //
    // Build a comic fixture under the chosen workset.
    let time = now();

    ComicInfo {
        id: id.into(),
        workset_id: workset_id.into(),
        index: 0,
        title: id.into(),
        author: "author".into(),
        description: None,
        chapter_count: 1,
        creator_id: "creator-user".into(),
        workset: None,
        team: None,
        creator: None,
        tags: None,
        last_active_at: time,
        archived_at: None,
        created_at: time,
        updated_at: time,
    }
}

// Build a chapter fixture with an initialized stage mask.
fn chapter(id: &str, comic_id: &str) -> ChapterInfo {
    //
    // Build a chapter fixture for invitation lifecycle tests.
    let time = now();

    ChapterInfo {
        confirmed_artwork_ver: None,
        id: id.into(),
        comic_id: comic_id.into(),
        comic: None,
        is_pinned: true,
        index: 0,
        subtitle: "subtitle".into(),
        page_source_count: 0,
        total_unit_count: 0,
        translated_unit_count: 0,
        proofread_unit_count: 0,
        stages: StageMask::try_from(0u32).unwrap(),
        creator_id: "creator-user".into(),
        creator: None,
        created_at: time,
        updated_at: time,
    }
}

// Build a member fixture with deterministic role assignment.
fn member(user_id: &str, role_mask: RoleMask) -> MemberInfo {
    // Build a team member fixture with a stable role assignment.
    MemberInfo {
        id: ["member-", user_id].concat(),
        user_id: user_id.into(),
        user_nickname: user_id.into(),
        user_last_active_at: now(),
        team_id: "team--00000000001".into(),
        user: None,
        team: None,
        working_state: None,
        tags: None,
        roles: role_mask,
    }
}

// Build an assignment fixture for role-merge/duplication assertions.
fn assignment(
    chapter_id: &str,
    user_id: &str,
    role_mask: RoleMask,
) -> AssignmentInfo {
    //
    // Build an active assignment fixture for duplicate or merge-role assertions.
    let time = now();

    AssignmentInfo {
        id: ["assignment-", chapter_id, "-", user_id].concat(),
        chapter_id: chapter_id.into(),
        user_id: user_id.into(),
        user: None,
        chapter: None,
        roles: role_mask,
        created_at: time,
        updated_at: time,
    }
}

// Build a pending invitation fixture for list/create/join scenarios.
fn invitation(
    id: &str,
    invitee_qid: &str,
    role_mask: RoleMask,
) -> AssignmentInvitationInfo {
    //
    // Build an invitation fixture with deterministic code and role payload.
    let time = now();

    AssignmentInvitationInfo {
        id: id.into(),
        chapter_id: "chapter--00000000001".into(),
        inviter_id: "admin-user".into(),
        invitee_qid: invitee_qid.into(),
        code: "AINV123".into(),
        is_pending: true,
        roles: role_mask,
        created_at: time,
        updated_at: time,
    }
}

// Build a one-role mask for invitation payloads.
fn role(role_field: RoleField) -> RoleMask {
    // Build a single-role bitmask used by invitation payloads.
    RoleMask::from(role_field)
}

// Build list instr that fetch current pending invitation list.
fn list_data() -> ListAssignmentInvitationInfosInstr {
    ListAssignmentInvitationInfosInstr {
        chapter_id: "chapter--00000000001".into(),
        is_pending: Some(true),
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
    }
}

// Build create instr targeting a specific invitee qid.
fn create_data(invitee_qid: &str) -> CreateAssignmentInvitationInstr {
    CreateAssignmentInvitationInstr {
        chapter_id: "chapter--00000000001".into(),
        invitee_qid: invitee_qid.into(),
        roles: role(RoleField::TRANSLATOR),
    }
}

// Build join instr with a deterministic invitation code.
fn join_data() -> JoinAssignmentInvitationInstr {
    JoinAssignmentInvitationInstr {
        code: "\u{2003}AINV123\u{00a0}".into(),
    }
}

// Seed shared team/workset/comic/chapter references for all invitation tests.
fn seed_scope(mock: &Mock) {
    //
    mock.seed_team(team("team--00000000001"));

    mock.seed_workset(workset("workset--00000000001", "team--00000000001"));

    mock.seed_comic(comic("comic--00000000001", "workset--00000000001"));

    mock.seed_chapter(chapter("chapter--00000000001", "comic--00000000001"));
}

// Seed a chapter that is frozen because publishing has completed.
fn seed_published_scope(mock: &Mock) {
    //
    mock.seed_team(team("team--00000000001"));

    mock.seed_workset(workset("workset--00000000001", "team--00000000001"));

    mock.seed_comic(comic("comic--00000000001", "workset--00000000001"));

    let mut chapter_info =
        chapter("chapter--00000000001", "comic--00000000001");

    chapter_info.stages = chapter_info
        .stages
        .try_set_phase(Stage::Publish, StagePhase::Completed)
        .unwrap();

    mock.seed_chapter(chapter_info);
}

// Seed an administrator membership baseline used by invite/reject checks.
fn seed_admin(mock: &Mock) {
    mock.seed_member(member("admin-user", role(RoleField::ADMIN)));
}

#[tokio::test]
async fn list_infos_reviewer_lists_chapter_invitations() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    seed_admin(&mock);

    mock.seed_assignment_invitation(invitation(
        "invitation-1",
        "target-qid",
        role(RoleField::TRANSLATOR),
    ));

    let val = list_infos((&mock,), token("admin-user"), list_data())
        .await
        .unwrap();

    assert_eq!(val.len(), 1);

    assert_eq!(val.first().unwrap().id, "invitation-1");
}

#[tokio::test]
async fn create_existing_assignment_is_rejected() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    seed_admin(&mock);

    mock.seed_user(
        user("target-user", "target-qid", "Target"),
        credential("target-user"),
    );

    mock.seed_assignment(assignment(
        "chapter--00000000001",
        "target-user",
        role(RoleField::TRANSLATOR),
    ));

    let error = create(
        (&mock, &mock, &mock, &InvitationConfig::default()),
        token("admin-user"),
        create_data("target-qid"),
    )
    .await
    .err()
    .unwrap();

    assert_expected_variant(&error, ExpectedVariant::Args);

    assert!(mock.snapshot().assignment_invitations.is_empty());

    assert!(mock.snapshot().prom_records.is_empty());
}

#[tokio::test]
async fn delete_reviewer_deletes_invitation() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    seed_admin(&mock);

    mock.seed_assignment_invitation(invitation(
        "invitation-1",
        "target-qid",
        role(RoleField::TRANSLATOR),
    ));

    delete((&mock, &mock), token("admin-user"), "invitation-1".into())
        .await
        .unwrap();

    assert!(mock.snapshot().assignment_invitations.is_empty());
}

#[tokio::test]
async fn delete_non_reviewer_is_rejected() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    mock.seed_assignment_invitation(invitation(
        "invitation-1",
        "target-qid",
        role(RoleField::TRANSLATOR),
    ));

    let error =
        delete((&mock, &mock), token("normal-user"), "invitation-1".into())
            .await
            .err()
            .unwrap();

    assert_expected_variant(&error, ExpectedVariant::Perm);

    assert_eq!(mock.snapshot().assignment_invitations.len(), 1);
}

#[tokio::test]
async fn join_invited_user_creates_assignment_and_consumes_invitation() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    mock.seed_user(
        user("target-user", "target-qid", "Target"),
        credential("target-user"),
    );

    mock.seed_member(member("target-user", role(RoleField::TRANSLATOR)));

    mock.seed_assignment_invitation(invitation(
        "invitation-1",
        "target-qid",
        role(RoleField::TRANSLATOR),
    ));

    join::join((&mock, &mock, &mock), token("target-user"), join_data())
        .await
        .unwrap();

    let snapshot = mock.snapshot();

    assert_eq!(snapshot.assignments.len(), 1);

    assert_eq!(
        snapshot.assignments.first().unwrap().chapter_id,
        "chapter--00000000001"
    );

    assert_eq!(snapshot.assignments.first().unwrap().user_id, "target-user");

    assert_eq!(
        snapshot.assignments.first().unwrap().roles,
        role(RoleField::TRANSLATOR)
    );

    assert!(!snapshot.assignment_invitations.first().unwrap().is_pending);
}

#[tokio::test]
async fn join_existing_assignment_merges_roles() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    mock.seed_user(
        user("target-user", "target-qid", "Target"),
        credential("target-user"),
    );

    mock.seed_member(member(
        "target-user",
        role(RoleField::TRANSLATOR).union(role(RoleField::PROOFREADER)),
    ));

    mock.seed_assignment(assignment(
        "chapter--00000000001",
        "target-user",
        role(RoleField::TRANSLATOR),
    ));

    mock.seed_assignment_invitation(invitation(
        "invitation-1",
        "target-qid",
        role(RoleField::PROOFREADER),
    ));

    join::join((&mock, &mock, &mock), token("target-user"), join_data())
        .await
        .unwrap();

    let snapshot = mock.snapshot();

    assert_eq!(snapshot.assignments.len(), 1);

    assert!(
        snapshot
            .assignments
            .first()
            .unwrap()
            .roles
            .has_every_role(&[RoleField::TRANSLATOR, RoleField::PROOFREADER])
    );

    assert!(!snapshot.assignment_invitations.first().unwrap().is_pending);
}

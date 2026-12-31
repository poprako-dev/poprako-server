#![allow(
    clippy::unwrap_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

// create(create)(positive): proofreader creates and normalizes a team termbase.
// create(create)(positive): translator creates a team termbase.
// create(create)(negative): admin without a translation role cannot create a termbase.
// create(create)(negative): invalid scope is rejected without persistence.
// list_comic_infos(list_comic_infos)(positive): comic list inherits team bases and excludes sibling comic bases.
// list_comic_infos(list_comic_infos)(negative): comic list rejects a user outside the owning team before querying termbases.
// list_comic_infos(list_comic_infos)(positive): fuzzy name does not search descriptions.
// delete(delete)(positive): deleting a termbase removes all child terms.

use super::*;

use time::OffsetDateTime;

use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::proj::member::MemberInfo;
use crate::model::read::proj::term::TermInfo;
use crate::model::read::proj::termbase::TermbaseInfo;
use crate::model::read::proj::workset::WorksetInfo;
use crate::part_impl::repo::mock_impl::Mock;
use crate::result::ExpectedVariant;
use crate::test_util::fixture::team;
use crate::test_util::{assert_expected_message, assert_expected_variant};
use crate::value::role::{RoleField, RoleMask};

fn token(user_id: &str) -> UserToken {
    // Build a token fixture used for termbase ownership checks.
    UserToken {
        user_id: user_id.into(),
    }
}

fn member(user_id: &str, team_id: &str, roles: RoleMask) -> MemberInfo {
    // Build a team member fixture with role perms.
    MemberInfo {
        id: ["member-", user_id, "-", team_id].concat(),
        user_id: user_id.into(),
        user_nickname: user_id.into(),
        user_last_active_at: OffsetDateTime::now_utc(),
        team_id: team_id.into(),
        user: None,
        team: None,
        working_state: None,
        tags: None,
        roles,
    }
}

fn workset(id: &str, team_id: &str) -> WorksetInfo {
    //
    // Build a workset fixture for comic-bound termbase scenarios.
    let time = OffsetDateTime::now_utc();

    WorksetInfo {
        id: id.into(),
        team_id: team_id.into(),
        index: 0,
        name: "workset".into(),
        description: None,
        comic_count: 0,
        created_at: time,
        updated_at: time,
    }
}

fn comic(id: &str, workset_id: &str) -> ComicInfo {
    //
    // Build a comic fixture for comic-scoped termbase validation.
    let time = OffsetDateTime::now_utc();

    ComicInfo {
        id: id.into(),
        workset_id: workset_id.into(),
        index: 0,
        title: id.into(),
        author: "author".into(),
        description: None,
        chapter_count: 0,
        creator_id: "user--00000000001".into(),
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

fn termbase(
    id: &str,
    team_id: Option<&str>,
    comic_id: Option<&str>,
    name: &str,
    description: Option<&str>,
) -> TermbaseInfo {
    //
    let time = OffsetDateTime::now_utc();

    TermbaseInfo {
        id: id.into(),
        team_id: team_id.map(Into::into),
        comic_id: comic_id.map(Into::into),
        name: name.into(),
        description: description.map(Into::into),
        term_count: 0,
        creator_id: "user--00000000001".into(),
        created_at: time,
        updated_at: time,
    }
}

fn term(id: &str, termbase_id: &str) -> TermInfo {
    //
    let time = OffsetDateTime::now_utc();

    TermInfo {
        id: id.into(),
        termbase_id: termbase_id.into(),
        source: "source".into(),
        targets: vec!["target".into()],
        comment: None,
        creator_id: "user--00000000001".into(),
        created_at: time,
        updated_at: time,
    }
}

fn create_instr() -> CreateTermbaseInstr {
    CreateTermbaseInstr {
        team_id: Some("team--00000000001".into()),
        comic_id: None,
        name: "  Glossary  ".into(),
        description: Some("   ".into()),
    }
}

#[tokio::test]
async fn create_normalizes_and_persists_for_proofreader() {
    //
    let mock = Mock::new();

    mock.seed_team(team("team--00000000001", "Team", "Desc"));

    mock.seed_member(member(
        "user--00000000001",
        "team--00000000001",
        RoleMask::from(RoleField::PROOFREADER),
    ));

    let val =
        create((&mock, &mock), token("user--00000000001"), create_instr())
            .await
            .unwrap();

    let snapshot = mock.snapshot();

    assert_eq!(snapshot.termbases.len(), 1);

    assert_eq!(snapshot.termbases.first().unwrap().id, val.id);

    assert_eq!(snapshot.termbases.first().unwrap().name, "Glossary");

    assert!(snapshot.termbases.first().unwrap().description.is_none());
}

#[tokio::test]
async fn create_persists_for_translator() {
    //
    let mock = Mock::new();

    mock.seed_team(team("team--00000000001", "Team", "Desc"));

    mock.seed_member(member(
        "user--00000000001",
        "team--00000000001",
        RoleMask::from(RoleField::TRANSLATOR),
    ));

    let val =
        create((&mock, &mock), token("user--00000000001"), create_instr())
            .await
            .unwrap();

    assert_eq!(mock.snapshot().termbases.first().unwrap().id, val.id);
}

#[tokio::test]
async fn create_rejects_admin_without_translation_role() {
    //
    let mock = Mock::new();

    mock.seed_team(team("team--00000000001", "Team", "Desc"));

    mock.seed_member(member(
        "user--00000000001",
        "team--00000000001",
        RoleMask::from(RoleField::ADMIN),
    ));

    let error =
        create((&mock, &mock), token("user--00000000001"), create_instr())
            .await
            .unwrap_err();

    assert_expected_message(
        error,
        ExpectedVariant::Perm,
        "error-team-translator-or-proofreader-required",
    );

    assert!(mock.snapshot().termbases.is_empty());
}

#[tokio::test]
async fn create_rejects_invalid_scope() {
    //
    let mock = Mock::new();

    let instr = CreateTermbaseInstr {
        team_id: Some("team--00000000001".into()),
        comic_id: Some("comic--00000000001".into()),
        name: "Glossary".into(),
        description: None,
    };

    let error = create((&mock, &mock), token("user--00000000001"), instr)
        .await
        .unwrap_err();

    assert_expected_variant(&error, ExpectedVariant::Args);

    assert!(mock.snapshot().termbases.is_empty());
}

#[tokio::test]
async fn list_comic_infos_inherits_team_and_excludes_sibling() {
    //
    let mock = Mock::new();

    mock.seed_team(team("team--00000000001", "Team", "Desc"));

    mock.seed_member(member(
        "user--00000000001",
        "team--00000000001",
        RoleMask::from(RoleField::RAW_PROVIDER),
    ));

    mock.seed_workset(workset("workset--00000000001", "team--00000000001"));

    mock.seed_comic(comic("comic--00000000001", "workset--00000000001"));

    mock.seed_comic(comic("comic--00000000002", "workset--00000000001"));

    mock.seed_termbase(termbase(
        "termbase--97855603245",
        Some("team--00000000001"),
        None,
        "Hero Team",
        None,
    ));

    mock.seed_termbase(termbase(
        "termbase--44965309070",
        None,
        Some("comic--00000000001"),
        "Hero Comic",
        None,
    ));

    mock.seed_termbase(termbase(
        "termbase--18605221028",
        None,
        Some("comic--00000000002"),
        "Hero Sibling",
        None,
    ));

    let instr = ListComicTermbaseInfosInstr {
        comic_id: "comic--00000000001".into(),
        fuzzy_name: Some("hero".into()),
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(20).unwrap(),
    };

    let infos = list_comic_infos((&mock,), token("user--00000000001"), instr)
        .await
        .unwrap();

    assert_eq!(infos.len(), 2);

    assert!(infos.iter().any(|info| info.id == "termbase--97855603245"));

    assert!(infos.iter().any(|info| info.id == "termbase--44965309070"));

    assert!(!infos.iter().any(|info| info.id == "termbase--18605221028"));
}

#[tokio::test]
async fn list_comic_infos_rejects_non_member() {
    //
    let mock = Mock::new();

    mock.seed_team(team("team--00000000001", "Team", "Desc"));

    mock.seed_workset(workset("workset--00000000001", "team--00000000001"));

    mock.seed_comic(comic("comic--00000000001", "workset--00000000001"));

    mock.seed_termbase(termbase(
        "termbase--97855603245",
        Some("team--00000000001"),
        None,
        "Hero Team",
        None,
    ));

    let instr = ListComicTermbaseInfosInstr {
        comic_id: "comic--00000000001".into(),
        fuzzy_name: None,
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(20).unwrap(),
    };

    let error = list_comic_infos((&mock,), token("user--86681268827"), instr)
        .await
        .unwrap_err();

    assert_expected_variant(&error, ExpectedVariant::Perm);
}

#[tokio::test]
async fn list_comic_infos_does_not_search_description() {
    //
    let mock = Mock::new();

    mock.seed_team(team("team--00000000001", "Team", "Desc"));

    mock.seed_member(member(
        "user--00000000001",
        "team--00000000001",
        RoleMask::from(RoleField::RAW_PROVIDER),
    ));

    mock.seed_workset(workset("workset--00000000001", "team--00000000001"));

    mock.seed_comic(comic("comic--00000000001", "workset--00000000001"));

    mock.seed_termbase(termbase(
        "termbase--00000000001",
        Some("team--00000000001"),
        None,
        "Glossary",
        Some("secret phrase"),
    ));

    let instr = ListComicTermbaseInfosInstr {
        comic_id: "comic--00000000001".into(),
        fuzzy_name: Some("secret".into()),
        offset: 0,
        limit: crate::value::pagination::PubListLimit::new(20).unwrap(),
    };

    let infos = list_comic_infos((&mock,), token("user--00000000001"), instr)
        .await
        .unwrap();

    assert!(infos.is_empty());
}

#[tokio::test]
async fn delete_removes_child_terms() {
    //
    let mock = Mock::new();

    mock.seed_team(team("team--00000000001", "Team", "Desc"));

    mock.seed_member(member(
        "user--00000000001",
        "team--00000000001",
        RoleMask::from(RoleField::PROOFREADER),
    ));

    let mut termbase_info = termbase(
        "termbase--00000000001",
        Some("team--00000000001"),
        None,
        "Glossary",
        None,
    );

    termbase_info.term_count = 1;

    mock.seed_termbase(termbase_info);

    mock.seed_term(term("term--00000000001", "termbase--00000000001"));

    delete(
        (&mock, &mock),
        token("user--00000000001"),
        "termbase--00000000001".into(),
    )
    .await
    .unwrap();

    let snapshot = mock.snapshot();

    assert!(snapshot.termbases.is_empty());

    assert!(snapshot.terms.is_empty());
}

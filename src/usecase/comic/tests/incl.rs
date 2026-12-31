use super::*;

use crate::test_util::fixture::team;
use crate::value::comic::ComicInclOpt;

fn seed_included_comic(mock: &Mock) {
    mock.seed_team(team("team--00000000001", "Team One", ""));

    mock.seed_workset(workset("workset--00000000001", "team--00000000001"));

    mock.seed_comic(comic("comic--00000000001", "workset--00000000001", 0));

    mock.seed_member(admin_member("user--00000000001", "team--00000000001"));

    mock.seed_user(
        user("user--00000000001", "user--00000000001", "Creator"),
        invalid_credential("user--00000000001"),
    );
}

// get_info(get_info)(positive): dotted includes load the workset and its owning team.
#[tokio::test]
async fn get_info_expands_workset_team_and_creator() {
    let mock = Mock::new();

    seed_included_comic(&mock);

    let instr = GetComicInfoInstr {
        incl: vec![ComicInclOpt::WorksetTeam, ComicInclOpt::Creator],
    };

    let comic_view = get_info(
        (&mock, &mock),
        token("user--00000000001"),
        "comic--00000000001".into(),
        instr,
    )
    .await
    .unwrap();

    assert_eq!(
        comic_view.workset.as_ref().unwrap().id,
        "workset--00000000001"
    );

    assert_eq!(
        comic_view.workset.as_ref().unwrap().team_id,
        "team--00000000001"
    );

    assert_eq!(comic_view.team.as_ref().unwrap().id, "team--00000000001");

    assert_eq!(comic_view.creator.as_ref().unwrap().id, "user--00000000001");
}

// get_info(get_info)(positive): omitting includes preserves the base comic response.
#[tokio::test]
async fn get_info_omits_unrequested_relations() {
    let mock = Mock::new();

    seed_included_comic(&mock);

    let comic_view = get_info(
        (&mock, &mock),
        token("user--00000000001"),
        "comic--00000000001".into(),
        GetComicInfoInstr::default(),
    )
    .await
    .unwrap();

    assert!(comic_view.workset.is_none());

    assert!(comic_view.team.is_none());

    assert!(comic_view.creator.is_none());
}

// get_info(get_info)(negative): includes do not grant access through another team.
#[tokio::test]
async fn get_info_denies_member_of_another_team() {
    let mock = Mock::new();

    seed_included_comic(&mock);

    mock.seed_member(admin_member("outsider", "team--00000000002"));

    let instr = GetComicInfoInstr {
        incl: vec![ComicInclOpt::WorksetTeam],
    };

    let error = get_info(
        (&mock, &mock),
        token("outsider"),
        "comic--00000000001".into(),
        instr,
    )
    .await
    .err()
    .unwrap();

    assert_expected_variant(&error, ExpectedVariant::Perm);
}

// set_tags(set_tags)(positive): only the owning team's admin can edit active comics.
#[tokio::test]
async fn set_tags_checks_the_owning_team_and_freezes_archived_comics() {
    let mock = Mock::new();

    seed_included_comic(&mock);

    let mut translator = admin_member("translator", "team--00000000001");

    translator.roles = RoleMask::from(RoleField::TRANSLATOR);

    mock.seed_member(translator);

    mock.seed_member(admin_member("translator", "another-team"));

    let id = "comic--00000000001";

    let admin = "user--00000000001";

    let instr = PutComicTagsInstr {
        tags: vec!["A".into()],
    };

    set_tags((&mock, &mock), token(admin), id.into(), instr)
        .await
        .unwrap();

    let duplicate = PutComicTagsInstr {
        tags: vec!["new".into(), "other".into(), "new".into()],
    };

    let error = set_tags((&mock, &mock), token(admin), id.into(), duplicate)
        .await
        .unwrap_err();

    assert_expected_variant(&error, ExpectedVariant::Args);

    let error = set_tags(
        (&mock, &mock),
        token("translator"),
        id.into(),
        PutComicTagsInstr::default(),
    )
    .await
    .unwrap_err();

    assert_expected_variant(&error, ExpectedVariant::Perm);

    let instr = GetComicInfoInstr {
        incl: vec![ComicInclOpt::Tags, ComicInclOpt::Workset],
    };

    let view = get_info((&mock, &mock), token(admin), id.into(), instr)
        .await
        .unwrap();

    assert_eq!(view.tags, Some(vec!["A".into()]));

    let mut archived = comic("archived", "workset--00000000001", 1);

    archived.archived_at = Some(OffsetDateTime::now_utc());

    mock.seed_comic(archived);

    for tags in [Vec::new(), vec!["A".into()]] {
        let instr = PutComicTagsInstr { tags };

        let error =
            set_tags((&mock, &mock), token(admin), "archived".into(), instr)
                .await
                .unwrap_err();

        assert_expected_variant(&error, ExpectedVariant::Args);
    }
}

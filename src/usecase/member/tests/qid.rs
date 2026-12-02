use super::*;

use crate::value::pagination::PubListLimit;

const TEAM_ID: &str = "team--00000000001";

// Build a team list instr narrowed by an exact qid and optional role.
fn qid_list_instr(qid: &str, role: Option<RoleField>) -> ListMemberInfosInstr {
    //
    ListMemberInfosInstr {
        owner_id: None,
        team_id: Some(TEAM_ID.into()),
        fuzzy_nickname: None,
        qid: Some(qid.into()),
        role,
        incl: Vec::new(),
        offset: 0,
        limit: PubListLimit::new(10).unwrap(),
    }
}

// Seed an admin actor and one translator member with distinct user qids.
fn seed_qid_members(mock: &Mock) {
    //
    seed_admin(mock);

    mock.seed_team(team(TEAM_ID));

    mock.seed_user(user("admin-user", "Admin"), credential("admin-user"));

    mock.seed_user(
        user("translator-user", "Translator"),
        credential("translator-user"),
    );

    mock.seed_member(member(
        "member--35035565321",
        "translator-user",
        "Translator",
        TEAM_ID,
        RoleMask::from(RoleField::TRANSLATOR),
    ));
}

#[test]
fn list_infos_trims_unicode_whitespace_from_qid() {
    //
    let member_list_spec: MemberListSpec = ListMemberInfosInstr {
        owner_id: None,
        team_id: Some(TEAM_ID.into()),
        fuzzy_nickname: None,
        qid: Some("\u{2003}123456789\u{00a0}".into()),
        role: None,
        incl: Vec::new(),
        offset: 0,
        limit: PubListLimit::new(10).unwrap(),
    }
    .try_into()
    .unwrap();

    assert_eq!(member_list_spec.trimmed_qid(), Some("123456789"));
}

#[tokio::test]
async fn list_infos_filters_by_exact_qid() {
    //
    let mock = Mock::new();

    seed_qid_members(&mock);

    let member_info_vals = list_infos(
        (&mock, &mock),
        token("admin-user"),
        qid_list_instr("translator-user", None),
    )
    .await
    .unwrap();

    assert_eq!(member_info_vals.len(), 1);

    assert_eq!(member_info_vals.first().unwrap().id, "member--35035565321");
}

#[tokio::test]
async fn list_infos_combines_qid_and_role_with_and() {
    //
    let mock = Mock::new();

    seed_qid_members(&mock);

    let member_info_vals = list_infos(
        (&mock, &mock),
        token("admin-user"),
        qid_list_instr("translator-user", Some(RoleField::REVIEWER)),
    )
    .await
    .unwrap();

    assert!(member_info_vals.is_empty());
}

#[test]
fn list_infos_rejects_owner_scope_with_qid() {
    //
    let error = TryInto::<MemberListSpec>::try_into(ListMemberInfosInstr {
        owner_id: Some("user--00000000001".into()),
        team_id: None,
        fuzzy_nickname: None,
        qid: Some("translator-user".into()),
        role: None,
        incl: Vec::new(),
        offset: 0,
        limit: PubListLimit::new(10).unwrap(),
    })
    .err()
    .unwrap();

    assert_expected_variant(&error, ExpectedVariant::Args);
}

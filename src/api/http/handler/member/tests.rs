#![allow(
    clippy::unwrap_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

// member_me_query(Query)(positive): missing incl should deserialize as an empty vector.
// member_me_query(Query)(positive): one incl occurrence should deserialize as one item.
// member_me_query(Query)(positive): repeated incl keys should preserve every item.

use super::*;

use crate::value::member::MemberInclOpt;

use axum::http::Uri;
use axum::response::IntoResponse;

// Build a local URI from the query string and reuse `Query::try_from_uri` to parse a MemberMeListQuery.
fn parse_query(query: &str) -> MemberMeListQuery {
    //
    let uri = ["http://localhost/members/me?", query]
        .concat()
        .parse::<Uri>()
        .unwrap();

    Query::<MemberMeListQuery>::try_from_uri(&uri).unwrap().0
}

#[test]
fn member_me_query_deserializes_missing_incl_as_empty() {
    //
    let query = parse_query("offset=0&limit=20");

    assert!(query.incl.is_empty());
}

#[test]
fn member_me_query_deserializes_one_incl() {
    //
    let query = parse_query("incl=team&offset=0&limit=20");

    assert_eq!(query.incl, [MemberInclOpt::Team]);
}

#[test]
fn member_me_query_deserializes_repeated_incl_keys() {
    //
    let query = parse_query("incl=team&incl=user&offset=0&limit=20");

    assert_eq!(query.incl, [MemberInclOpt::Team, MemberInclOpt::User]);
}

#[test]
fn member_me_query_accepts_public_limit_boundaries() {
    let lower = parse_query("offset=0&limit=1");

    let upper = parse_query("offset=0&limit=200");

    assert_eq!(lower.limit.get(), 1);

    assert_eq!(upper.limit.get(), 200);
}

#[test]
fn member_me_query_rejects_limit_outside_public_range() {
    for limit in [0, 201] {
        let uri = [
            "http://localhost/members/me?offset=0&limit=",
            &limit.to_string(),
        ]
        .concat()
        .parse::<Uri>()
        .unwrap();

        let rejection =
            Query::<MemberMeListQuery>::try_from_uri(&uri).unwrap_err();

        assert_eq!(rejection.into_response().status(), StatusCode::BAD_REQUEST);
    }
}

fn parse_get_member_query(query: &str) -> GetMemberInfoQuery {
    let uri = ["http://localhost/members/m_1?", query]
        .concat()
        .parse::<Uri>()
        .unwrap();

    Query::<GetMemberInfoQuery>::try_from_uri(&uri).unwrap().0
}

#[test]
fn get_member_query_accepts_working_state_include() {
    let query = parse_get_member_query("incl=working_state&incl=user");

    assert_eq!(
        query.incl,
        [MemberInclOpt::WorkingState, MemberInclOpt::User]
    );
}

#[test]
fn participation_query_defaults_unfinished_filter_to_false() {
    let uri = "http://localhost/members/m_1/participations?offset=0&limit=20"
        .parse::<Uri>()
        .unwrap();

    let query = Query::<ListMemberParticipationsQuery>::try_from_uri(&uri)
        .unwrap()
        .0;

    assert!(!query.unfinished_only);
}

#[test]
fn participation_query_parses_unfinished_filter_and_pagination() {
    let uri = "http://localhost/members/m_1/participations?unfinished_only=true&offset=10&limit=5"
        .parse::<Uri>()
        .unwrap();

    let query = Query::<ListMemberParticipationsQuery>::try_from_uri(&uri)
        .unwrap()
        .0;

    assert!(query.unfinished_only);

    assert_eq!(query.offset, 10);

    assert_eq!(query.limit.get(), 5);
}

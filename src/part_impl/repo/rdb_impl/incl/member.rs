use diesel::prelude::{ExpressionMethods as _, QueryDsl as _};
use diesel_async::RunQueryDsl as _;

use poprako_rdb_core::RdbConn;

use crate::model::read::proj::member::MemberInfo;
use crate::part_impl::repo::rdb_impl::incl::framework::{
    BatchByIds, TeamByIds, UserByIds,
};
use crate::part_impl::repo::rdb_impl::member::load_busy_member_ids;
use crate::part_impl::repo::rdb_impl::schema::t_member_tag;
use crate::result::BaseRest;
use crate::shared::result::diesel;
use crate::value::member::{MemberInclOpt, MemberWorkingState};

// Loads member workload states in one typed query.
struct MemberWorkingStateByIds;

impl BatchByIds for MemberWorkingStateByIds {
    // The member identifier returned by the workload query.
    type Record = String;

    // API-facing workload state.
    type Info = MemberWorkingState;

    // Loads the IDs that currently have unfinished work.
    async fn load(conn: &mut RdbConn, ids: Vec<&str>) -> BaseRest<Vec<String>> {
        load_busy_member_ids(conn, ids).await
    }

    // Maps each busy ID to its explicit state.
    fn into_entry(id: String) -> BaseRest<(String, Self::Info)> {
        accept!((id, MemberWorkingState::Busy))
    }
}

// Loads ordered member tags in one batch.
struct MemberTagsByIds;

impl BatchByIds for MemberTagsByIds {
    // Stored member identifier and nullable tag elements.
    type Record = (String, Vec<Option<String>>);

    // API-facing tag collection.
    type Info = Vec<String>;

    // Loads tag rows for the requested member IDs.
    async fn load(
        conn: &mut RdbConn,
        ids: Vec<&str>,
    ) -> BaseRest<Vec<Self::Record>> {
        //
        t_member_tag::table
            .filter(t_member_tag::f_member_id.eq_any(ids))
            .select((t_member_tag::f_member_id, t_member_tag::f_tags))
            .load(conn)
            .await
            .map_err(diesel)
    }

    // Rejects impossible null elements before building the include map.
    fn into_entry((id, tags): Self::Record) -> BaseRest<(String, Self::Info)> {
        //
        let tags =
            tags.into_iter()
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| {
                    //
                    unrecoverable_error! {
                        message: "null member tag".into();
                        member_id = %id,
                        "null member tag",
                    }
                })?;

        accept!((id, tags))
    }
}

preloadable! {
    owner: MemberInfo,
    opt: MemberInclOpt,
    populate: populate_member_incls,
    variants: {
        Tags => MemberTagsByIds {
            resolve: path [] => id,
            inject: with |owner, tags| {
                owner.tags = Some(tags.unwrap_or_default());
            },
        },
        User => UserByIds {
            resolve: path [] => user_id,
            inject: path [] => user,
        },
        Team => TeamByIds {
            resolve: path [] => team_id,
            inject: path [] => team,
        },
        WorkingState => MemberWorkingStateByIds {
            resolve: path [] => id,
            inject: with |owner, state| {
                //
                owner.working_state =
                    Some(state.unwrap_or(MemberWorkingState::Idle));
            },
        },
    },
}

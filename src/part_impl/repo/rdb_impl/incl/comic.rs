use diesel::prelude::{ExpressionMethods as _, QueryDsl as _};
use diesel_async::RunQueryDsl as _;

use poprako_rdb_core::RdbConn;

use crate::model::read::proj::comic::ComicInfo;
use crate::part_impl::repo::rdb_impl::incl::framework::{
    BatchByIds, TeamByIds, UserByIds, WorksetByIds,
};
use crate::part_impl::repo::rdb_impl::schema::t_comic_tag;
use crate::result::BaseRest;
use crate::shared::result::diesel;
use crate::value::comic::ComicInclOpt;

// Loads ordered comic tags in one batch.
struct ComicTagsByIds;

impl BatchByIds for ComicTagsByIds {
    // Stored comic identifier and nullable tag elements.
    type Record = (String, Vec<Option<String>>);

    // API-facing tag collection.
    type Info = Vec<String>;

    // Loads tag rows for the requested comic IDs.
    async fn load(
        conn: &mut RdbConn,
        ids: Vec<&str>,
    ) -> BaseRest<Vec<Self::Record>> {
        //
        t_comic_tag::table
            .filter(t_comic_tag::f_comic_id.eq_any(ids))
            .select((t_comic_tag::f_comic_id, t_comic_tag::f_tags))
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
                        message: "null comic tag".into();
                        comic_id = %id,
                        "null comic tag",
                    }
                })?;

        accept!((id, tags))
    }
}

preloadable! {
    owner: ComicInfo,
    opt: ComicInclOpt,
    populate: populate_comic_incls,
    variants: {
        Tags => ComicTagsByIds {
            resolve: path [] => id,
            inject: with |owner, tags| {
                owner.tags = Some(tags.unwrap_or_default());
            },
        },
        Workset => WorksetByIds {
            resolve: path [] => workset_id,
            inject: path [] => workset,
        },
        WorksetTeam => TeamByIds {
            resolve: path [workset] => team_id,
            inject: path [] => team,
        },
        Creator => UserByIds {
            resolve: path [] => creator_id,
            inject: path [] => creator,
        },
    },
}

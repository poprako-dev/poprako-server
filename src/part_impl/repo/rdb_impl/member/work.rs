//! Typed reads of team-scoped member workloads.
use diesel::Queryable;
use diesel::prelude::{
    BoolExpressionMethods as _, ExpressionMethods as _, JoinOnDsl as _,
    QueryDsl as _,
};
use diesel_async::RunQueryDsl as _;
use time::OffsetDateTime;
use tracing::instrument;

use poprako_rdb_core::RdbConn;

use crate::model::read::proj::member::{
    MemberParticipationInfo, MemberParticipationRoleInfo,
};
use crate::part_impl::repo::rdb_impl::numeric::usize_from_i32;
use crate::part_impl::repo::rdb_impl::schema::{
    t_assignment, t_chapter, t_comic, t_member, t_team, t_workset,
};
use crate::result::{BaseError, BaseRest};
use crate::shared::result::diesel;
use crate::value::pagination::PubListLimit;
use crate::value::role::RoleField;

// Restrict assignments by both membership user and the team owning the comic.
macro_rules! team_assignments {
    () => {
        t_assignment::table
            .inner_join(
                t_chapter::table
                    .on(t_chapter::f_id.eq(t_assignment::f_chapter_id)),
            )
            .inner_join(
                t_comic::table.on(t_comic::f_id.eq(t_chapter::f_comic_id)),
            )
            .inner_join(
                t_workset::table.on(t_workset::f_id.eq(t_comic::f_workset_id)),
            )
            .inner_join(
                t_member::table.on(t_member::f_user_id
                    .eq(t_assignment::f_user_id)
                    .and(t_member::f_team_id.eq(t_workset::f_team_id))),
            )
            .inner_join(t_team::table.on(t_team::f_id.eq(t_member::f_team_id)))
            .filter(t_chapter::f_deleted_at.is_null())
            .filter(t_comic::f_deleted_at.is_null())
            .filter(t_workset::f_deleted_at.is_null())
            .filter(t_team::f_deleted_at.is_null())
    };
}

// Published chapters are frozen. On writable chapters, any assigned role
// whose corresponding workflow stage is unfinished keeps the assignment open.
macro_rules! unfinished_assignment {
    () => {
        t_chapter::f_published_at.is_null().and(
            t_assignment::f_assigned_raw_provider_at
                .is_not_null()
                .and(t_chapter::f_uploaded_at.is_null())
                .or(t_assignment::f_assigned_translator_at
                    .is_not_null()
                    .and(t_chapter::f_translated_at.is_null()))
                .or(t_assignment::f_assigned_proofreader_at
                    .is_not_null()
                    .and(t_chapter::f_proofread_at.is_null()))
                .or(t_assignment::f_assigned_typesetter_at
                    .is_not_null()
                    .and(t_chapter::f_typeset_at.is_null()))
                .or(t_assignment::f_assigned_redrawer_at
                    .is_not_null()
                    .and(t_chapter::f_typeset_at.is_null()))
                .or(t_assignment::f_assigned_reviewer_at
                    .is_not_null()
                    .and(t_chapter::f_reviewed_at.is_null()))
                .or(t_assignment::f_assigned_publisher_at.is_not_null()),
        )
    };
}

/// Finds the busy memberships among the requested IDs in one query.
#[instrument(level = "info", skip_all)]
pub async fn load_busy_member_ids(
    conn: &mut RdbConn,
    ids: Vec<&str>,
) -> BaseRest<Vec<String>> {
    team_assignments!()
        .filter(t_member::f_id.eq_any(ids))
        .filter(unfinished_assignment!())
        .select(t_member::f_id)
        .distinct()
        .load::<String>(conn)
        .await
        .map_err(diesel)
}

/// Lists the current assignments of one member within their team.
#[instrument(level = "info", skip_all)]
pub async fn list_participations(
    conn: &mut RdbConn,
    member_id: &str,
    unfinished_only: bool,
    offset: u32,
    limit: PubListLimit,
) -> BaseRest<Vec<MemberParticipationInfo>> {
    let mut query = team_assignments!()
        .filter(t_member::f_id.eq(member_id))
        .into_boxed();

    if unfinished_only {
        query = query.filter(unfinished_assignment!());
    }

    let records = query
        .order_by((t_assignment::f_created_at.desc(), t_assignment::f_id.asc()))
        .offset(i64::from(offset))
        .limit(i64::from(limit.get()))
        .select((
            t_assignment::f_id,
            t_chapter::f_id,
            t_chapter::f_index,
            t_chapter::f_subtitle,
            t_comic::f_id,
            t_comic::f_title,
            t_assignment::f_assigned_raw_provider_at,
            t_assignment::f_assigned_translator_at,
            t_assignment::f_assigned_proofreader_at,
            t_assignment::f_assigned_typesetter_at,
            t_assignment::f_assigned_redrawer_at,
            t_assignment::f_assigned_reviewer_at,
            t_assignment::f_assigned_publisher_at,
            t_chapter::f_uploaded_at,
            t_chapter::f_translated_at,
            t_chapter::f_proofread_at,
            t_chapter::f_typeset_at,
            t_chapter::f_reviewed_at,
            t_chapter::f_published_at,
        ))
        .load::<MemberParticipationRecord>(conn)
        .await
        .map_err(diesel)?;

    records.into_iter().map(TryInto::try_into).collect()
}

#[derive(Queryable)]
struct MemberParticipationRecord {
    assignment_id: String,

    chapter_id: String,
    chapter_index: i32,
    chapter_subtitle: String,

    comic_id: String,
    comic_title: String,

    assigned_raw_provider_at: Option<OffsetDateTime>,
    assigned_translator_at: Option<OffsetDateTime>,
    assigned_proofreader_at: Option<OffsetDateTime>,
    assigned_typesetter_at: Option<OffsetDateTime>,
    assigned_redrawer_at: Option<OffsetDateTime>,
    assigned_reviewer_at: Option<OffsetDateTime>,
    assigned_publisher_at: Option<OffsetDateTime>,

    uploaded_at: Option<OffsetDateTime>,
    translated_at: Option<OffsetDateTime>,
    proofread_at: Option<OffsetDateTime>,
    typeset_at: Option<OffsetDateTime>,
    reviewed_at: Option<OffsetDateTime>,
    published_at: Option<OffsetDateTime>,
}

impl TryFrom<MemberParticipationRecord> for MemberParticipationInfo {
    type Error = BaseError;

    fn try_from(record: MemberParticipationRecord) -> BaseRest<Self> {
        let roles = [
            (
                RoleField::RAW_PROVIDER,
                record.assigned_raw_provider_at,
                record.uploaded_at,
            ),
            (
                RoleField::TRANSLATOR,
                record.assigned_translator_at,
                record.translated_at,
            ),
            (
                RoleField::PROOFREADER,
                record.assigned_proofreader_at,
                record.proofread_at,
            ),
            (
                RoleField::TYPESETTER,
                record.assigned_typesetter_at,
                record.typeset_at,
            ),
            (
                RoleField::REDRAWER,
                record.assigned_redrawer_at,
                record.typeset_at,
            ),
            (
                RoleField::REVIEWER,
                record.assigned_reviewer_at,
                record.reviewed_at,
            ),
            (
                RoleField::PUBLISHER,
                record.assigned_publisher_at,
                record.published_at,
            ),
        ]
        .into_iter()
        .filter_map(|(role, assigned_at, completed_at)| {
            assigned_at.map(|assigned_at| MemberParticipationRoleInfo {
                role,
                assigned_at,
                completed_at: completed_at.or(record.published_at),
            })
        })
        .collect();

        accept!(Self {
            assignment_id: record.assignment_id,
            chapter_id: record.chapter_id,
            chapter_index: usize_from_i32(
                record.chapter_index,
                "t_chapter.f_index"
            )?,
            chapter_subtitle: record.chapter_subtitle,
            comic_id: record.comic_id,
            comic_title: record.comic_title,
            roles,
        })
    }
}

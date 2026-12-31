//! RDB-backed member repository.
// Transaction-scoped member operations.
mod step_impl;
// Team-scoped assignment reads for member workloads.
mod work;

/// Member RDB integration tests.
#[cfg(all(test, feature = "rdb", feature = "repo_impl"))]
pub mod tests;

use diesel::prelude::{ExpressionMethods as _, QueryDsl as _};
use diesel::upsert::excluded;
use diesel_async::RunQueryDsl as _;
use poprako_orchestra::{AtLeast, Level, Run, Step};
use tracing::instrument;

use poprako_rdb_core::RdbConn;

use crate::model::read::proj::member::{MemberInfo, MemberParticipationInfo};
use crate::part::nucl::ReptRead;
use crate::part::repo::oper::member::{
    CreateMember, DeleteMember, DeleteMemberTags, FindMemberInfo,
    GetMemberInfo, ListMemberInfos, ListMemberParticipations,
    LockTeamMemberInfos, UpdateMember, UpsertMemberTags,
};
use crate::part_impl::repo::RdbRepo;
use crate::part_impl::repo::rdb_impl::member::step_impl::{
    create, delete, find_info_by_user_id_and_team_id, get_info_by_id,
    list_infos, list_infos_by_team_id_excluded, update_role,
    update_user_nickname,
};
use crate::part_impl::repo::rdb_impl::member::work::list_participations;
use crate::part_impl::repo::rdb_impl::schema::t_member_tag;
use crate::result::{BaseError, BaseRest};
use crate::shared::RdbContext;
use crate::shared::result::diesel;

/// Finds busy member IDs for include expansion.
pub async fn load_busy_member_ids(
    conn: &mut RdbConn,
    ids: Vec<&str>,
) -> BaseRest<Vec<String>> {
    work::load_busy_member_ids(conn, ids).await
}

impl Run<ListMemberParticipations<'_>> for RdbRepo {
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Query the member's team-scoped assignment participation.
    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &ListMemberParticipations<'_>,
    ) -> BaseRest<Vec<MemberParticipationInfo>> {
        //
        submit_query!(
            self.rdb_core,
            list_participations,
            oper.member_id,
            oper.unfinished_only,
            oper.offset,
            oper.limit
        )
    }
}

impl Run<FindMemberInfo<'_>> for RdbRepo {
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Find a member by user and team IDs.
    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &FindMemberInfo<'_>,
    ) -> BaseRest<Option<MemberInfo>> {
        //
        submit_query!(
            self.rdb_core,
            find_info_by_user_id_and_team_id,
            oper.user_id,
            oper.team_id
        )
    }
}

impl Run<ListMemberInfos<'_>> for RdbRepo {
    // Non-transactional query path for listing member infos.
    //
    // It picks the right query variant based on whether the caller provided
    // filters or a user-only scope.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Route list variants to the corresponding read-only query in the current repo.
    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &ListMemberInfos<'_>,
    ) -> BaseRest<Vec<MemberInfo>> {
        //
        let ListMemberInfos::Spec { spec } = oper;

        submit_query!(self.rdb_core, list_infos, spec)
    }
}

impl Run<GetMemberInfo<'_, '_>> for RdbRepo {
    // Non-transactional query path for loading one member info by identity.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Resolve one member info by id through a submit-query read path.
    #[instrument(level = "info", skip_all)]
    async fn run(&self, oper: &GetMemberInfo<'_, '_>) -> BaseRest<MemberInfo> {
        submit_query!(self.rdb_core, get_info_by_id, oper.id, oper.incls)
    }
}

impl<L> Step<CreateMember<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Create a new member record inside the active transaction context.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Invoke `create` step with raw entry payload and return created info.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &CreateMember<'_>,
    ) -> BaseRest<MemberInfo> {
        create(context.conn(), oper.entry).await
    }
}

impl<L> Step<UpdateMember<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Apply an in-transaction member update request.
    //
    // Supported requests either adjust nickname or change role based on branch.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Branch to nickname/role update path and execute inside the transaction.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &UpdateMember<'_>,
    ) -> BaseRest<()> {
        //
        match oper {
            //
            UpdateMember::UserNickname { repl } => {
                //
                update_user_nickname(
                    context.conn(),
                    &repl.user_id,
                    repl.trimmed_user_nickname(),
                )
                .await
            }

            UpdateMember::Role { update } => {
                update_role(context.conn(), update).await
            }
        }
    }
}

impl<L> Step<ListMemberInfos<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional list path for member info queries.
    //
    // Reuses the same selection modes as non-transactional `run` execution,
    // but executes through an explicit DB connection context.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Execute list query within the transaction and return full member info set.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &ListMemberInfos<'_>,
    ) -> BaseRest<Vec<MemberInfo>> {
        //
        let ListMemberInfos::Spec { spec } = oper;

        list_infos(context.conn(), spec).await
    }
}

impl<L> Step<FindMemberInfo<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional lookup for a member by `(user_id, team_id)`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Find one member-record mapping by both user and team identifiers.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &FindMemberInfo<'_>,
    ) -> BaseRest<Option<MemberInfo>> {
        //
        find_info_by_user_id_and_team_id(
            context.conn(),
            oper.user_id,
            oper.team_id,
        )
        .await
    }
}

impl<L> Step<GetMemberInfo<'_, '_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional lookup for a full member info by id and requested includes.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Fetch a member info with requested include options within the transaction.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &GetMemberInfo<'_, '_>,
    ) -> BaseRest<MemberInfo> {
        get_info_by_id(context.conn(), oper.id, oper.incls).await
    }
}

impl<L> Step<LockTeamMemberInfos<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional list for member infos excluding one side of relation.
    //
    // One branch excludes all members for a user, the other excludes a full team.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Execute exclusion-based member list variants inside the same tx context.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &LockTeamMemberInfos<'_>,
    ) -> BaseRest<Vec<MemberInfo>> {
        list_infos_by_team_id_excluded(context.conn(), oper.team_id).await
    }
}

impl<L> Step<DeleteMember<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional delete operation for a single member by id.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Delete the member record for the provided identifier from the DB transaction.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &DeleteMember<'_>,
    ) -> BaseRest<()> {
        delete(context.conn(), oper.id).await
    }
}

impl<L> Step<UpsertMemberTags<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Tag changes share the permission check's transaction.
    type Level = ReptRead;

    // Adapter failures use the server error type.
    type Error = BaseError;

    // Persist the complete ordered tag collection.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &UpsertMemberTags<'_>,
    ) -> Result<(), Self::Error> {
        //
        diesel::insert_into(t_member_tag::table)
            .values((
                t_member_tag::f_member_id.eq(oper.id),
                t_member_tag::f_tags.eq(oper.tags),
            ))
            .on_conflict(t_member_tag::f_member_id)
            .do_update()
            .set(t_member_tag::f_tags.eq(excluded(t_member_tag::f_tags)))
            .execute(context.conn())
            .await
            .map_err(diesel)?;

        accept!(())
    }
}

impl<L> Step<DeleteMemberTags<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Tag changes share the permission check's transaction.
    type Level = ReptRead;

    // Adapter failures use the server error type.
    type Error = BaseError;

    // Remove the stored tag collection.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &DeleteMemberTags<'_>,
    ) -> Result<(), Self::Error> {
        //
        diesel::delete(t_member_tag::table.find(oper.id))
            .execute(context.conn())
            .await
            .map_err(diesel)?;

        accept!(())
    }
}

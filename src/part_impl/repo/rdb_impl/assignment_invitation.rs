//! RDB-backed assignment invitation repository.
// Transaction-scoped assignment invitation operations.
mod step_impl;

/// Assignment invitation RDB integration tests.
#[cfg(all(test, feature = "rdb", feature = "repo_impl"))]
pub mod tests;

use poprako_orchestra::{AtLeast, Level, Run, Step};
use tracing::instrument;

use crate::model::read::proj::assignment_invitation::AssignmentInvitationInfo;
use crate::part::nucl::ReptRead;
use crate::part::repo::oper::assignment_invitation::{
    CreateAssignmentInvitation, DeleteAssignmentInvitations,
    GetAssignmentInvitationInfo, GetAssignmentInvitationInfoExcluded,
    GetPendingAssignmentInvitationInfo, ListAssignmentInvitationInfos,
    MarkAssignmentInvitationUsed, PurgeExpiredAssignmentInvitation,
};
use crate::part_impl::repo::RdbRepo;
use crate::part_impl::repo::rdb_impl::assignment_invitation::step_impl::{
    create, delete, delete_by_chapter_id, get_info_by_id,
    get_pending_info_by_code, list_infos, lock_pending_info_by_id,
    mark_pending_as_used, purge_pending,
};
use crate::result::{BaseError, BaseRest};
use crate::shared::RdbContext;

impl Run<ListAssignmentInvitationInfos<'_>> for RdbRepo {
    // Non-transactional path that lists invitation infos for a list spec.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;
    // Delegate to `submit_query!` to run the list query outside transaction
    // boundaries and return all matching invitation summaries.
    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &ListAssignmentInvitationInfos<'_>,
    ) -> BaseRest<Vec<AssignmentInvitationInfo>> {
        submit_query!(self.rdb_core, list_infos, oper.spec)
    }
}

impl Run<GetAssignmentInvitationInfo<'_>> for RdbRepo {
    // Non-transactional path for loading one invitation info by id.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;
    // Dispatch a single-id fetch through submit-query macro and return full info.
    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &GetAssignmentInvitationInfo<'_>,
    ) -> BaseRest<AssignmentInvitationInfo> {
        submit_query!(self.rdb_core, get_info_by_id, oper.id)
    }
}

impl Run<GetPendingAssignmentInvitationInfo<'_>> for RdbRepo {
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Resolve the pending invitation before starting its locking transaction.
    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &GetPendingAssignmentInvitationInfo<'_>,
    ) -> BaseRest<AssignmentInvitationInfo> {
        submit_query!(self.rdb_core, get_pending_info_by_code, oper.code)
    }
}

impl<L> Step<CreateAssignmentInvitation<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Create invitation records and return resulting invitation info in tx scope.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;
    // Execute creation in the provided DB context and return created info payload.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &CreateAssignmentInvitation<'_>,
    ) -> BaseRest<AssignmentInvitationInfo> {
        create(context.conn(), oper.entry).await
    }
}

impl<L> Step<GetAssignmentInvitationInfo<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional fetch for one invitation info by id.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;
    // Route a non-code lookup to `step_impl` and load exactly one record.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &GetAssignmentInvitationInfo<'_>,
    ) -> BaseRest<AssignmentInvitationInfo> {
        get_info_by_id(context.conn(), oper.id).await
    }
}

impl<L> Step<GetAssignmentInvitationInfoExcluded<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional lock for an invitation that is still pending.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;
    // Lock the specific invitation selected before the transaction.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &GetAssignmentInvitationInfoExcluded<'_>,
    ) -> BaseRest<AssignmentInvitationInfo> {
        lock_pending_info_by_id(context.conn(), oper.id).await
    }
}

impl<L> Step<MarkAssignmentInvitationUsed<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional state transition that marks a pending invitation as used.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;
    // Perform state update for the given invitation id within the current tx.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &MarkAssignmentInvitationUsed<'_>,
    ) -> BaseRest<()> {
        mark_pending_as_used(context.conn(), oper.id).await
    }
}

impl<L> Step<PurgeExpiredAssignmentInvitation<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional delete/update behavior for purging expired invitations.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Purge expired invitation entries identified by invitation id.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &PurgeExpiredAssignmentInvitation<'_>,
    ) -> BaseRest<()> {
        purge_pending(context.conn(), oper.id).await
    }
}

impl Run<PurgeExpiredAssignmentInvitation<'_>> for RdbRepo {
    // Non-transactional interface for purging expired invitations.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    // Delegate expiration purge to a shared query execution helper.
    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &PurgeExpiredAssignmentInvitation<'_>,
    ) -> BaseRest<()> {
        submit_query!(self.rdb_core, purge_pending, oper.id)
    }
}

impl<L> Step<DeleteAssignmentInvitations<'_>, RdbContext<L>> for RdbRepo
where
    L: Level + Send + AtLeast<ReptRead>,
{
    // Transactional delete for invitation records.
    //
    // Deletes by invitation id or all invitations under a chapter.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;
    // Branch on request variant and execute the matching deletion statement.
    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut RdbContext<L>,
        oper: &DeleteAssignmentInvitations<'_>,
    ) -> BaseRest<()> {
        //
        match oper {
            //
            DeleteAssignmentInvitations::Id { id } => {
                delete(context.conn(), id).await
            }

            DeleteAssignmentInvitations::Chapter { chapter_id } => {
                delete_by_chapter_id(context.conn(), chapter_id).await
            }
        }
    }
}

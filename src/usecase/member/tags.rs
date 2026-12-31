//! Self-service membership tags.
use poprako_orchestra::{AtLeast, Context, Nucl, OperStep as _};
use tracing::instrument;

use crate::complex::member::perm as member_perm_complex;
use crate::complex::tag as tag_complex;
use crate::data::instr::member::PutMemberTagsInstr;
use crate::model::shared::user::UserToken;
use crate::part::nucl::ReptRead;
use crate::part::repo::member::MemberRepo;
use crate::part::repo::oper::member::{
    DeleteMemberTags, GetMemberInfo, UpsertMemberTags,
};
use crate::result::{BaseError, BaseRest};

/// Replace ordered member tags or delete the collection when it is empty.
#[instrument(
    level = "info",
    skip(nucl, repo, token, instr),
    fields(actor_user_id = %token.user_id),
)]
pub async fn set_tags<N, C, R>(
    (nucl, repo): (&N, &R),
    token: UserToken,
    id: String,
    instr: PutMemberTagsInstr,
) -> BaseRest<()>
where
    C: Context + Send,
    N: Nucl<Context = C, Error = BaseError> + Sync,
    C::Level: AtLeast<ReptRead>,
    R: MemberRepo<C> + Send + Sync,
{
    let () = nucl
        .coord(async move |context| {
            //
            let member_info = GetMemberInfo {
                id: &id,
                incls: &[],
            }
            .step_on(repo, context)
            .await?;

            member_perm_complex::ensure_user_can_edit_tags(
                &member_info,
                &token.user_id,
            )?;

            if instr.tags.is_empty() {
                //
                return DeleteMemberTags { id: &id }
                    .step_on(repo, context)
                    .await;
            }

            tag_complex::ensure_unique(&instr.tags)?;

            UpsertMemberTags {
                id: &id,
                tags: &instr.tags,
            }
            .step_on(repo, context)
            .await
        })
        .await?;

    accept!(())
}

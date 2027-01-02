//! Comic use cases — create, read, update, cover management, and deletion.
/// Cover allocation use case.
pub mod alloc;
/// Comic cover upload confirmation use case.
pub mod cover;
/// Comic listing use cases.
pub mod list;

/// Comic use-case test helpers.
#[cfg(test)]
pub mod tests;

use poprako_orchestra::{AtLeast, Context, Nucl, OperRun as _, OperStep as _};
use tracing::instrument;

use poprako_obj_dept::ObjDeptView;
use poprako_util::i18n::trl;

use crate::complex::{comic as comic_complex, tag as tag_complex};
use crate::data::instr::comic::{
    CreateComicInstr, GetComicInfoInstr, PutComicTagsInstr,
    UpdateComicInfoInstr,
};
use crate::data::val::comic::CreateComicVal;
use crate::data::view::comic::ComicInfoView;
use crate::model::read::proj::subtree_delete::SubtreeDeleteScope;
use crate::model::shared::user::UserToken;
use crate::model::write::comic::ComicRepl;
use crate::part::nucl::{ReptRead, Serial};
use crate::part::obj_dept::{
    ComicCover, PageSourceImage, TeamAvatar, UserAvatar,
};
use crate::part::repo::assignment::AssignmentRepo;
use crate::part::repo::chapter::ChapterRepo;
use crate::part::repo::chapter_workflow_record::ChapterWorkflowRecordRepo;
use crate::part::repo::comic::ComicRepo;
use crate::part::repo::member::MemberRepo;
use crate::part::repo::oper::comic::{
    CreateComic, DeleteComicTags, GetComicInfo, GetComicInfoExcluded,
    UpdateComic, UpsertComicTags,
};
use crate::part::repo::oper::member::FindMemberInfo;
use crate::part::repo::oper::subtree_delete::{
    LockSubtreeDeleteScope, MarkSubtree, SubtreeRoot,
};
use crate::part::repo::oper::workset::{
    AllocWorksetComicIndex, UpdateWorksetComicCount,
};
use crate::part::repo::page_source::PageSourceRepo;
use crate::part::repo::subtree_delete::SubtreeRepo;
use crate::part::repo::team::TeamRepo;
use crate::part::repo::workset::WorksetRepo;
use crate::result::{BaseError, BaseRest, ExpectedVariant};
use crate::shape::write::comic::ComicEntryShape;
use crate::usecase::internal::chapter_creation as chapter_creation_usecase;
use crate::usecase::internal::member::MemberLoader;
use crate::usecase::internal::util::LoadMode;
use crate::usecase::internal::view::comic_info_view;
use crate::value::content_limit::ensure_text_bounded;

/// Creates a comic with its first chapter and optional worker assignment.
#[instrument(
    level = "info",
    skip(nucl, repo, token),
    fields(actor_user_id = %token.user_id),
)]
pub async fn create<N, C, R>(
    (nucl, repo): (&N, &R),
    token: UserToken,
    instr: CreateComicInstr,
) -> BaseRest<CreateComicVal>
where
    C: Context + Send,
    N: Nucl<Context = C, Error = BaseError> + Sync,
    C::Level: AtLeast<ReptRead>,
    R: ComicRepo<C>
        + WorksetRepo<C>
        + MemberRepo<C>
        + ChapterRepo<C>
        + ChapterWorkflowRecordRepo<C>
        + AssignmentRepo<C>
        + Send
        + Sync,
{
    ensure_text_bounded([
        Some(instr.title.as_str()),
        Some(instr.author.as_str()),
        instr.description.as_deref(),
        instr.first_chapter_subtitle.as_deref(),
    ])?;

    use crate::complex::comic::perm as comic_perm_complex;

    let member_info = MemberLoader::load_info_from_workset(
        repo,
        LoadMode::Run,
        &token.user_id,
        &instr.workset_id,
    )
    .await?;

    comic_perm_complex::ensure_user_can_create(
        &member_info,
        instr.preset_assignment_roles,
    )?;

    let (comic_id, chapter_id) = nucl
        .coord(async move |context| {
            //
            let index = AllocWorksetComicIndex {
                id: &instr.workset_id,
            }
            .step_on(repo, context)
            .await?;

            let entry = ComicEntryShape {
                id: comic_complex::gen_id(),
                workset_id: &instr.workset_id,
                index,
                title: instr.title,
                author: instr.author,
                description: instr.description,
                creator_id: token.user_id.as_str(),
            };

            let comic_info =
                CreateComic { entry: &entry }.step_on(repo, context).await?;

            UpdateWorksetComicCount {
                id: entry.workset_id,
                delta: 1,
            }
            .step_on(repo, context)
            .await?;

            let chapter_info = chapter_creation_usecase::create(
                repo,
                context,
                chapter_creation_usecase::ChapterCreation::new(
                    &comic_info,
                    None,
                    &token,
                    instr.first_chapter_subtitle,
                    instr.preset_assignment_roles,
                ),
            )
            .await?;

            accept!((comic_info.id, chapter_info.id))
        })
        .await?;

    accept!(CreateComicVal {
        id: comic_id,
        chapter_id,
    })
}

/// Fetches a comic and requested relations with object URL resolution.
#[instrument(
    level = "info",
    skip(repo, obj_dept, token),
    fields(actor_user_id = %token.user_id),
)]
pub async fn get_info<C, R, O>(
    (repo, obj_dept): (&R, &O),
    token: UserToken,
    id: String,
    instr: GetComicInfoInstr,
) -> BaseRest<ComicInfoView>
where
    C: Context,
    R: ComicRepo<C>
        + MemberRepo<C>
        + TeamRepo<C>
        + ChapterRepo<C>
        + PageSourceRepo<C>
        + Sync,
    O: ObjDeptView<ComicCover, C>
        + ObjDeptView<PageSourceImage, C>
        + ObjDeptView<TeamAvatar, C>
        + ObjDeptView<UserAvatar, C>
        + Sync,
{
    use crate::complex::comic::perm as comic_perm_complex;

    let member_info = MemberLoader::load_info_from_comic(
        repo,
        LoadMode::Run,
        &token.user_id,
        &id,
    )
    .await?;

    comic_perm_complex::ensure_user_can_get_info(&member_info)?;

    let comic_info = GetComicInfo {
        id: &id,
        incls: &instr.incl,
    }
    .run_on(repo)
    .await?;

    comic_info_view(repo, obj_dept, comic_info).await
}

/// Updates a comic's title, author, and description.
#[instrument(
    level = "info",
    skip(repo, token),
    fields(actor_user_id = %token.user_id),
)]
pub async fn update_info<C, R>(
    (repo,): (&R,),
    token: UserToken,
    instr: UpdateComicInfoInstr,
) -> BaseRest<()>
where
    C: Context,
    R: ComicRepo<C> + TeamRepo<C> + MemberRepo<C> + Sync,
{
    ensure_text_bounded([
        Some(instr.title.as_str()),
        Some(instr.author.as_str()),
        instr.description.as_deref(),
    ])?;

    use crate::complex::comic::perm as comic_perm_complex;

    let member_info = MemberLoader::load_info_from_comic(
        repo,
        LoadMode::Run,
        &token.user_id,
        &instr.id,
    )
    .await?;

    comic_perm_complex::ensure_user_can_update_info(&member_info)?;

    let comic_info = GetComicInfo {
        id: &instr.id,
        incls: &[],
    }
    .run_on(repo)
    .await?;

    comic_complex::ensure_comic_writable(&comic_info)?;

    let comic_info_update = ComicRepl {
        id: instr.id,
        title: instr.title,
        author: instr.author,
        description: instr.description,
    };

    UpdateComic {
        update: &comic_info_update,
    }
    .run_on(repo)
    .await?;

    accept!(())
}

/// Deletes a comic and updates the parent workset counter.
#[instrument(
    level = "info",
    skip(nucl, repo, token),
    fields(actor_user_id = %token.user_id),
)]
pub async fn delete<N, C, R>(
    (nucl, repo): (&N, &R),
    token: UserToken,
    id: String,
) -> BaseRest<()>
where
    C: Context + Send,
    N: Nucl<Context = C, Error = BaseError> + Sync,
    C::Level: AtLeast<Serial>,
    R: SubtreeRepo<C> + WorksetRepo<C> + MemberRepo<C> + Send + Sync,
{
    use crate::complex::comic::perm as comic_perm_complex;

    let () = nucl
        .coord(async move |context| {
            //
            let delete_scope = LockSubtreeDeleteScope {
                root: SubtreeRoot::Comic { id: &id },
            }
            .step_on(repo, context)
            .await?;

            let member_info = FindMemberInfo {
                user_id: &token.user_id,
                team_id: delete_scope.team_id(),
            }
            .step_on(repo, context)
            .await?;

            let Some(member_info) = member_info else {
                //
                return Err(expected_error! {
                    ExpectedVariant::Perm,
                    message: trl("error-team-member-required");
                    "team membership required",
                });
            };

            comic_perm_complex::ensure_user_can_delete(&member_info)?;

            MarkSubtree {
                scope: &delete_scope,
            }
            .step_on(repo, context)
            .await?;

            let SubtreeDeleteScope::Comic { workset_id, .. } = delete_scope
            else {
                //
                return Err(unrecoverable_error! {
                    message: "comic deletion returned a different scope".into();
                    comic_id = %id,
                    team_id = %delete_scope.team_id(),
                    "comic deletion returned a different scope",
                });
            };

            UpdateWorksetComicCount {
                id: &workset_id,
                delta: -1,
            }
            .step_on(repo, context)
            .await?;

            accept!(())
        })
        .await?;

    accept!(())
}

/// Replace ordered comic tags or delete the collection when it is empty.
#[instrument(
    level = "info",
    skip(nucl, repo, token, instr),
    fields(actor_user_id = %token.user_id),
)]
pub async fn set_tags<N, C, R>(
    (nucl, repo): (&N, &R),
    token: UserToken,
    id: String,
    instr: PutComicTagsInstr,
) -> BaseRest<()>
where
    C: Context + Send,
    N: Nucl<Context = C, Error = BaseError> + Sync,
    C::Level: AtLeast<ReptRead>,
    R: ComicRepo<C> + TeamRepo<C> + MemberRepo<C> + Send + Sync,
{
    use crate::complex::comic::perm as comic_perm_complex;

    let () = nucl
        .coord(async move |context| {
            //
            let member_info = MemberLoader::load_info_from_comic(
                repo,
                LoadMode::Step { context },
                &token.user_id,
                &id,
            )
            .await?;

            comic_perm_complex::ensure_user_can_update_info(&member_info)?;

            let comic_info = GetComicInfoExcluded {
                id: &id,
                incls: &[],
            }
            .step_on(repo, context)
            .await?;

            comic_complex::ensure_comic_writable(&comic_info)?;

            if instr.tags.is_empty() {
                //
                return DeleteComicTags { id: &id }
                    .step_on(repo, context)
                    .await;
            }

            tag_complex::ensure_unique(&instr.tags)?;

            UpsertComicTags {
                id: &id,
                tags: &instr.tags,
            }
            .step_on(repo, context)
            .await
        })
        .await?;

    accept!(())
}

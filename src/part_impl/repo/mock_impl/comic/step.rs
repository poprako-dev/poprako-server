use poprako_orchestra::Step;
use tracing::instrument;

use crate::model::read::proj::comic::ComicInfo;
use crate::part::nucl::ReptRead;
use crate::part::repo::oper::comic::{
    AllocComicChapterIndex, CreateComic, DeleteComicTags, GetComicInfo,
    GetComicInfoExcluded, ListComicInfos, TouchComicLastActive,
    UpdateComicChapterCount, UpsertComicTags,
};
use crate::part_impl::repo::mock_impl::comic::{
    get_comic_info, list_comic_infos,
};
use crate::part_impl::repo::mock_impl::nucl::apply_signed_delta;
use crate::part_impl::repo::mock_impl::{Mock, MockContext, expected, now};
use crate::result::BaseError;

impl<'a> Step<CreateComic<'a>, MockContext> for Mock {
    // Use base errors for create step inside transaction context.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    // Check id collision, then insert a new comic model and return snapshot.
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &CreateComic<'a>,
    ) -> Result<ComicInfo, Self::Error> {
        //
        if context
            .state
            .comics
            .iter()
            .any(|comic| comic.id == oper.entry.id)
        {
            return Err(expected("error-already-exists"));
        }

        let time = now();

        let comic = ComicInfo {
            id: oper.entry.id.clone(),
            workset_id: oper.entry.workset_id.to_string(),
            index: oper.entry.index,
            title: oper.entry.trimmed_title().to_owned(),
            author: oper.entry.trimmed_author().to_owned(),
            description: oper.entry.trimmed_description().map(str::to_owned),
            chapter_count: 0,
            creator_id: oper.entry.creator_id.to_string(),
            workset: None,
            team: None,
            creator: None,
            tags: None,
            last_active_at: time,
            archived_at: None,
            created_at: time,
            updated_at: time,
        };

        context.state.comics.push(comic.clone());

        accept!(comic)
    }
}

impl<'a, 'b> Step<GetComicInfo<'a, 'b>, MockContext> for Mock {
    // Use base errors for mocked transaction get.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    // Load one comic and resolve its requested includes.
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &GetComicInfo<'a, 'b>,
    ) -> Result<ComicInfo, Self::Error> {
        get_comic_info(&context.state, oper.id, oper.incls)
    }
}

impl<'a, 'b> Step<GetComicInfoExcluded<'a, 'b>, MockContext> for Mock {
    // Use base errors for excluded projection get operation.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    // Reuse shared read helper, applying exclusion-aware include list.
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &GetComicInfoExcluded<'a, 'b>,
    ) -> Result<ComicInfo, Self::Error> {
        get_comic_info(&context.state, oper.id, oper.incls)
    }
}

impl<'a> Step<ListComicInfos<'a>, MockContext> for Mock {
    // Use base errors for transaction list operation.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    // Return list using shared filtering/sorting/page helper.
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &ListComicInfos<'a>,
    ) -> Result<Vec<ComicInfo>, Self::Error> {
        accept!(list_comic_infos(&context.state, oper.spec))
    }
}

impl<'a> Step<AllocComicChapterIndex<'a>, MockContext> for Mock {
    // Use base errors for chapter index allocation in mock.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    // Validate existence and compute next chapter index from current count.
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &AllocComicChapterIndex<'a>,
    ) -> Result<usize, Self::Error> {
        //
        // Validate comic exists before computing chapter count.
        if context.state.deleted_comic_ids.contains(oper.id) {
            return Err(expected("error-comic-not-found"));
        }

        context
            .state
            .comics
            .iter()
            .find(|comic| comic.id == oper.id)
            .ok_or_else(|| expected("error-comic-not-found"))?;

        let index = context
            .state
            .chapters
            .iter()
            .filter(|chapter_info| chapter_info.comic_id == oper.id)
            .count();

        accept!(index)
    }
}

impl<'a> Step<UpdateComicChapterCount<'a>, MockContext> for Mock {
    // Use base errors for chapter count updates in mock.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    // Update chapter count with delta and refresh the timestamp.
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &UpdateComicChapterCount<'a>,
    ) -> Result<(), Self::Error> {
        //
        // Locate comic row and apply chapter count delta.
        if context.state.deleted_comic_ids.contains(oper.id) {
            return Err(expected("error-comic-not-found"));
        }

        let comic = context
            .state
            .comics
            .iter_mut()
            .find(|comic| comic.id == oper.id)
            .ok_or_else(|| expected("error-comic-not-found"))?;

        apply_signed_delta(&mut comic.chapter_count, oper.delta)?;

        comic.updated_at = now();

        accept!(())
    }
}

impl<'a> Step<TouchComicLastActive<'a>, MockContext> for Mock {
    // Use base errors for updating comic heartbeat timestamps.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    // Refresh last-active and updated timestamps for heartbeat signals.
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &TouchComicLastActive<'a>,
    ) -> Result<(), Self::Error> {
        //
        // Update both heartbeat and updated timestamps.
        if context.state.deleted_comic_ids.contains(oper.id) {
            return Err(expected("error-comic-not-found"));
        }

        let comic = context
            .state
            .comics
            .iter_mut()
            .find(|comic| comic.id == oper.id)
            .ok_or_else(|| expected("error-comic-not-found"))?;

        comic.last_active_at = now();

        comic.updated_at = now();

        accept!(())
    }
}

impl Step<UpsertComicTags<'_>, MockContext> for Mock {
    // Tag changes share the permission check's transaction.
    type Level = ReptRead;

    // Adapter failures use the server error type.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &UpsertComicTags<'_>,
    ) -> Result<(), Self::Error> {
        context
            .state
            .comic_tags
            .insert(oper.id.to_owned(), oper.tags.to_vec());

        accept!(())
    }
}

impl Step<DeleteComicTags<'_>, MockContext> for Mock {
    // Tag changes share the permission check's transaction.
    type Level = ReptRead;

    // Adapter failures use the server error type.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &DeleteComicTags<'_>,
    ) -> Result<(), Self::Error> {
        context.state.comic_tags.remove(oper.id);

        accept!(())
    }
}

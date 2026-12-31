use poprako_orchestra::Oper;

use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::spec::comic::ComicListSpec;
use crate::model::write::comic::ComicRepl;
use crate::shape::write::comic::ComicEntryShape;
use crate::value::comic::ComicInclOpt;

/// Creates a new comic with the given entry.
#[derive(Oper)]
#[oper(output = ComicInfo)]
pub struct CreateComic<'a> {
    /// The comic entry to insert.
    pub entry: &'a ComicEntryShape<'a>,
}

/// Retrieves a single comic's info by ID with optional includes.
#[derive(Oper)]
#[oper(output = ComicInfo)]
pub struct GetComicInfo<'a, 'b> {
    /// The comic ID.
    pub id: &'a str,
    /// Which relations to include in the response.
    pub incls: &'b [ComicInclOpt],
}

/// Lists comics matching the given spec.
#[derive(Oper)]
#[oper(output = Vec<ComicInfo>)]
pub struct ListComicInfos<'a> {
    /// The filter and pagination specification.
    pub spec: &'a ComicListSpec,
}

/// Retrieves a single comic's info with excluded relations omitted.
#[derive(Oper)]
#[oper(output = ComicInfo)]
pub struct GetComicInfoExcluded<'a, 'b> {
    /// The comic ID.
    pub id: &'a str,
    /// Which relations to exclude from the response.
    pub incls: &'b [ComicInclOpt],
}

/// Updates an existing comic's fields.
#[derive(Oper)]
#[oper(output = ())]
pub struct UpdateComic<'a> {
    /// The update payload.
    pub update: &'a ComicRepl,
}

/// Allocates a new chapter index for a comic.
#[derive(Oper)]
#[oper(output = usize)]
pub struct AllocComicChapterIndex<'a> {
    /// The comic ID.
    pub id: &'a str,
}

/// Adjusts a comic's chapter count by the given delta.
#[derive(Oper)]
#[oper(output = ())]
pub struct UpdateComicChapterCount<'a> {
    /// The comic ID.
    pub id: &'a str,
    /// The delta to apply (positive or negative).
    pub delta: i32,
}

/// Updates a comic's last-active timestamp to now.
#[derive(Oper)]
#[oper(output = ())]
pub struct TouchComicLastActive<'a> {
    /// The comic ID.
    pub id: &'a str,
}

/// Replace the complete ordered tag array for one comic.
#[derive(Oper)]
#[oper(output = ())]
pub struct UpsertComicTags<'a> {
    /// Owning comic ID.
    pub id: &'a str,
    /// Non-empty replacement array.
    pub tags: &'a [String],
}

/// Clear the tags of one comic, including an already empty collection.
#[derive(Oper)]
#[oper(output = ())]
pub struct DeleteComicTags<'a> {
    /// Owning comic ID.
    pub id: &'a str,
}

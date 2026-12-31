//! Benchmark-only access to CPU-intensive application operations.
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use time::OffsetDateTime;

use crate::complex::chapter_port::{
    export_translation as chapter_translation_export_complex,
    import_translation as chapter_translation_import_complex,
};
use crate::complex::comic_archive as comic_archive_complex;
use crate::model::read::proj::assignment::AssignmentInfo;
use crate::model::read::proj::chapter::ChapterInfo;
use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::proj::comic_archive::{
    ComicArchiveChapterSnapshot, ComicArchivePageSourceSnapshot,
    ComicArchiveSnapshot,
};
use crate::model::read::proj::page_source::PageSourceInfo;
use crate::model::read::proj::unit::{UnitInfo, UnitOrder};
use crate::model::read::proj::user::UserInfo;
use crate::model::read::proj::workset::WorksetInfo;
use crate::model::shared::unit::UnitCoord;
use crate::value::chapter::mask::StageMask;
use crate::value::role::{RoleField, RoleMask};

// Number of chapters generated in the synthetic benchmark archive payload.
const CHAPTER_COUNT: usize = 8;

// Number of pages included in each benchmark chapter snapshot.
const PAGE_SOURCE_COUNT: u16 = 8;

// Number of units included on each benchmark page.
const UNIT_COUNT: u16 = 48;

/// Benchmarks archive preparation for a large comic snapshot.
pub struct ArchiveInput(ComicArchiveSnapshot);

/// Builds one large comic-archive input outside the benchmark measurement.
pub fn archive_input() -> Option<ArchiveInput> {
    archive_snapshot().map(ArchiveInput)
}

/// Runs archive preparation for a pre-built large comic snapshot.
pub async fn prepare_archive(archive_input: ArchiveInput) -> bool {
    //
    let ArchiveInput(comic_archive_snapshot) = archive_input;

    comic_archive_complex::prepare_entry(
        comic_archive_snapshot,
        "benchmark-user".into(),
        OffsetDateTime::UNIX_EPOCH,
    )
    .await
    .is_ok()
}

/// Benchmarks `LabelPlus` parsing with a repeated real-world import payload.
#[must_use]
pub fn parse_label_plus() -> bool {
    //
    chapter_translation_import_complex::parse_label_plus(label_plus_content())
        .is_ok()
}

/// Benchmarks `PopRaKo` JSON parsing with a large generated project payload.
#[must_use]
pub fn parse_poprako() -> bool {
    chapter_translation_import_complex::parse_poprako(poprako_content()).is_ok()
}

/// Benchmarks `LabelPlus` rendering for a large page-and-unit collection.
pub struct LabelPlusExportInput {
    /// source pages of the exported chapter used in the benchmark.
    pages: Vec<PageSourceInfo>,
    /// Translation units keyed by their parent page ID.
    units_by_page_source_id: HashMap<String, Vec<UnitInfo>>,
}

/// Builds one large `LabelPlus` export input outside the benchmark measurement.
#[must_use]
pub fn label_plus_export_input() -> LabelPlusExportInput {
    export_input()
}

/// Renders `LabelPlus` output for a pre-built page-and-unit collection.
#[must_use]
pub fn make_label_plus(label_plus_export_input: &LabelPlusExportInput) -> bool {
    //
    !chapter_translation_export_complex::make_label_plus(
        &label_plus_export_input.pages,
        &label_plus_export_input.units_by_page_source_id,
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    )
    .is_empty()
}

/// Benchmarks linked-list reconstruction over one maximum-size source page.
pub struct UnitOrderInput(Vec<UnitOrder>);

/// Builds an unordered maximum-size Unit chain.
#[must_use]
pub fn unit_order_input() -> UnitOrderInput {
    //
    UnitOrderInput(
        (0..100)
            .map(|index| UnitOrder {
                id: ["unit-", &index.to_string()].concat(),
                next_id: (index < 99).then(|| format!("unit-{}", index + 1)),
                is_hidden: false,
            })
            .rev()
            .collect(),
    )
}

/// Reconstructs visible IDs from a pre-built linked list.
#[must_use]
pub fn order_visible_unit_ids(unit_order_input: UnitOrderInput) -> bool {
    //
    let mut orders_by_id = unit_order_input
        .0
        .into_iter()
        .map(|unit_order| (unit_order.id.clone(), unit_order))
        .collect::<HashMap<_, _>>();

    let successor_ids = orders_by_id
        .values()
        .filter_map(|unit_order| unit_order.next_id.as_ref())
        .collect::<HashSet<_>>();

    let head_ids = orders_by_id
        .keys()
        .filter(|id| !successor_ids.contains(id))
        .cloned()
        .collect::<Vec<_>>();

    let [head_id] = head_ids.as_slice() else {
        return false;
    };

    let mut visible_count = 0;

    let mut current_id = Some(head_id.clone());

    while let Some(id) = current_id {
        //
        let Some(unit_order) = orders_by_id.remove(&id) else {
            return false;
        };

        if !unit_order.is_hidden {
            visible_count += 1;
        }

        current_id = unit_order.next_id;
    }

    visible_count == 100 && orders_by_id.is_empty()
}

// Builds one large benchmark archive snapshot with deterministic content.
fn archive_snapshot() -> Option<ComicArchiveSnapshot> {
    //
    let stages = StageMask::try_from(0).ok()?;

    let archived_at = OffsetDateTime::UNIX_EPOCH;

    let mut chapter_snapshots = Vec::with_capacity(CHAPTER_COUNT);

    for chapter_index in 0..CHAPTER_COUNT {
        //
        let chapter_id = ["chapter-", &chapter_index.to_string()].concat();

        let user_info = user_info(archived_at);

        let assignment_info = AssignmentInfo {
            id: ["assignment-", &chapter_index.to_string()].concat(),
            chapter_id: chapter_id.clone(),
            user_id: "user--00000000001".into(),
            user: Some(user_info),
            chapter: None,
            roles: RoleMask::from(RoleField::TRANSLATOR),
            created_at: archived_at,
            updated_at: archived_at,
        };

        let mut page_source_snapshots =
            Vec::with_capacity(usize::from(PAGE_SOURCE_COUNT));

        for page_source_index in 0..PAGE_SOURCE_COUNT {
            //
            let page_source_id = [
                "page-",
                &chapter_index.to_string(),
                "-",
                &page_source_index.to_string(),
            ]
            .concat();

            let mut unit_infos = Vec::with_capacity(usize::from(UNIT_COUNT));

            for unit_index in 0..UNIT_COUNT {
                //
                unit_infos.push(unit_info(
                    &page_source_id,
                    chapter_index,
                    page_source_index,
                    unit_index,
                    archived_at,
                ));
            }

            page_source_snapshots.push(ComicArchivePageSourceSnapshot {
                page_source_info: PageSourceInfo {
                    id: page_source_id,
                    chapter_id: chapter_id.clone(),
                    index: usize::from(page_source_index),
                    total_unit_count: usize::from(UNIT_COUNT),
                    translated_unit_count: usize::from(UNIT_COUNT),
                    proofread_unit_count: usize::from(UNIT_COUNT),
                    created_at: archived_at,
                    updated_at: archived_at,
                },
                unit_infos,
            });
        }

        chapter_snapshots.push(ComicArchiveChapterSnapshot {
            page_artwork_snapshots: Vec::new(),
            chapter_info: ChapterInfo {
                confirmed_artwork_ver: None,
                id: chapter_id,
                comic_id: "comic--00000000001".into(),
                comic: None,
                is_pinned: chapter_index == 0,
                index: chapter_index,
                subtitle: ["Chapter ", &chapter_index.to_string()].concat(),
                page_source_count: usize::from(PAGE_SOURCE_COUNT),
                total_unit_count: usize::from(PAGE_SOURCE_COUNT * UNIT_COUNT),
                translated_unit_count: usize::from(
                    PAGE_SOURCE_COUNT * UNIT_COUNT,
                ),
                proofread_unit_count: usize::from(
                    PAGE_SOURCE_COUNT * UNIT_COUNT,
                ),
                stages,
                creator_id: "user--00000000001".into(),
                creator: None,
                created_at: archived_at,
                updated_at: archived_at,
            },
            assignment_infos: vec![assignment_info],
            workflow_record_infos: Vec::new(),
            page_source_snapshots,
        });
    }

    Some(comic_archive_snapshot(archived_at, chapter_snapshots))
}

// Returns cached benchmark LabelPlus text for parse benchmarks.
fn label_plus_content() -> &'static str {
    // Cached benchmark LabelPlus text.
    static CONTENT: OnceLock<String> = OnceLock::new();

    CONTENT
        .get_or_init(|| {
            include_str!("../tests/materials/translations.lp.txt").repeat(64)
        })
        .as_str()
}

// Loads benchmark Poprako payload text used by import benchmarks.
fn poprako_content() -> &'static str {
    // Cached benchmark Poprako payload text.
    static CONTENT: OnceLock<String> = OnceLock::new();

    CONTENT
        .get_or_init(|| {
            //
            let unit_strings = (1..=2_000)
                .map(|index| {
                    //
                    [
                        "{\"id\":\"unit-", &index.to_string(),
                        "\",\"x\":1.0,\"y\":2.0,\"index_in_page\":", &index.to_string(),
                        ",\"is_inbox\":true,\"translated_text\":\"translated\",\"prooved_text\":\"proofread\",\"is_prooved\":true}",
                    ].concat()
                })
                .collect::<Vec<_>>();

            let units = unit_strings.join(",");

            [
                "{\"author\":\"benchmark\",\"title\":\"benchmark\",\"pages\":[{\"image_filename\":\"001.png\",\"units\":[",
                &units,
                "]}]}",
            ].concat()
        })
        .as_str()
}

// Builds a deterministic large payload reused by export benchmarks.
fn export_input() -> LabelPlusExportInput {
    //
    let archived_at = OffsetDateTime::UNIX_EPOCH;

    let mut pages = Vec::with_capacity(usize::from(PAGE_SOURCE_COUNT) * 8);

    let mut units_by_page_source_id = HashMap::new();

    for page_source_index in 0..(PAGE_SOURCE_COUNT * 8) {
        //
        let page_source_id = ["page-", &page_source_index.to_string()].concat();

        let unit_infos = (0..UNIT_COUNT)
            .map(|unit_index| {
                //
                unit_info(
                    &page_source_id,
                    0,
                    page_source_index,
                    unit_index,
                    archived_at,
                )
            })
            .collect();

        pages.push(PageSourceInfo {
            id: page_source_id.clone(),
            chapter_id: "chapter--00000000001".into(),
            index: usize::from(page_source_index),
            total_unit_count: usize::from(UNIT_COUNT),
            translated_unit_count: usize::from(UNIT_COUNT),
            proofread_unit_count: usize::from(UNIT_COUNT),
            created_at: archived_at,
            updated_at: archived_at,
        });

        units_by_page_source_id.insert(page_source_id, unit_infos);
    }

    LabelPlusExportInput {
        pages,
        units_by_page_source_id,
    }
}

// Builds a deterministic user profile used in generated archive fixtures.
fn user_info(archived_at: OffsetDateTime) -> UserInfo {
    UserInfo {
        id: "user--00000000001".into(),
        qid: "benchmark-qid".into(),
        nickname: "benchmark-user".into(),
        is_sadmin: false,
        last_active_at: archived_at,
        created_at: archived_at,
        updated_at: archived_at,
    }
}

// Builds one deterministic page unit used by both archive and export fixtures.
fn unit_info(
    page_source_id: &str,
    chapter_index: usize,
    page_source_index: u16,
    unit_index: u16,
    archived_at: OffsetDateTime,
) -> UnitInfo {
    UnitInfo {
        id: [
            "unit-",
            &chapter_index.to_string(),
            "-",
            &page_source_index.to_string(),
            "-",
            &unit_index.to_string(),
        ]
        .concat(),
        page_source_id: page_source_id.into(),
        next_id: (unit_index + 1 < UNIT_COUNT).then(|| {
            //
            format!(
                "unit-{}-{}-{}",
                chapter_index,
                page_source_index,
                unit_index + 1
            )
        }),
        is_bubble: unit_index.is_multiple_of(2),
        is_flagged: false,
        is_proofread: true,
        coord: UnitCoord {
            x_coord: f64::from(unit_index),
            y_coord: f64::from(page_source_index),
        },
        typography_note: None,
        translation_note: None,
        translated_text: Some(
            [
                "Translated text for chapter ",
                &chapter_index.to_string(),
                ", page ",
                &page_source_index.to_string(),
                ", unit ",
                &unit_index.to_string(),
                ".",
            ]
            .concat(),
        ),
        last_translator_id: Some("user--00000000001".into()),
        proofread_text: Some(
            [
                "Proofread text for chapter ",
                &chapter_index.to_string(),
                ", page ",
                &page_source_index.to_string(),
                ", unit ",
                &unit_index.to_string(),
                ".",
            ]
            .concat(),
        ),
        last_proofreader_id: Some("user--00000000001".into()),
        hidden_at: None,
        created_at: archived_at,
        updated_at: archived_at,
    }
}

// Builds the root Comic and Workset snapshot around generated Chapters.
fn comic_archive_snapshot(
    archived_at: OffsetDateTime,
    chapter_snapshots: Vec<ComicArchiveChapterSnapshot>,
) -> ComicArchiveSnapshot {
    ComicArchiveSnapshot {
        comic_info: ComicInfo {
            id: "comic--00000000001".into(),
            workset_id: "workset--00000000001".into(),
            index: 0,
            title: "Benchmark Comic".into(),
            author: "Benchmark Author".into(),
            description: Some("Benchmark archive payload".into()),
            chapter_count: CHAPTER_COUNT,
            creator_id: "user--00000000001".into(),
            workset: None,
            team: None,
            creator: None,
            tags: None,
            last_active_at: archived_at,
            archived_at: None,
            created_at: archived_at,
            updated_at: archived_at,
        },
        workset_info: WorksetInfo {
            id: "workset--00000000001".into(),
            team_id: "team--00000000001".into(),
            index: 0,
            name: "Benchmark Workset".into(),
            description: None,
            comic_count: 1,
            created_at: archived_at,
            updated_at: archived_at,
        },
        chapter_snapshots,
    }
}

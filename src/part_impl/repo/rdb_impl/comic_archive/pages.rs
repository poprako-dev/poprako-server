//! Locked source page and Unit snapshots for comic archives.
use std::collections::HashMap;

use diesel::prelude::{
    ExpressionMethods as _, QueryDsl as _, SelectableHelper as _,
};
use diesel_async::RunQueryDsl as _;

use poprako_rdb_core::RdbConn;

use crate::complex::unit::sequence as unit_sequence_complex;
use crate::model::read::proj::comic_archive::ComicArchivePageSourceSnapshot;
use crate::model::read::proj::page_source::PageSourceInfo;
use crate::model::read::proj::unit::UnitInfo;
use crate::part_impl::repo::rdb_impl::entity::page_source::PageSourceInfoRecord;
use crate::part_impl::repo::rdb_impl::entity::unit::UnitInfoRecord;
use crate::part_impl::repo::rdb_impl::schema::t_page_source::dsl::{
    f_chapter_id as page_source_chapter_id, f_id as page_source_id,
    f_index as page_source_index, t_page_source,
};
use crate::part_impl::repo::rdb_impl::schema::t_unit::dsl::{
    f_page_source_id as unit_page_source_id, t_unit,
};
use crate::result::BaseRest;
use crate::shared::result::diesel;

/// Locks ordered source pages with their translation Units.
pub async fn load_archive_page_sources(
    conn: &mut RdbConn,
    source_chapter_ids: &[String],
) -> BaseRest<(Vec<PageSourceInfo>, Vec<UnitInfo>)> {
    //
    let page_source_records = t_page_source
        .filter(page_source_chapter_id.eq_any(source_chapter_ids))
        .select(PageSourceInfoRecord::as_select())
        .order_by((
            page_source_chapter_id.asc(),
            page_source_index.asc(),
            page_source_id.asc(),
        ))
        .for_update()
        .load::<PageSourceInfoRecord>(conn)
        .await
        .map_err(diesel)?;

    let page_source_infos = page_source_records
        .into_iter()
        .map(TryInto::try_into)
        .collect::<BaseRest<Vec<PageSourceInfo>>>()?;

    let source_page_source_ids = page_source_infos
        .iter()
        .map(|page_source_info| page_source_info.id.clone())
        .collect::<Vec<_>>();

    let unit_records = t_unit
        .filter(unit_page_source_id.eq_any(&source_page_source_ids))
        .select(UnitInfoRecord::as_select())
        .order_by(unit_page_source_id.asc())
        .for_update()
        .load::<UnitInfoRecord>(conn)
        .await
        .map_err(diesel)?;

    let unit_infos = unit_records
        .into_iter()
        .map(Into::into)
        .collect::<Vec<UnitInfo>>();

    accept!((page_source_infos, unit_infos))
}

/// Assembles ordered source page details after all descendant records have been locked.
pub fn assemble_page_source_snapshots(
    page_source_infos: Vec<PageSourceInfo>,
    unit_infos: Vec<UnitInfo>,
) -> BaseRest<HashMap<String, Vec<ComicArchivePageSourceSnapshot>>> {
    //
    let mut unit_infos_by_page = HashMap::new();

    for unit_info in unit_infos {
        //
        unit_infos_by_page
            .entry(unit_info.page_source_id.clone())
            .or_insert_with(Vec::new)
            .push(unit_info);
    }

    let mut page_source_snapshots_by_chapter = HashMap::new();

    for page_source_info in page_source_infos {
        //
        let mut unit_infos = unit_infos_by_page
            .remove(&page_source_info.id)
            .unwrap_or_default();

        unit_sequence_complex::order_units(
            &mut unit_infos,
            |unit_info| unit_info.id.as_str(),
            |unit_info| unit_info.next_id.as_deref(),
        )?;

        unit_infos.retain(|unit_info| unit_info.hidden_at.is_none());

        page_source_snapshots_by_chapter
            .entry(page_source_info.chapter_id.clone())
            .or_insert_with(Vec::new)
            .push(ComicArchivePageSourceSnapshot {
                page_source_info,
                unit_infos,
            });
    }

    accept!(page_source_snapshots_by_chapter)
}

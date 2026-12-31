// Run orchestration for comic opers.
mod run;
// Step orchestration for comic opers.
mod step;

use crate::complex::comic as comic_complex;
use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::proj::team::TeamInfo;
use crate::model::read::proj::user::UserInfo;
use crate::model::read::proj::workset::WorksetInfo;
use crate::model::read::spec::comic::ComicListSpec;
use crate::part_impl::repo::mock_impl::{MockState, expected};
use crate::result::BaseRest;
use crate::value::chapter::mask::StageMask;
use crate::value::comic::{ComicInclOpt, ComicStatus};
use crate::value::incl::expand_incl_opts;
use crate::value::index::user_index_to_stored_index;

// Find and clone a workset from mock storage by id.
fn find_workset(state: &MockState, workset_id: &str) -> Option<WorksetInfo> {
    //
    state
        .worksets
        .iter()
        .find(|workset_info| workset_info.id == workset_id)
        .cloned()
}

// Resolve the team owner of a workset for relation enrichment.
fn find_team_for_workset(
    state: &MockState,
    workset: &WorksetInfo,
) -> Option<TeamInfo> {
    //
    state
        .teams
        .iter()
        .find(|team_info| team_info.id == workset.team_id)
        .cloned()
}

// Resolve a user from mock state for creator relation enrichment.
fn find_user(state: &MockState, user_id: &str) -> Option<UserInfo> {
    //
    state
        .users
        .iter()
        .find(|user_info| user_info.id == user_id)
        .cloned()
}

// Populate workset field when workset include is requested.
fn apply_workset_incl(
    state: &MockState,
    comic_info: &mut ComicInfo,
    include_workset: bool,
) {
    //
    comic_info.workset = None;

    if include_workset {
        comic_info.workset = find_workset(state, &comic_info.workset_id);
    }
}

// Populate team field when team include is requested.
fn apply_team_incl(
    state: &MockState,
    comic_info: &mut ComicInfo,
    include_team: bool,
) {
    //
    comic_info.team = None;

    if !include_team {
        return;
    }

    let Some(workset_info) = &comic_info.workset else {
        return;
    };

    comic_info.team = find_team_for_workset(state, workset_info);
}

// Populate creator/workset/team fields according to include options.
fn apply_creator_incl(
    state: &MockState,
    comic_info: &mut ComicInfo,
    include_creator: bool,
) {
    //
    comic_info.creator = None;

    if include_creator {
        comic_info.creator = find_user(state, &comic_info.creator_id);
    }
}

// Apply relation includes to a comic summary in a stable order.
fn apply_comic_incls(
    state: &MockState,
    comic_info: &mut ComicInfo,
    incl: &[ComicInclOpt],
) {
    //
    comic_info.workset = None;

    comic_info.team = None;

    comic_info.creator = None;

    comic_info.tags = None;

    for incl in expand_incl_opts(incl) {
        //
        match incl {
            //
            ComicInclOpt::Workset => {
                apply_workset_incl(state, comic_info, true);
            }

            ComicInclOpt::WorksetTeam => {
                apply_team_incl(state, comic_info, true);
            }

            ComicInclOpt::Tags => {
                comic_info.tags = Some(
                    state
                        .comic_tags
                        .get(&comic_info.id)
                        .cloned()
                        .unwrap_or_default(),
                );
            }

            ComicInclOpt::Creator => {
                apply_creator_incl(state, comic_info, true);
            }
        }
    }
}

// Check title/index fuzzy condition for list filtering.
fn comic_matches_fuzzy(comic_info: &ComicInfo, fuzzy_title: &str) -> bool {
    //
    let composed_title = comic_complex::compose_title(
        comic_info.index,
        &comic_info.author,
        &comic_info.title,
    )
    .to_lowercase();

    let fuzzy_title = fuzzy_title.to_lowercase();

    if composed_title.contains(fuzzy_title.as_str()) {
        return true;
    }

    fuzzy_title
        .trim()
        .parse()
        .ok()
        .and_then(user_index_to_stored_index)
        .is_some_and(|index| comic_info.index == index)
}

// Check whether a comic matches list scope constraints.
fn comic_matches_stages(
    state: &MockState,
    comic_info: &ComicInfo,
    stages: Option<StageMask>,
) -> bool {
    //
    stages.is_none_or(|stage_mask| {
        //
        state
            .chapters
            .iter()
            .find(|chapter_info| {
                chapter_info.comic_id == comic_info.id && chapter_info.is_pinned
            })
            .is_some_and(|chapter_info| {
                chapter_info.stages.matches_filter(stage_mask)
            })
    })
}

// Check whether a comic matches its requested lifecycle status.
fn comic_matches_status(
    comic_info: &ComicInfo,
    status: Option<ComicStatus>,
) -> bool {
    //
    match status {
        //
        Some(ComicStatus::Active) => comic_info.archived_at.is_none(),

        Some(ComicStatus::Archived) => comic_info.archived_at.is_some(),

        None => true,
    }
}

// Load one comic and hydrate include fields.
fn get_comic_info(
    state: &MockState,
    id: &str,
    incls: &[ComicInclOpt],
) -> BaseRest<ComicInfo> {
    //
    let mut comic_info = state
        .comics
        .iter()
        .find(|comic_info| {
            comic_info.id == id && !state.deleted_comic_ids.contains(id)
        })
        .cloned()
        .ok_or_else(|| expected("error-comic-not-found"))?;

    apply_comic_incls(state, &mut comic_info, incls);

    accept!(comic_info)
}

// Build filtered, sorted and paginated comic lists.
fn list_comic_infos(state: &MockState, spec: &ComicListSpec) -> Vec<ComicInfo> {
    //
    let mut comic_infos = state
        .comics
        .iter()
        .filter(|comic_info| comic_info.workset_id == spec.workset_id)
        .filter(|comic_info| !state.deleted_comic_ids.contains(&comic_info.id))
        .filter(|comic_info| {
            //
            spec.trimmed_fuzzy_title()
                .is_none_or(|keyword| comic_matches_fuzzy(comic_info, keyword))
        })
        .filter(|comic_info| {
            comic_matches_stages(state, comic_info, spec.stages)
        })
        .filter(|comic_info| comic_matches_status(comic_info, spec.status))
        .cloned()
        .collect::<Vec<_>>();

    comic_infos.sort_by(|left, right| {
        //
        right
            .last_active_at
            .cmp(&left.last_active_at)
            .then_with(|| left.index.cmp(&right.index))
    });

    for comic_info in &mut comic_infos {
        apply_comic_incls(state, comic_info, &spec.incl);
    }

    let offset = spec.offset as usize;

    let limit = spec.limit.get() as usize;

    if offset >= comic_infos.len() {
        Vec::new()
    } else {
        //
        let end = std::cmp::min(offset + limit, comic_infos.len());

        (*comic_infos.get(offset..end).unwrap()).to_vec()
    }
}

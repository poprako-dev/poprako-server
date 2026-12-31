//! In-memory reads of team-scoped member workloads.
use poprako_orchestra::Run;
use tracing::instrument;

use crate::model::read::proj::assignment::AssignmentInfo;
use crate::model::read::proj::chapter::ChapterInfo;
use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::proj::member::{
    MemberInfo, MemberParticipationInfo, MemberParticipationRoleInfo,
};
use crate::part::repo::oper::member::ListMemberParticipations;
use crate::part_impl::repo::mock_impl::{Mock, MockState};
use crate::result::{BaseError, BaseRest};
use crate::value::chapter::stage::{Stage, StagePhase};
use crate::value::member::MemberWorkingState;
use crate::value::role::RoleField;

impl Run<ListMemberParticipations<'_>> for Mock {
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &ListMemberParticipations<'_>,
    ) -> BaseRest<Vec<MemberParticipationInfo>> {
        let state = self.state.lock().unwrap();

        let member = super::get_member_by_id(&state, oper.member_id)?;

        let mut assignments = scoped_assignments(&state, &member)
            .filter(|(assignment, chapter, _)| {
                !oper.unfinished_only || is_unfinished(assignment, chapter)
            })
            .collect::<Vec<_>>();

        assignments.sort_by(|(left, ..), (right, ..)| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| left.id.cmp(&right.id))
        });

        let participations = assignments
            .into_iter()
            .skip(oper.offset as usize)
            .take(oper.limit.get() as usize)
            .map(|(assignment, chapter, comic)| MemberParticipationInfo {
                assignment_id: assignment.id.clone(),
                chapter_id: chapter.id.clone(),
                chapter_index: chapter.index,
                chapter_subtitle: chapter.subtitle.clone(),
                comic_id: comic.id.clone(),
                comic_title: comic.title.clone(),
                roles: assigned_stages(assignment)
                    .map(|(role, stage)| {
                        // The mock keeps workflow phases and update times.
                        MemberParticipationRoleInfo {
                            role,
                            assigned_at: assignment.updated_at,
                            completed_at: (is_completed(chapter, stage)
                                || is_completed(chapter, Stage::Publish))
                            .then_some(chapter.updated_at),
                        }
                    })
                    .collect(),
            })
            .collect();

        drop(state);

        accept!(participations)
    }
}

/// Sets the workload based on current assignments in the member's team.
pub fn populate_working_state(state: &MockState, member: &mut MemberInfo) {
    let busy = scoped_assignments(state, member)
        .any(|(assignment, chapter, _)| is_unfinished(assignment, chapter));

    member.working_state = Some(MemberWorkingState::Idle);

    if busy {
        member.working_state = Some(MemberWorkingState::Busy);
    }
}

fn scoped_assignments<'a>(
    state: &'a MockState,
    member: &'a MemberInfo,
) -> impl Iterator<Item = (&'a AssignmentInfo, &'a ChapterInfo, &'a ComicInfo)>
{
    state
        .assignments
        .iter()
        .filter(|assignment| assignment.user_id == member.user_id)
        .filter_map(|assignment| {
            let chapter = state.chapters.iter().find(|chapter| {
                chapter.id == assignment.chapter_id
                    && !state.deleted_chapter_ids.contains(&chapter.id)
            })?;

            let comic = state.comics.iter().find(|comic| {
                comic.id == chapter.comic_id
                    && !state.deleted_comic_ids.contains(&comic.id)
            })?;

            let workset = state
                .worksets
                .iter()
                .find(|workset| workset.id == comic.workset_id)?;

            let in_team = workset.team_id == member.team_id
                && !state.deleted_workset_ids.contains(&workset.id);

            in_team.then_some((assignment, chapter, comic))
        })
}

fn assigned_stages(
    assignment: &AssignmentInfo,
) -> impl Iterator<Item = (RoleField, Stage)> {
    [
        (RoleField::RAW_PROVIDER, Stage::RawProvide),
        (RoleField::TRANSLATOR, Stage::Translate),
        (RoleField::PROOFREADER, Stage::Proofread),
        (RoleField::TYPESETTER, Stage::TypesetRedraw),
        (RoleField::REDRAWER, Stage::TypesetRedraw),
        (RoleField::REVIEWER, Stage::Review),
        (RoleField::PUBLISHER, Stage::Publish),
    ]
    .into_iter()
    .filter(|(role, _)| assignment.roles.has_any_role(&[*role]))
}

fn is_completed(chapter: &ChapterInfo, stage: Stage) -> bool {
    chapter.stages.has_phase(stage, StagePhase::Completed)
}

fn is_unfinished(assignment: &AssignmentInfo, chapter: &ChapterInfo) -> bool {
    !is_completed(chapter, Stage::Publish)
        && assigned_stages(assignment)
            .any(|(_, stage)| !is_completed(chapter, stage))
}

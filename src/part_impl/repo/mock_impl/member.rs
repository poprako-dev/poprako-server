//! Mock member repository operations for in-memory testing.
// Team-scoped assignment reads.
mod work;

use poprako_orchestra::{Run, Step};
use tracing::instrument;

use crate::model::read::proj::member::MemberInfo;
use crate::model::read::proj::team::TeamInfo;
use crate::model::read::proj::user::UserInfo;
use crate::model::read::spec::member::MemberListSpec;
use crate::model::write::member::MemberEntry;
use crate::part::nucl::ReptRead;
use crate::part::repo::oper::member::{
    CreateMember, DeleteMember, DeleteMemberTags, FindMemberInfo,
    GetMemberInfo, ListMemberInfos, LockTeamMemberInfos, UpdateMember,
    UpsertMemberTags,
};
use crate::part_impl::repo::mock_impl::{
    Mock, MockContext, MockState, expected, now,
};
use crate::result::{BaseError, BaseRest};
use crate::value::member::MemberInclOpt;

fn find_user(state: &MockState, user_id: &str) -> Option<UserInfo> {
    //
    state
        .users
        .iter()
        .find(|user_info| user_info.id == user_id)
        .cloned()
}

fn find_team(state: &MockState, team_id: &str) -> Option<TeamInfo> {
    //
    state
        .teams
        .iter()
        .find(|team_info| {
            team_info.id == team_id && !state.deleted_team_ids.contains(team_id)
        })
        .cloned()
}

// Resolve one member by primary key and return expected error when missing.
fn get_member_by_id(state: &MockState, id: &str) -> BaseRest<MemberInfo> {
    //
    state
        .members
        .iter()
        .find(|member| {
            member.id == id && !state.deleted_team_ids.contains(&member.team_id)
        })
        .cloned()
        .ok_or_else(|| expected("error-member-not-found"))
}

fn apply_user_incl(
    state: &MockState,
    member_info: &mut MemberInfo,
    include_user: bool,
) {
    //
    member_info.user = None;

    if include_user {
        member_info.user = find_user(state, &member_info.user_id);
    }
}

fn apply_team_incl(
    state: &MockState,
    member_info: &mut MemberInfo,
    include_team: bool,
) {
    //
    member_info.team = None;

    if include_team {
        member_info.team = find_team(state, &member_info.team_id);
    }
}

// Insert a new member record after duplicate checks on id and (user, team).
fn create_member(
    state: &mut MockState,
    entry: &MemberEntry,
) -> BaseRest<MemberInfo> {
    //
    if state.deleted_team_ids.contains(&entry.team_id) {
        return Err(expected("error-team-not-found"));
    }

    if state.members.iter().any(|member| member.id == entry.id) {
        return Err(expected("error-already-exists"));
    }

    if state.members.iter().any(|member| {
        member.user_id == entry.user_id && member.team_id == entry.team_id
    }) {
        return Err(expected("error-already-exists"));
    }

    let member = MemberInfo {
        id: entry.id.clone(),
        user_id: entry.user_id.clone(),
        user_nickname: entry.user_nickname.clone(),
        user_last_active_at: now(),
        team_id: entry.team_id.clone(),
        user: None,
        team: None,
        working_state: None,
        tags: None,
        roles: entry.roles,
    };

    state.members.push(member.clone());

    accept!(member)
}

fn find_member_by_user_id_and_team_id(
    state: &MockState,
    user_id: &str,
    team_id: &str,
) -> Option<MemberInfo> {
    //
    if state.deleted_team_ids.contains(team_id) {
        return None;
    }

    state
        .members
        .iter()
        .find(|member| member.user_id == user_id && member.team_id == team_id)
        .cloned()
}

impl<'a> Run<FindMemberInfo<'a>> for Mock {
    // Internal type alias for `Error`.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &FindMemberInfo<'a>,
    ) -> BaseRest<Option<MemberInfo>> {
        //
        let state = self.state.lock().unwrap();

        accept!(find_member_by_user_id_and_team_id(
            &state,
            oper.user_id,
            oper.team_id,
        ))
    }
}

fn get_member_info(
    state: &MockState,
    id: &str,
    incls: &[MemberInclOpt],
) -> BaseRest<MemberInfo> {
    //
    let mut member_info = get_member_by_id(state, id)?;

    let include_user = incls.contains(&MemberInclOpt::User);

    let include_team = incls.contains(&MemberInclOpt::Team);

    apply_user_incl(state, &mut member_info, include_user);

    apply_team_incl(state, &mut member_info, include_team);

    member_info.tags = incls.contains(&MemberInclOpt::Tags).then(|| {
        state
            .member_tags
            .get(&member_info.id)
            .cloned()
            .unwrap_or_default()
    });

    if incls.contains(&MemberInclOpt::WorkingState) {
        work::populate_working_state(state, &mut member_info);
    }

    accept!(member_info)
}

fn list_member_infos(
    state: &MockState,
    spec: &MemberListSpec,
) -> Vec<MemberInfo> {
    //
    let (offset, limit, incls, mut member_infos) = match spec {
        //
        MemberListSpec::User {
            owner_id,
            incl,
            offset,
            limit,
        } => (
            *offset,
            limit.get(),
            incl,
            state
                .members
                .iter()
                .filter(|member_info| member_info.user_id == *owner_id)
                .filter(|member_info| {
                    !state.deleted_team_ids.contains(&member_info.team_id)
                })
                .cloned()
                .collect::<Vec<_>>(),
        ),

        MemberListSpec::Team {
            team_id,
            fuzzy_nickname: _,
            qid: _,
            role,
            incl,
            offset,
            limit,
        } => (
            *offset,
            limit.get(),
            incl,
            state
                .members
                .iter()
                .filter(|member_info| member_info.team_id == *team_id)
                .filter(|member_info| {
                    !state.deleted_team_ids.contains(&member_info.team_id)
                })
                .filter(|member_info| {
                    //
                    spec.trimmed_fuzzy_nickname().is_none_or(|keyword| {
                        member_info.user_nickname.contains(keyword)
                    })
                })
                .filter(|member_info| {
                    //
                    spec.trimmed_qid().is_none_or(|qid| {
                        find_user(state, &member_info.user_id)
                            .is_some_and(|user_info| user_info.qid == qid)
                    })
                })
                .filter(|member_info| {
                    //
                    role.is_none_or(|role| {
                        member_info.roles.has_any_role(&[role])
                    })
                })
                .cloned()
                .collect::<Vec<_>>(),
        ),
    };

    let include_user = incls.contains(&MemberInclOpt::User);

    let include_team = incls.contains(&MemberInclOpt::Team);

    member_infos.sort_by(|left, right| {
        //
        right
            .user_last_active_at
            .cmp(&left.user_last_active_at)
            .then_with(|| left.id.cmp(&right.id))
    });

    let mut page = member_infos
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .collect::<Vec<_>>();

    for member_info in &mut page {
        //
        apply_user_incl(state, member_info, include_user);

        apply_team_incl(state, member_info, include_team);

        member_info.tags = incls.contains(&MemberInclOpt::Tags).then(|| {
            state
                .member_tags
                .get(&member_info.id)
                .cloned()
                .unwrap_or_default()
        });

        if incls.contains(&MemberInclOpt::WorkingState) {
            work::populate_working_state(state, member_info);
        }
    }

    page
}

impl<'a> Run<ListMemberInfos<'a>> for Mock {
    // Internal type alias for `Error`.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn run(
        &self,
        oper: &ListMemberInfos<'a>,
    ) -> BaseRest<Vec<MemberInfo>> {
        //
        let state = self.state.lock().unwrap();

        let ListMemberInfos::Spec { spec } = oper;

        accept!(list_member_infos(&state, spec))
    }
}

impl<'a, 'b> Run<GetMemberInfo<'a, 'b>> for Mock {
    // Internal type alias for `Error`.
    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn run(&self, oper: &GetMemberInfo<'a, 'b>) -> BaseRest<MemberInfo> {
        //
        let state = self.state.lock().unwrap();

        get_member_info(&state, oper.id, oper.incls)
    }
}

impl<'a> Step<CreateMember<'a>, MockContext> for Mock {
    // Internal type alias for `Error`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &CreateMember<'a>,
    ) -> BaseRest<MemberInfo> {
        create_member(&mut context.state, oper.entry)
    }
}

impl<'a> Step<UpdateMember<'a>, MockContext> for Mock {
    // Internal type alias for `Error`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &UpdateMember<'a>,
    ) -> BaseRest<()> {
        //
        match oper {
            //
            UpdateMember::UserNickname { repl } => {
                //
                context
                    .state
                    .members
                    .iter_mut()
                    .filter(|member_info| member_info.user_id == repl.user_id)
                    .for_each(|member_info| {
                        //
                        member_info.user_nickname =
                            repl.trimmed_user_nickname().to_owned();
                    });

                accept!(())
            }

            UpdateMember::Role { update } => {
                //
                let member_info = context
                    .state
                    .members
                    .iter_mut()
                    .find(|member_info| member_info.id == update.id)
                    .ok_or_else(|| expected("error-member-not-found"))?;

                member_info.roles = update.roles;

                accept!(())
            }
        }
    }
}

impl<'a> Step<ListMemberInfos<'a>, MockContext> for Mock {
    // Internal type alias for `Error`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &ListMemberInfos<'a>,
    ) -> BaseRest<Vec<MemberInfo>> {
        //
        let ListMemberInfos::Spec { spec } = oper;

        accept!(list_member_infos(&context.state, spec))
    }
}

impl<'a> Step<FindMemberInfo<'a>, MockContext> for Mock {
    // Internal type alias for `Error`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &FindMemberInfo<'a>,
    ) -> BaseRest<Option<MemberInfo>> {
        //
        accept!(find_member_by_user_id_and_team_id(
            &context.state,
            oper.user_id,
            oper.team_id,
        ))
    }
}

impl<'a, 'b> Step<GetMemberInfo<'a, 'b>, MockContext> for Mock {
    // Internal type alias for `Error`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &GetMemberInfo<'a, 'b>,
    ) -> BaseRest<MemberInfo> {
        get_member_info(&context.state, oper.id, oper.incls)
    }
}

impl<'a> Step<LockTeamMemberInfos<'a>, MockContext> for Mock {
    // Internal type alias for `Error`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &LockTeamMemberInfos<'a>,
    ) -> BaseRest<Vec<MemberInfo>> {
        //
        accept!(
            context
                .state
                .members
                .iter()
                .filter(|member_info| member_info.team_id == oper.team_id)
                .cloned()
                .collect(),
        )
    }
}

impl<'a> Step<DeleteMember<'a>, MockContext> for Mock {
    // Internal type alias for `Error`.
    type Level = ReptRead;

    // Defines the adapter error exposed by this operation.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &DeleteMember<'a>,
    ) -> BaseRest<()> {
        //
        let position = context
            .state
            .members
            .iter()
            .position(|member_info| member_info.id == oper.id)
            .ok_or_else(|| expected("error-member-not-found"))?;

        context.state.members.remove(position);

        context.state.member_tags.remove(oper.id);

        accept!(())
    }
}

impl Step<UpsertMemberTags<'_>, MockContext> for Mock {
    // Tag changes share the permission check's transaction.
    type Level = ReptRead;

    // Adapter failures use the server error type.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &UpsertMemberTags<'_>,
    ) -> Result<(), Self::Error> {
        context
            .state
            .member_tags
            .insert(oper.id.to_owned(), oper.tags.to_vec());

        accept!(())
    }
}

impl Step<DeleteMemberTags<'_>, MockContext> for Mock {
    // Tag changes share the permission check's transaction.
    type Level = ReptRead;

    // Adapter failures use the server error type.
    type Error = BaseError;

    #[instrument(level = "info", skip_all)]
    async fn step(
        &self,
        context: &mut MockContext,
        oper: &DeleteMemberTags<'_>,
    ) -> Result<(), Self::Error> {
        context.state.member_tags.remove(oper.id);

        accept!(())
    }
}

//! View DTOs for the member domain.
use poprako_util::time::ToUnixMilli as _;

use crate::data::view::team::TeamInfoView;
use crate::data::view::user::UserInfoView;
use crate::model::read::proj::member::{
    MemberInfo, MemberParticipationInfo, MemberParticipationRoleInfo,
};
use crate::value::member::MemberWorkingState;
use crate::value::role::{RoleField, RoleMask};

/// Presentation-ready membership information.
pub struct MemberInfoView {
    /// Unique member identifier.
    pub id: String,

    /// Owning user identifier.
    pub user_id: String,
    /// Display nickname of the member.
    pub nickname: String,
    /// Unix timestamp of the last activity, in milliseconds.
    pub last_active_at: i64,

    /// Team identifier this membership belongs to.
    pub team_id: String,

    /// Resolved user detail, present when the `user` include option is requested.
    pub user: Option<UserInfoView>,
    /// Resolved team detail, present when the `team` include option is requested.
    pub team: Option<TeamInfoView>,
    /// Current workload in this team when requested.
    pub working_state: Option<MemberWorkingState>,
    /// Ordered tags, empty when requested but absent.
    pub tags: Option<Vec<String>>,

    /// Bitmask of roles assigned to this member.
    pub roles: RoleMask,
}

impl MemberInfoView {
    /// Converts a member model into a presentation-ready value,
    /// resolving included user/team instr when present.
    pub fn from_model(
        model: MemberInfo,
        user: Option<UserInfoView>,
        team: Option<TeamInfoView>,
    ) -> Self {
        Self {
            id: model.id,
            user_id: model.user_id,
            nickname: model.user_nickname,
            last_active_at: model.user_last_active_at.to_unix_milli(),
            team_id: model.team_id,
            user,
            team,
            working_state: model.working_state,
            tags: model.tags,
            roles: model.roles,
        }
    }
}

impl From<MemberInfo> for MemberInfoView {
    // Convert a persisted member without expanding includes.
    fn from(value: MemberInfo) -> Self {
        Self::from_model(value, None, None)
    }
}

/// A chapter assignment in the member's team.
pub struct MemberParticipationInfoView {
    /// Assignment identifier.
    pub assignment_id: String,

    /// Chapter identifier.
    pub chapter_id: String,
    /// Chapter number.
    pub chapter_index: usize,
    /// Chapter subtitle.
    pub chapter_subtitle: String,

    /// Comic identifier.
    pub comic_id: String,
    /// Comic title.
    pub comic_title: String,

    /// Current assigned roles and their completion timestamps.
    pub roles: Vec<MemberParticipationRoleInfoView>,
}

impl From<MemberParticipationInfo> for MemberParticipationInfoView {
    // Convert the projection into a response-ready value.
    fn from(info: MemberParticipationInfo) -> Self {
        Self {
            assignment_id: info.assignment_id,
            chapter_id: info.chapter_id,
            chapter_index: info.chapter_index,
            chapter_subtitle: info.chapter_subtitle,
            comic_id: info.comic_id,
            comic_title: info.comic_title,
            roles: info.roles.into_iter().map(Into::into).collect(),
        }
    }
}

/// A worker role in a chapter assignment.
pub struct MemberParticipationRoleInfoView {
    /// Single worker role.
    pub role: RoleField,
    /// Stored assignment timestamp in Unix milliseconds.
    pub assigned_at: i64,
    /// Current completion timestamp in Unix milliseconds, when finished.
    pub completed_at: Option<i64>,
}

impl From<MemberParticipationRoleInfo> for MemberParticipationRoleInfoView {
    // Convert timestamps to the public millisecond representation.
    fn from(info: MemberParticipationRoleInfo) -> Self {
        Self {
            role: info.role,
            assigned_at: info.assigned_at.to_unix_milli(),
            completed_at: info.completed_at.map(|time| time.to_unix_milli()),
        }
    }
}

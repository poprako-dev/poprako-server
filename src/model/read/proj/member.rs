//! Domain models for team membership.
use time::OffsetDateTime;

use crate::model::read::proj::team::TeamInfo;
use crate::model::read::proj::user::UserInfo;
use crate::value::member::MemberWorkingState;
use crate::value::role::{RoleField, RoleMask};

/// A membershiprecord linking a user to a team.
///
/// Lightweight projection — does not carry the full user or team record,
/// only the identifiers and a cached nickname for display purposes.
#[cfg_attr(test, derive(Clone))]
pub struct MemberInfo {
    /// Unique identifier for the membership record.
    pub id: String,

    /// The user who holds this membership.
    pub user_id: String,
    /// Display nickname cached from the user record at membership time.
    pub user_nickname: String,
    /// Timestamp of the user's most recent activity, cached for quick sorting.
    pub user_last_active_at: OffsetDateTime,

    /// The team this membership belongs to.
    pub team_id: String,

    /// The resolved user record, populated when the include option is requested.
    pub user: Option<UserInfo>,
    /// The resolved team record, populated when the include option is requested.
    pub team: Option<TeamInfo>,
    /// Current workload in this team when requested.
    pub working_state: Option<MemberWorkingState>,
    /// Ordered tags, empty when requested but absent.
    pub tags: Option<Vec<String>>,

    /// Bitmask of roles and perms assigned to this member within the team.
    pub roles: RoleMask,
}

/// One current chapter assignment and its work within a member's team.
pub struct MemberParticipationInfo {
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
    pub roles: Vec<MemberParticipationRoleInfo>,
}

/// A role in a current chapter assignment.
pub struct MemberParticipationRoleInfo {
    /// Single worker role.
    pub role: RoleField,
    /// Stored assignment timestamp for this role.
    pub assigned_at: OffsetDateTime,
    /// Current role-stage completion or chapter publication timestamp.
    pub completed_at: Option<OffsetDateTime>,
}

//! Value types for member aggregates.
use serde::{Deserialize, Serialize};

#[cfg(feature = "swagger")]
use utoipa::ToSchema;

use crate::value::incl::InclOpt;

/// Incl opts for member info queries.
///
/// Each opt embeds additional related data into the returned
/// `MemberInfoView`.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "swagger", derive(ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum MemberInclOpt {
    /// Embed the member's user profile (`user`).
    User,

    /// Embed the member's team (`team`).
    Team,

    /// Include the member's work status within this membership's team.
    WorkingState,

    /// Include the ordered tags.
    Tags,
}

impl InclOpt for MemberInclOpt {
    // Expand each include request into its dependency-ordered chain.
    fn path(self) -> &'static [Self] {
        //
        match self {
            //
            Self::User => &[Self::User],

            Self::Team => &[Self::Team],

            Self::Tags => &[Self::Tags],

            Self::WorkingState => &[Self::WorkingState],
        }
    }
}

/// Whether a team member has unfinished assigned work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "swagger", derive(ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum MemberWorkingState {
    /// All current assignments in the team are finished, or there are none.
    Idle,

    /// At least one current assignment in the team has an unfinished role.
    Busy,
}

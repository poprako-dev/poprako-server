//! Domain models for team membership.
use crate::value::member::MemberInclOpt;
use crate::value::pagination::PubListLimit;
use crate::value::role::RoleField;

/// Filtering and pagination parameters for listing memberships.
pub enum MemberListSpec {
    /// List teams/memberships owned by a specific user.
    User {
        /// ID of the user whose memberships to list.
        owner_id: String,
        /// Optional include flags for related data.
        incl: Vec<MemberInclOpt>,
        /// Number of records to skip for pagination.
        offset: u32,
        /// Maximum number of records to return.
        limit: PubListLimit,
    },

    /// List members of a specific team, optionally narrowed by qid, role, or
    /// nickname.
    Team {
        /// ID of the team whose members to list.
        team_id: String,
        /// Fuzzy filter by member nickname.
        fuzzy_nickname: Option<String>,
        /// Exact filter by the member user's qid.
        qid: Option<String>,
        /// Optional role filter.
        role: Option<RoleField>,
        /// Optional include flags for related data.
        incl: Vec<MemberInclOpt>,
        /// Number of records to skip for pagination.
        offset: u32,
        /// Maximum number of records to return.
        limit: PubListLimit,
    },
}

impl MemberListSpec {
    /// Borrows the team nickname filter without copying its storage.
    pub fn trimmed_fuzzy_nickname(&self) -> Option<&str> {
        //
        match self {
            //
            Self::Team { fuzzy_nickname, .. } => {
                fuzzy_nickname.as_deref().map(str::trim)
            }

            Self::User { .. } => None,
        }
    }

    /// Borrows the team qid filter without copying its storage.
    pub fn trimmed_qid(&self) -> Option<&str> {
        //
        match self {
            //
            Self::Team { qid, .. } => qid.as_deref().map(str::trim),

            Self::User { .. } => None,
        }
    }

    /// Returns the include options regardless of which variant the spec is.
    pub fn incl(&self) -> &[MemberInclOpt] {
        //
        match self {
            Self::User { incl, .. } | Self::Team { incl, .. } => incl,
        }
    }
}

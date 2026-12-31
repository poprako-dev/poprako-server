//! Instr DTOs for the member domain.
//! Data transfer objects for member use cases.
#[cfg(not(debug_assertions))]
use veil::Redact;

use poprako_util::i18n::trl;

use crate::model::read::spec::member::MemberListSpec;
use crate::result::{BaseError, BaseRest, ExpectedVariant};
use crate::value::member::MemberInclOpt;
use crate::value::pagination::PubListLimit;
use crate::value::role::{RoleField, RoleMask};

/// Input for reading one membership.
#[derive(Debug)]
pub struct GetMemberInfoInstr {
    /// Membership identifier.
    pub member_id: String,
    /// Requested optional information.
    pub incl: Vec<MemberInclOpt>,
}

/// Input for listing one member's current chapter assignments.
#[derive(Debug)]
pub struct ListMemberParticipationsInstr {
    /// Membership identifier.
    pub member_id: String,

    /// Keep only assignments with at least one unfinished role.
    pub unfinished_only: bool,

    /// Number of matching assignments to skip.
    pub offset: u32,
    /// Maximum number of assignments to return.
    pub limit: PubListLimit,
}

/// Input parameters for creating a member.
#[derive(Debug)]
pub struct CreateMemberInstr {
    /// User identifier for the new membership.
    pub user_id: String,
    /// Team identifier for the new membership.
    pub team_id: String,

    /// Initial role bitmask for the member.
    pub roles: RoleMask,
}

/// Input parameters for joining a team through a member invitation.
#[cfg_attr(debug_assertions, derive(Debug))]
#[cfg_attr(not(debug_assertions), derive(Redact))]
pub struct JoinTeamInstr {
    /// Invitation code to join the team.
    #[cfg_attr(not(debug_assertions), redact(fixed = 10, with = "[REDACTED]"))]
    pub code: String,
}

/// Input parameters for listing members by team.
///
/// Exactly one of `owner_id` or `team_id` is required:
/// - `owner_id`: list teams/memberships owned by that user; `role`, `qid`,
///   and `fuzzy_nickname` must be omitted in this mode;
/// - `team_id`: list members of that team, optionally narrowed by `qid`,
///   `fuzzy_nickname`, and/or `role`; provided filters combine with AND.
///
/// `incl` embeds related rows (`user`, `team`).
///
/// Example: `/api/v1/members?team_id=t_1&fuzzy_nickname=al&role=1&incl=user&offset=0&limit=20`.
#[derive(Debug)]
pub struct ListMemberInfosInstr {
    /// Owner-user mode: list teams/memberships owned by this user. Mutually
    /// exclusive with `team_id`; when set, `role`, `qid`, and `fuzzy_nickname`
    /// must be omitted.
    pub owner_id: Option<String>,

    /// Team mode: list members of this team. Mutually exclusive with
    /// `owner_id`.
    pub team_id: Option<String>,

    /// Substring filter on member nickname (team mode only).
    pub fuzzy_nickname: Option<String>,

    /// Exact filter on the member user's qid (team mode only). Matched after
    /// trimming surrounding whitespace.
    pub qid: Option<String>,

    /// Single role-bit filter (team mode only). Must be a singular valid role
    /// bit; composite values are rejected.
    pub role: Option<RoleField>,

    /// Related rows to embed. Repeatable. Values: `user`, `team`.
    pub incl: Vec<MemberInclOpt>,

    /// Pagination offset.
    pub offset: u32,
    /// Maximum number of results per page.
    pub limit: PubListLimit,
}

impl TryFrom<ListMemberInfosInstr> for MemberListSpec {
    // The error type for invalid member listing parameters.
    type Error = BaseError;

    // Convert validated member query parameters into the domain list spec.
    fn try_from(instr: ListMemberInfosInstr) -> BaseRest<Self> {
        //
        let ListMemberInfosInstr {
            owner_id,
            team_id,
            fuzzy_nickname,
            qid,
            role,
            incl,
            offset,
            limit,
        } = instr;

        if owner_id.is_some() == team_id.is_some() {
            //
            return Err(expected_error! {
                ExpectedVariant::Args,
                message: trl("error-team-or-user-required");
                owner_id = ?owner_id,
                team_id = ?team_id,
                role = ?role,
                fuzzy_nickname = ?fuzzy_nickname,
                qid = ?qid,
                "member list requires one scope identifier",
            });
        }

        if owner_id.is_some() && (role.is_some() || qid.is_some()) {
            //
            return Err(expected_error! {
                ExpectedVariant::Args,
                message: trl("error-team-or-user-required");
                owner_id = ?owner_id,
                team_id = ?team_id,
                role = ?role,
                fuzzy_nickname = ?fuzzy_nickname,
                qid = ?qid,
                "member list owner scope cannot filter by role or qid",
            });
        }

        if let Some(owner_id) = owner_id {
            //
            return accept!(Self::User {
                owner_id,
                incl,
                offset,
                limit,
            });
        }

        let Some(team_id) = team_id else {
            //
            return Err(expected_error! {
                ExpectedVariant::Args,
                message: trl("error-team-or-user-required");
                owner_id = ?owner_id,
                team_id = ?team_id,
                role = ?role,
                fuzzy_nickname = ?fuzzy_nickname,
                qid = ?qid,
                "member list team scope is missing",
            });
        };

        accept!(Self::Team {
            team_id,
            fuzzy_nickname,
            qid,
            role,
            incl,
            offset,
            limit,
        })
    }
}

/// Input parameters for updating a member's roles.
#[derive(Debug)]
pub struct UpdateMemberRolesInstr {
    /// Member identifier to update.
    pub id: String,
    /// New role bitmask to assign.
    pub roles: RoleMask,
}

/// Replace all tags on one member.
#[derive(Default)]
pub struct PutMemberTagsInstr {
    /// Ordered, unique replacement tags. An empty collection clears the stored row.
    pub tags: Vec<String>,
}

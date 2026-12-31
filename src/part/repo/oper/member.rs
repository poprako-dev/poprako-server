use poprako_orchestra::Oper;

use crate::model::read::proj::member::{MemberInfo, MemberParticipationInfo};
use crate::model::read::spec::member::MemberListSpec;
use crate::model::write::member::{
    MemberEntry, MemberNicknameRepl, MemberRoleRepl,
};
use crate::value::member::MemberInclOpt;
use crate::value::pagination::PubListLimit;

/// Creates a new team member record.
#[derive(Oper)]
#[oper(output = MemberInfo)]
pub struct CreateMember<'a> {
    /// The member entry to insert.
    pub entry: &'a MemberEntry,
}

/// Updates a member's fields (nickname or role).
#[derive(Oper)]
#[oper(output = ())]
pub enum UpdateMember<'a> {
    /// Updates the member's nickname.
    UserNickname {
        /// The nickname replacement payload.
        repl: &'a MemberNicknameRepl,
    },

    /// Updates the member's role.
    Role {
        /// The role update payload.
        update: &'a MemberRoleRepl,
    },
}

/// Lists member infos by query specification.
#[derive(Oper)]
#[oper(output = Vec<MemberInfo>)]
pub enum ListMemberInfos<'a> {
    /// Lists members matching the given spec.
    Spec {
        /// The filter and pagination specification.
        spec: &'a MemberListSpec,
    },
}

/// Finds a single member by user and team.
#[derive(Oper)]
#[oper(output = Option<MemberInfo>)]
pub struct FindMemberInfo<'a> {
    /// The user ID.
    pub user_id: &'a str,
    /// The team ID.
    pub team_id: &'a str,
}

/// Retrieves a single member's info by ID with optional includes.
#[derive(Oper)]
#[oper(output = MemberInfo)]
pub struct GetMemberInfo<'a, 'b> {
    /// The member ID.
    pub id: &'a str,
    /// Which relations to include in the response.
    pub incls: &'b [MemberInclOpt],
}

/// Lists current chapter assignments for one member within their team.
#[derive(Oper)]
#[oper(output = Vec<MemberParticipationInfo>)]
pub struct ListMemberParticipations<'a> {
    /// The member ID, which identifies both the user and team.
    pub member_id: &'a str,

    /// Keep only assignments with at least one unfinished role.
    pub unfinished_only: bool,

    /// Number of matching assignments to skip.
    pub offset: u32,
    /// Maximum number of assignments to return.
    pub limit: PubListLimit,
}

/// Locks and lists every member of one active team.
#[derive(Oper)]
#[oper(output = Vec<MemberInfo>)]
pub struct LockTeamMemberInfos<'a> {
    /// Team whose members must remain locked for the transaction.
    pub team_id: &'a str,
}

/// Deletes a member record by ID.
#[derive(Oper)]
#[oper(output = ())]
pub struct DeleteMember<'a> {
    /// The member ID to delete.
    pub id: &'a str,
}

/// Replace the complete ordered tag array for one member.
#[derive(Oper)]
#[oper(output = ())]
pub struct UpsertMemberTags<'a> {
    /// Owning member ID.
    pub id: &'a str,
    /// Non-empty replacement array.
    pub tags: &'a [String],
}

/// Clear the tags of one member, including an already empty collection.
#[derive(Oper)]
#[oper(output = ())]
pub struct DeleteMemberTags<'a> {
    /// Owning member ID.
    pub id: &'a str,
}

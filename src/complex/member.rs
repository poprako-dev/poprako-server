//! Complex domain logic for [Member] aggregates — ID generation and perm gates.
/// Pure permission rules.
pub mod perm {
    use poprako_util::i18n::trl;

    use crate::complex::util::{
        check_user_is_team_admin, check_user_is_team_member,
    };
    use crate::model::read::proj::member::MemberInfo;
    use crate::result::{BaseRest, ExpectedVariant};

    /// Only the membership owner may replace or clear their tags.
    pub fn ensure_user_can_edit_tags(
        member_info: &MemberInfo,
        user_id: &str,
    ) -> BaseRest<()> {
        //
        if member_info.user_id != user_id {
            // Only the membership owner can mutate this collection.
            //
            return Err(expected_error! {
                ExpectedVariant::Perm,
                message: trl("error-forbidden");
                member_id = %member_info.id,
                "membership owner required",
            });
        }

        accept!(())
    }

    /// Verify the caller is a team admin of the given team.
    pub fn ensure_user_can_update_info(
        member_info: &MemberInfo,
    ) -> BaseRest<()> {
        check_user_is_team_admin(member_info)
    }

    /// Verify the caller is a team admin of the given team.
    pub fn ensure_user_can_delete(member_info: &MemberInfo) -> BaseRest<()> {
        check_user_is_team_admin(member_info)
    }

    /// Verify the caller is a team admin of the given team.
    pub fn ensure_user_can_create(member_info: &MemberInfo) -> BaseRest<()> {
        check_user_is_team_admin(member_info)
    }

    /// Verify the caller is a teammember.
    pub const fn ensure_user_can_list_infos(
        member_info: &MemberInfo,
    ) -> BaseRest<()> {
        check_user_is_team_member(member_info)
    }
}

#[cfg(test)]
mod tests;

use crate::model::read::proj::member::MemberInfo;
use crate::util::next_business_id;
use crate::value::business_id::BusinessIdKind;
use crate::value::role::{RoleField, RoleMask};

/// Generates a unique member identifier backed by a snowflake value.
pub fn gen_id() -> String {
    next_business_id(BusinessIdKind::Member)
}

/// Checks whether a team retains an admin after one member role update.
pub fn team_has_admin_after_role_update(
    member_infos: &[MemberInfo],
    subject_member_info: &MemberInfo,
    roles: RoleMask,
) -> bool {
    //
    member_infos.iter().any(|member_info| {
        //
        if member_info.id == subject_member_info.id {
            roles.has_any_role(&[RoleField::ADMIN])
        } else {
            member_info.roles.has_any_role(&[RoleField::ADMIN])
        }
    })
}

/// Checks whether a team retains an admin after one member deletion.
pub fn team_has_admin_after_delete(
    member_infos: &[MemberInfo],
    subject_member_info: &MemberInfo,
) -> bool {
    //
    member_infos.iter().any(|member_info| {
        //
        member_info.id != subject_member_info.id
            && member_info.roles.has_any_role(&[RoleField::ADMIN])
    })
}

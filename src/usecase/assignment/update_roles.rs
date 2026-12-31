//! Assignment role-update orchestration.
use poprako_orchestra::{AtLeast, Context, Nucl, OperStep as _};
use tracing::instrument;

use poprako_util::i18n::trl;

use crate::complex::assignment::perm as assignment_perm_complex;
use crate::complex::{
    assignment as assignment_complex, chapter as chapter_complex,
};
use crate::data::instr::assignment::UpdateAssignmentRolesInstr;
use crate::model::read::proj::assignment::AssignmentInfo;
use crate::model::read::proj::chapter::ChapterInfo;
use crate::model::shared::user::UserToken;
use crate::model::write::assignment::AssignmentRoleRepl;
use crate::part::nucl::ReptRead;
use crate::part::repo::assignment::AssignmentRepo;
use crate::part::repo::chapter::ChapterRepo;
use crate::part::repo::chapter_workflow_record::ChapterWorkflowRecordRepo;
use crate::part::repo::member::MemberRepo;
use crate::part::repo::oper::assignment::{
    CreateAssignment, FindAssignmentInfo, UpdateAssignmentRoles,
};
use crate::part::repo::oper::chapter::GetChapterInfoExcluded;
use crate::part::repo::oper::chapter_workflow_record::CreateChapterWorkflowRecords;
use crate::part::repo::team::TeamRepo;
use crate::result::{BaseError, BaseRest, ExpectedVariant};
use crate::shape::write::assignment::AssignmentEntryShape;
use crate::shape::write::chapter_workflow_record::ChapterWorkflowRecordEntryShape;
use crate::usecase::internal::member::MemberLoader;
use crate::usecase::internal::util::LoadMode;
use crate::value::chapter_workflow_record::ChapterWorkflowRecordPayload;
use crate::value::role::RoleField;

/// Updates assignment roles.
#[instrument(
    level = "info",
    skip(nucl, repo, token),
    fields(
        actor_user_id = %token.user_id,
    ),
)]
pub async fn update_roles<N, C, R>(
    (nucl, repo): (&N, &R),
    token: UserToken,
    instr: UpdateAssignmentRolesInstr,
) -> BaseRest<()>
where
    C: Context + Send,
    N: Nucl<Context = C, Error = BaseError> + Sync,
    C::Level: AtLeast<ReptRead>,
    R: AssignmentRepo<C>
        + ChapterWorkflowRecordRepo<C>
        + ChapterRepo<C>
        + MemberRepo<C>
        + TeamRepo<C>
        + Send
        + Sync,
{
    nucl.coord(async move |context| {
        //
        let chapter_info = GetChapterInfoExcluded {
            id: &instr.chapter_id,
            incls: &[],
        }
        .step_on(repo, context)
        .await?;

        let existing_assignment_info =
            load_assignment_for_role_update(repo, context, &token, &instr)
                .await?;

        chapter_complex::ensure_chapter_writable(&chapter_info)?;

        match existing_assignment_info.as_ref() {
            //
            Some(assignment_info) => {
                //
                update_existing_assignment(
                    repo,
                    context,
                    &token,
                    &instr,
                    assignment_info,
                )
                .await?;
            }

            None => {
                //
                create_assignment(repo, context, &token, instr, &chapter_info)
                    .await?;
            }
        }

        accept!(())
    })
    .await?;

    let () = ();

    accept!(())
}

// Persist an existing assignment role change and its workflow record.
async fn update_existing_assignment<C, R>(
    repo: &R,
    context: &mut C,
    token: &UserToken,
    instr: &UpdateAssignmentRolesInstr,
    assignment_info: &AssignmentInfo,
) -> BaseRest<()>
where
    C: Context + Send,
    R: AssignmentRepo<C> + ChapterWorkflowRecordRepo<C> + Sync,
{
    if assignment_info.roles == instr.roles {
        return accept!(());
    }

    let assignment_role_update = AssignmentRoleRepl {
        id: assignment_info.id.clone(),
        roles: instr.roles,
    };

    UpdateAssignmentRoles {
        update: &assignment_role_update,
    }
    .step_on(repo, context)
    .await?;

    let entry = ChapterWorkflowRecordEntryShape::new(
        instr.chapter_id.as_str(),
        Some(token.user_id.as_str()),
        ChapterWorkflowRecordPayload::AssignmentRolesUpdated {
            subject_user_id: assignment_info.user_id.clone(),
            previous_roles: assignment_info.roles,
            next_roles: instr.roles,
        },
    );

    CreateChapterWorkflowRecords {
        entries: std::slice::from_ref(&entry),
    }
    .step_on(repo, context)
    .await?;

    accept!(())
}

// Create an assignment and record its creation in the chapter workflow.
async fn create_assignment<C, R>(
    repo: &R,
    context: &mut C,
    token: &UserToken,
    instr: UpdateAssignmentRolesInstr,
    chapter_info: &ChapterInfo,
) -> BaseRest<()>
where
    C: Context + Send,
    R: AssignmentRepo<C> + ChapterWorkflowRecordRepo<C> + Sync,
{
    let assignment_entry = AssignmentEntryShape {
        id: assignment_complex::gen_id(),
        chapter_id: &instr.chapter_id,
        user_id: instr.user_id.as_str(),
        roles: instr.roles,
    };

    CreateAssignment {
        entry: &assignment_entry,
    }
    .step_on(repo, context)
    .await?;

    let workflow_record_entry = ChapterWorkflowRecordEntryShape::new(
        chapter_info.id.as_str(),
        Some(token.user_id.as_str()),
        ChapterWorkflowRecordPayload::AssignmentCreated {
            subject_user_id: instr.user_id,
            roles: instr.roles,
        },
    );

    CreateChapterWorkflowRecords {
        entries: std::slice::from_ref(&workflow_record_entry),
    }
    .step_on(repo, context)
    .await?;

    accept!(())
}

// Authorize the change and load the target assignment under the Chapter lock.
async fn load_assignment_for_role_update<C, R>(
    repo: &R,
    context: &mut C,
    token: &UserToken,
    instr: &UpdateAssignmentRolesInstr,
) -> BaseRest<Option<AssignmentInfo>>
where
    C: Context,
    R: AssignmentRepo<C> + MemberRepo<C> + TeamRepo<C> + Sync,
{
    let member_info = MemberLoader::find_info_from_chapter(
        repo,
        LoadMode::Step { context },
        &token.user_id,
        &instr.chapter_id,
    )
    .await?;

    let subject_member_info = MemberLoader::load_info_from_chapter(
        repo,
        LoadMode::Step { context },
        &instr.user_id,
        &instr.chapter_id,
    )
    .await?;

    assignment_perm_complex::ensure_user_can_take_roles(
        &subject_member_info,
        instr.roles,
    )?;

    if let Some(member_info) = member_info
        && member_info.roles.has_any_role(&[RoleField::ADMIN])
    {
        assignment_perm_complex::ensure_user_can_update_roles(
            &assignment_perm_complex::AssignmentRoleUpdateAccess::Admin {
                member_info: &member_info,
            },
            &subject_member_info,
            instr.roles,
        )?;

        return FindAssignmentInfo::ChapterUser {
            chapter_id: &instr.chapter_id,
            user_id: &instr.user_id,
        }
        .step_on(repo, context)
        .await;
    }

    let current_assignment_info = FindAssignmentInfo::ChapterUser {
        chapter_id: &instr.chapter_id,
        user_id: &token.user_id,
    }
    .step_on(repo, context)
    .await?;

    let Some(current_assignment_info) = current_assignment_info else {
        //
        return Err(expected_error! {
            ExpectedVariant::Perm,
            message: trl("error-team-admin-required");
            user_id = %token.user_id,
            chapter_id = %instr.chapter_id,
            "chapter assignment required",
        });
    };

    let update_access =
        assignment_perm_complex::AssignmentRoleUpdateAccess::SelfReduce {
            assignment_info: &current_assignment_info,
        };

    assignment_perm_complex::ensure_user_can_update_roles(
        &update_access,
        &subject_member_info,
        instr.roles,
    )?;

    accept!(Some(current_assignment_info))
}

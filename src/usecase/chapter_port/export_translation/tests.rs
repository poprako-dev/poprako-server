#![allow(
    clippy::unwrap_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

use crate::api::http::object::chapter_port::ChapterTranslationPortObj;

// export_translation(export)(positive): assignee atomically exports both formats from one loaded chapter snapshot, records one export, and triggers typeset/redraw once.

mod roundtrip;
// Annotation formatting and native exchange compatibility.
mod notes;
mod visibility;

use super::*;

use time::OffsetDateTime;

use crate::model::read::proj::assignment::AssignmentInfo;
use crate::model::read::proj::chapter::ChapterInfo;
use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::proj::member::MemberInfo;
use crate::model::read::proj::page_source::PageSourceInfo;
use crate::model::read::proj::unit::UnitInfo;
use crate::model::read::proj::workset::WorksetInfo;
use crate::model::shared::unit::UnitCoord;
use crate::model::shared::user::UserToken;
use crate::part_impl::repo::mock_impl::Mock;
use crate::value::chapter::mask::StageMask;
use crate::value::chapter::stage::{Stage, StagePhase};
use crate::value::chapter_port::ExportFormatSpec;
use crate::value::chapter_workflow_record::ChapterWorkflowRecordPayload;
use crate::value::role::{RoleField, RoleMask};

const USER_ID: &str = "user--00000000001";
const COMIC_ID: &str = "comic--00000000001";
const CHAPTER_ID: &str = "chapter--00000000001";
const SOURCE_ID: &str = "page_source--00000000001";
const SOURCE_2_ID: &str = "page_source--00000000002";

fn token(user_id: &str) -> UserToken {
    UserToken {
        user_id: user_id.into(),
    }
}

fn comic(id: &str) -> ComicInfo {
    //
    let time = OffsetDateTime::now_utc();

    ComicInfo {
        id: id.into(),
        workset_id: "workset--00000000001".into(),
        index: 0,
        title: "Pop Comic".into(),
        author: "author".into(),
        description: None,
        chapter_count: 1,
        creator_id: USER_ID.into(),
        workset: None,
        team: None,
        creator: None,
        tags: None,
        last_active_at: time,
        archived_at: None,
        created_at: time,
        updated_at: time,
    }
}

fn workset(id: &str) -> WorksetInfo {
    //
    let time = OffsetDateTime::now_utc();

    WorksetInfo {
        id: id.into(),
        team_id: "team--00000000001".into(),
        index: 0,
        name: "workset".into(),
        description: None,
        comic_count: 1,
        created_at: time,
        updated_at: time,
    }
}

fn chapter(id: &str) -> ChapterInfo {
    //
    let time = OffsetDateTime::now_utc();

    ChapterInfo {
        confirmed_artwork_ver: None,
        id: id.into(),
        comic_id: COMIC_ID.into(),
        is_pinned: true,
        index: 3,
        subtitle: "Arrival".into(),
        page_source_count: 2,
        total_unit_count: 2,
        translated_unit_count: 2,
        proofread_unit_count: 1,
        stages: StageMask::try_from(0u32).unwrap(),
        creator_id: USER_ID.into(),
        comic: None,
        creator: None,
        created_at: time,
        updated_at: time,
    }
}

fn assignment(
    chapter_id: &str,
    user_id: &str,
    role_mask: RoleMask,
) -> AssignmentInfo {
    //
    let time = OffsetDateTime::now_utc();

    AssignmentInfo {
        id: ["assignment-", chapter_id, "-", user_id].concat(),
        chapter_id: chapter_id.into(),
        user_id: user_id.into(),
        user: None,
        chapter: None,
        roles: role_mask,
        created_at: time,
        updated_at: time,
    }
}

fn member(user_id: &str) -> MemberInfo {
    //
    MemberInfo {
        id: format!("member-{user_id}"),

        user_id: user_id.into(),
        user_nickname: user_id.into(),
        user_last_active_at: OffsetDateTime::now_utc(),

        team_id: "team--00000000001".into(),

        user: None,
        team: None,
        working_state: None,
        tags: None,

        roles: RoleMask::from(RoleField::TRANSLATOR),
    }
}

fn page(id: &str, index: usize, _image_uploaded: bool) -> PageSourceInfo {
    //
    let time = OffsetDateTime::now_utc();

    PageSourceInfo {
        id: id.into(),
        chapter_id: CHAPTER_ID.into(),
        index,
        total_unit_count: 1,
        translated_unit_count: 1,
        proofread_unit_count: 0,
        created_at: time,
        updated_at: time,
    }
}

fn unit(
    id: &str,
    page_source_id: &str,
    next_id: Option<&str>,
    text: &str,
    proofread_text: Option<&str>,
) -> UnitInfo {
    //
    let time = OffsetDateTime::now_utc();

    UnitInfo {
        id: id.into(),
        page_source_id: page_source_id.into(),
        next_id: next_id.map(str::to_string),
        is_bubble: true,
        is_flagged: true,
        is_proofread: proofread_text.is_some(),
        coord: UnitCoord {
            x_coord: 0.25,
            y_coord: 0.75,
        },
        typography_note: None,
        translation_note: None,
        translated_text: Some(text.into()),
        last_translator_id: Some("translator-1".into()),
        proofread_text: proofread_text.map(Into::into),
        last_proofreader_id: Some("proofreader-1".into()),
        hidden_at: None,
        created_at: time,
        updated_at: time,
    }
}

fn seed_scope(mock: &Mock) {
    //
    mock.seed_workset(workset("workset--00000000001"));

    mock.seed_comic(comic(COMIC_ID));

    mock.seed_chapter(chapter(CHAPTER_ID));

    mock.seed_page(page(SOURCE_ID, 0, true));

    mock.seed_page_source_image_obj(SOURCE_ID, "png");

    mock.seed_page(page(SOURCE_2_ID, 1, false));

    mock.seed_page_source_image_obj(SOURCE_2_ID, "png");

    mock.seed_assignment(assignment(
        CHAPTER_ID,
        USER_ID,
        RoleMask::from(RoleField::TYPESETTER),
    ));
}

#[tokio::test]
async fn export_returns_both_formats_and_records_one_export() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    mock.seed_unit(unit("unit--35727087946", SOURCE_ID, None, "beta", None));

    mock.seed_unit(unit(
        "unit--34844962250",
        SOURCE_ID,
        Some("unit--35727087946"),
        "alpha",
        Some("alpha proof"),
    ));

    let exported = export_translation(
        (&mock, &mock, &mock),
        token(USER_ID),
        CHAPTER_ID.into(),
        ExportFormatSpec::BOTH,
        false,
    )
    .await;

    let exported = exported.unwrap();

    assert!(exported.raw_idents.is_none());

    let poprako = exported.poprako.unwrap();

    assert_eq!(poprako.chapter_id, CHAPTER_ID);

    assert!(
        poprako
            .pages
            .first()
            .unwrap()
            .units
            .first()
            .unwrap()
            .is_flagged
    );

    assert_eq!(poprako.chapter_index, 3);

    assert_eq!(poprako.chapter_subtitle, Some("Arrival".into()));

    assert_eq!(poprako.comic_title, "Pop Comic");

    assert_eq!(poprako.pages.len(), 2);

    assert_eq!(poprako.pages.first().unwrap().units.len(), 2);

    assert_eq!(
        poprako
            .pages
            .first()
            .unwrap()
            .units
            .first()
            .unwrap()
            .unit_id,
        "unit--34844962250"
    );

    assert_eq!(
        poprako
            .pages
            .first()
            .unwrap()
            .units
            .first()
            .unwrap()
            .proofread_text,
        Some("alpha proof".into())
    );

    let label_plus = exported.label_plus.unwrap();

    assert!(label_plus.contains("Exported by PopRaKo Web"));

    assert!(label_plus.contains(">>>>>>>>[000.png]<<<<<<<<"));

    assert!(
        label_plus
            .contains("----------------[1]----------------[0.2500,0.7500,1]")
    );

    assert!(label_plus.contains("alpha proof"));

    assert!(
        mock.snapshot()
            .chapters
            .first()
            .unwrap()
            .stages
            .has_phase(Stage::TypesetRedraw, StagePhase::Active,)
    );

    let snapshot = mock.snapshot();

    assert_eq!(snapshot.chapter_workflow_records.len(), 2);

    assert!(matches!(
        &snapshot.chapter_workflow_records.first().unwrap().payload,
        ChapterWorkflowRecordPayload::TranslationExported { formats }
            if *formats == ExportFormatSpec::BOTH
    ));

    assert!(matches!(
        &snapshot.chapter_workflow_records.get(1).unwrap().payload,
        ChapterWorkflowRecordPayload::StageTransitioned {
            stage: Stage::TypesetRedraw,
            previous_phase: StagePhase::Pending,
            next_phase: StagePhase::Active,
            ..
        }
    ));
}

#[tokio::test]
async fn export_by_unassigned_team_member_does_not_start_typeset_redraw() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    mock.seed_member(member("team--98176725518"));

    let exported = export_translation(
        (&mock, &mock, &mock),
        token("team--98176725518"),
        CHAPTER_ID.into(),
        ExportFormatSpec::POPRAKO,
        false,
    )
    .await;

    assert!(exported.is_ok());

    let snapshot = mock.snapshot();

    assert!(
        snapshot
            .chapters
            .first()
            .unwrap()
            .stages
            .has_phase(Stage::TypesetRedraw, StagePhase::Pending)
    );

    assert_eq!(snapshot.chapter_workflow_records.len(), 1);

    assert!(matches!(
        &snapshot.chapter_workflow_records.first().unwrap().payload,
        ChapterWorkflowRecordPayload::TranslationExported { formats }
            if *formats == ExportFormatSpec::POPRAKO
    ));
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "The scenario asserts one complete export flow; splitting would duplicate fixtures"
)]
async fn export_raw_ident_is_opt_in_with_per_page_source_fallback_and_duplicate_names()
 {
    use poprako_orchestra::{Nucl as _, OperStep as _};

    use crate::part::repo::oper::page_source::UpdatePageSourceRawIdents;
    use crate::shape::write::page_source::PageSourceRawIdentsReplShape;

    let mock = Mock::new();

    seed_scope(&mock);

    let repls = PageSourceRawIdentsReplShape {
        idents: vec![(SOURCE_ID, Some("原稿 01.JPG"))],
    };

    mock.coord(async |context| {
        UpdatePageSourceRawIdents { repl: &repls }
            .step_on(&mock, context)
            .await
    })
    .await
    .unwrap();

    let default_export = export_translation(
        (&mock, &mock, &mock),
        token(USER_ID),
        CHAPTER_ID.into(),
        ExportFormatSpec::BOTH,
        false,
    )
    .await
    .unwrap();

    let raw_export = export_translation(
        (&mock, &mock, &mock),
        token(USER_ID),
        CHAPTER_ID.into(),
        ExportFormatSpec::BOTH,
        true,
    )
    .await
    .unwrap();

    assert!(default_export.raw_idents.is_none());

    let raw_idents = raw_export.raw_idents.as_ref().unwrap();

    assert_eq!(raw_idents.len(), 1);

    assert_eq!(raw_idents.first().unwrap().page_source_id, SOURCE_ID);

    assert_eq!(raw_idents.first().unwrap().raw_ident, "原稿 01.JPG");

    assert!(
        default_export
            .label_plus
            .unwrap()
            .contains(">>>>>>>>[000.png]<<<<<<<<")
    );

    let label_plus = raw_export.label_plus.unwrap();

    assert!(label_plus.contains(">>>>>>>>[原稿 01.JPG]<<<<<<<<"));
    assert!(label_plus.contains(">>>>>>>>[001.png]<<<<<<<<"));
    assert_eq!(
        serde_json::to_value(
            default_export.poprako.map(ChapterTranslationPortObj::from),
        )
        .unwrap(),
        serde_json::to_value(
            raw_export.poprako.map(ChapterTranslationPortObj::from),
        )
        .unwrap()
    );

    let repls = PageSourceRawIdentsReplShape {
        idents: vec![(SOURCE_2_ID, Some("原稿 01.JPG"))],
    };

    mock.coord(async |context| {
        UpdatePageSourceRawIdents { repl: &repls }
            .step_on(&mock, context)
            .await
    })
    .await
    .unwrap();

    let duplicate_export = export_translation(
        (&mock, &mock, &mock),
        token(USER_ID),
        CHAPTER_ID.into(),
        ExportFormatSpec::LABEL_PLUS,
        true,
    )
    .await
    .unwrap();

    let duplicate_raw_idents = duplicate_export.raw_idents.as_ref().unwrap();

    assert_eq!(duplicate_raw_idents.len(), 2);

    assert_eq!(
        duplicate_raw_idents
            .iter()
            .map(|ident| ident.page_source_id.as_str())
            .collect::<Vec<_>>(),
        [SOURCE_ID, SOURCE_2_ID]
    );

    assert_eq!(
        duplicate_export
            .label_plus
            .unwrap()
            .matches(">>>>>>>>[原稿 01.JPG]<<<<<<<<")
            .count(),
        2
    );
    assert!(duplicate_export.poprako.is_none());

    let native_export = export_translation(
        (&mock, &mock, &mock),
        token(USER_ID),
        CHAPTER_ID.into(),
        ExportFormatSpec::POPRAKO,
        true,
    )
    .await
    .unwrap();

    assert!(native_export.label_plus.is_none());
    assert!(native_export.poprako.is_some());
    assert_eq!(native_export.raw_idents.unwrap().len(), 2);
}

// export_roles(export_translation)(positive): only artwork assignees start the stage, regardless of membership.
#[tokio::test]
async fn export_only_artwork_assignees_start_stage() {
    for role in [
        RoleField::RAW_PROVIDER,
        RoleField::TRANSLATOR,
        RoleField::PROOFREADER,
        RoleField::TYPESETTER,
        RoleField::REDRAWER,
        RoleField::REVIEWER,
        RoleField::PUBLISHER,
        RoleField::ADMIN,
    ] {
        for is_member in [false, true] {
            let mock = Mock::new();

            seed_scope(&mock);

            mock.state.lock().unwrap().assignments.clear();

            if role != RoleField::ADMIN {
                mock.seed_assignment(assignment(
                    CHAPTER_ID,
                    USER_ID,
                    RoleMask::from(role),
                ));
            }

            if is_member || role == RoleField::ADMIN {
                let mut member_info = member(USER_ID);

                member_info.roles = RoleMask::from(role);

                mock.seed_member(member_info);
            }

            for _ in 0..2 {
                export_translation(
                    (&mock, &mock, &mock),
                    token(USER_ID),
                    CHAPTER_ID.into(),
                    ExportFormatSpec::POPRAKO,
                    false,
                )
                .await
                .unwrap();
            }

            let snapshot = mock.snapshot();

            let should_start =
                matches!(role, RoleField::TYPESETTER | RoleField::REDRAWER);

            assert_eq!(
                snapshot
                    .chapters
                    .first()
                    .unwrap()
                    .stages
                    .has_phase(Stage::TypesetRedraw, StagePhase::Active),
                should_start,
            );

            assert_eq!(
                snapshot.chapter_workflow_records.len(),
                2 + usize::from(should_start)
            );
        }
    }
}

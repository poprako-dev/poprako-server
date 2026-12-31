//! In-memory team ownership projection tests.
use super::*;

use poprako_orchestra::Nucl as _;
use time::OffsetDateTime;

use poprako_util::i18n::trl;

use crate::model::read::proj::chapter::ChapterInfo;
use crate::model::read::proj::comic::ComicInfo;
use crate::model::read::proj::workset::WorksetInfo;
use crate::result::ExpectedVariant;
use crate::value::chapter::mask::StageMask;

fn seed_scope(mock: &Mock) {
    //
    let time = OffsetDateTime::now_utc();

    mock.seed_workset(WorksetInfo {
        id: "workset--00000000001".into(),
        team_id: "team--00000000001".into(),
        index: 0,
        name: "workset".into(),
        description: None,
        comic_count: 1,
        created_at: time,
        updated_at: time,
    });

    mock.seed_comic(ComicInfo {
        id: "comic--00000000001".into(),
        workset_id: "workset--00000000001".into(),
        index: 0,
        title: "comic".into(),
        author: "author".into(),
        description: None,
        chapter_count: 1,
        creator_id: "user--00000000001".into(),
        workset: None,
        team: None,
        creator: None,
        tags: None,
        last_active_at: time,
        archived_at: None,
        created_at: time,
        updated_at: time,
    });

    mock.seed_chapter(ChapterInfo {
        confirmed_artwork_ver: None,
        id: "chapter--00000000001".into(),
        comic_id: "comic--00000000001".into(),
        comic: None,
        is_pinned: false,
        index: 0,
        subtitle: "chapter".into(),
        page_source_count: 0,
        total_unit_count: 0,
        translated_unit_count: 0,
        proofread_unit_count: 0,
        stages: StageMask::try_from(0u32).unwrap(),
        creator_id: "user--00000000001".into(),
        creator: None,
        created_at: time,
        updated_at: time,
    });
}

#[expect(
    clippy::panic,
    reason = "This test fails explicitly when an expected fixture variant or assertion is violated"
)]
fn assert_expected(error: BaseError, message_key: &str) {
    let BaseError::Expected { variant, message } = error else {
        panic!("expected client-visible resource error");
    };

    assert!(matches!(variant, ExpectedVariant::Args));

    assert_eq!(message, trl(message_key));
}

#[tokio::test]
async fn run_resolves_comic_and_reports_missing_root() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    let team_id = mock
        .run(&ResolveTeamId::Comic {
            id: "comic--00000000001",
        })
        .await
        .unwrap();

    assert_eq!(team_id, "team--00000000001");

    let team_id = mock
        .run(&ResolveTeamId::Chapter {
            id: "chapter--00000000001",
        })
        .await
        .unwrap();

    assert_eq!(team_id, "team--00000000001");

    let error = mock
        .run(&ResolveTeamId::Comic {
            id: "missing-comic",
        })
        .await
        .err()
        .unwrap();

    assert_expected(error, "error-comic-not-found");

    let error = mock
        .run(&ResolveTeamId::Chapter {
            id: "missing-chapter",
        })
        .await
        .err()
        .unwrap();

    assert_expected(error, "error-chapter-not-found");
}

#[tokio::test]
async fn step_resolves_chapter_and_reports_missing_root() {
    //
    let mock = Mock::new();

    seed_scope(&mock);

    let repo = mock.clone();

    mock.coord(async move |context| {
        //
        let team_id = repo
            .step(
                context,
                &ResolveTeamId::Chapter {
                    id: "chapter--00000000001",
                },
            )
            .await?;

        assert_eq!(team_id, "team--00000000001");

        let team_id = repo
            .step(
                context,
                &ResolveTeamId::Comic {
                    id: "comic--00000000001",
                },
            )
            .await?;

        assert_eq!(team_id, "team--00000000001");

        let error = repo
            .step(
                context,
                &ResolveTeamId::Chapter {
                    id: "missing-chapter",
                },
            )
            .await
            .err()
            .unwrap();

        assert_expected(error, "error-chapter-not-found");

        let error = repo
            .step(
                context,
                &ResolveTeamId::Comic {
                    id: "missing-comic",
                },
            )
            .await
            .err()
            .unwrap();

        assert_expected(error, "error-comic-not-found");

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();
}

#![allow(
    clippy::unwrap_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

// term_array_unique_and_fuzzy_roundtrip(CreateTerm, ListTermInfos, UpsertTerms)(positive): term storage preserves target order, applies bounded import upserts, rejects normalized duplicate sources, and treats fuzzy wildcard characters literally.

use super::*;

use poprako_orchestra::Nucl as _;

use crate::config::repo::RepoConfig;
use crate::model::write::term::{TermEntry, TermRepl};
use crate::model::write::termbase::TermbaseEntry;
use crate::part::nucl::ReptRead;
use crate::part::repo::oper::term::{
    CreateTerm, GetTermInfo, ListTermInfos, UpsertTerms,
};
use crate::part::repo::oper::termbase::CreateTermbase;
use crate::part_impl::nucl::rdb_impl::RdbNucl;
use crate::part_impl::repo::RdbRepo;
use crate::part_impl::repo::rdb_impl::test_shared;
use crate::part_impl::repo::rdb_impl::test_shared::ComicFixture;
use crate::result::BaseError;
use crate::shape::write::term::{TermEntryShape, TermReplShape};
use poprako_rdb_core::RdbCore;

// Borrow an owned test term for the bulk persistence contract.
fn entry_shape(entry: &TermEntry) -> TermEntryShape<'_> {
    TermEntryShape {
        id: entry.id.clone(),
        termbase_id: &entry.termbase_id,
        source: entry.trimmed_source(),
        targets: entry.trimmed_targets().collect(),
        comment: entry.trimmed_comment(),
        creator_id: &entry.creator_id,
    }
}

// Borrow an owned test replacement for the bulk persistence contract.
fn repl_shape(update: &TermRepl) -> TermReplShape<'_> {
    TermReplShape {
        id: &update.id,
        source: update.trimmed_source(),
        targets: update.trimmed_targets().collect(),
        comment: update.trimmed_comment(),
    }
}

const PREFIX: &str = "rdb-test-term-domain-";

// Verify a mixed insert and update preserves target order in the import listing.
// Exercise multi-chunk inserts and updates with one shared modification timestamp.
// Verify an update in another terminology base rolls back the accompanying insert.
// Reject duplicate identifiers within one update batch.
// Reject sources that differ only by case and surrounding whitespace.
async fn verify_normalized_duplicate(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    term_entry: &TermEntry,
) {
    let duplicate_entry = TermEntry {
        id: [PREFIX, "duplicate"].concat(),
        source: " 100%_HERO ".into(),
        ..term_entry.clone()
    };

    let duplicate_result = nucl
        .coord(async |context| {
            repo.step(
                context,
                &CreateTerm {
                    entry: &duplicate_entry,
                },
            )
            .await
        })
        .await;

    assert!(duplicate_result.is_err());
}

async fn verify_duplicate_updates(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    termbase_entry: &TermbaseEntry,
    bulk_updates: &[TermRepl],
) {
    let duplicate_update = bulk_updates.first().cloned().unwrap();

    let duplicate_result = nucl
        .coord(async |context| {
            let updates_owned = [duplicate_update.clone(), duplicate_update];

            let updates_shapes =
                updates_owned.iter().map(repl_shape).collect::<Vec<_>>();

            repo.step(
                context,
                &UpsertTerms {
                    termbase_id: &termbase_entry.id,
                    entries: &[],
                    updates: &updates_shapes,
                },
            )
            .await
        })
        .await
        .map_err(BaseError::from);

    assert!(matches!(
        duplicate_result,
        Err(BaseError::Unrecoverable { .. })
    ));
}

async fn verify_wrong_scope_rollback(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    comic_fixture: &ComicFixture,
    termbase_entry: &TermbaseEntry,
) {
    let other_termbase_entry = TermbaseEntry {
        id: [PREFIX, "other-base"].concat(),
        name: "Other Glossary".into(),
        ..termbase_entry.clone()
    };

    let other_term_entry = TermEntry {
        id: [PREFIX, "other-term"].concat(),
        termbase_id: other_termbase_entry.id.clone(),
        source: "Other".into(),
        targets: vec!["其他".into()],
        comment: None,
        creator_id: comic_fixture.creator_form.id.clone(),
    };

    nucl.coord(async |context| {
        repo.step(
            &mut *context,
            &CreateTermbase {
                entry: &other_termbase_entry,
            },
        )
        .await?;

        repo.step(
            context,
            &CreateTerm {
                entry: &other_term_entry,
            },
        )
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    let rollback_entry = TermEntry {
        id: [PREFIX, "rollback"].concat(),
        termbase_id: termbase_entry.id.clone(),
        source: "Rollback".into(),
        targets: vec!["回滚".into()],
        comment: None,
        creator_id: comic_fixture.creator_form.id.clone(),
    };

    let wrong_scope_update = TermRepl {
        id: other_term_entry.id.clone(),
        source: "Other updated".into(),
        targets: vec!["其他更新".into()],
        comment: Some("must roll back".into()),
    };

    let wrong_scope_result = nucl
        .coord(async |context| {
            let entries_shapes = (std::slice::from_ref(&rollback_entry))
                .iter()
                .map(entry_shape)
                .collect::<Vec<_>>();

            let updates_shapes = (std::slice::from_ref(&wrong_scope_update))
                .iter()
                .map(repl_shape)
                .collect::<Vec<_>>();

            repo.step(
                context,
                &UpsertTerms {
                    termbase_id: &termbase_entry.id,
                    entries: &entries_shapes,
                    updates: &updates_shapes,
                },
            )
            .await
        })
        .await
        .map_err(BaseError::from);

    assert!(matches!(
        wrong_scope_result,
        Err(BaseError::Unrecoverable { .. })
    ));

    assert!(
        repo.run(&GetTermInfo {
            id: &rollback_entry.id,
        })
        .await
        .is_err()
    );

    let unchanged_other = repo
        .run(&GetTermInfo {
            id: &other_term_entry.id,
        })
        .await
        .unwrap();

    assert_eq!(unchanged_other.source, other_term_entry.source);
}

async fn verify_bulk_upsert(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    comic_fixture: &ComicFixture,
    entry: &TermbaseEntry,
) -> Vec<TermRepl> {
    let bulk_entries = (0..200)
        .map(|index| TermEntry {
            id: [PREFIX, "bulk-", &format!("{:03}", &index)].concat(),
            termbase_id: entry.id.clone(),
            source: ["Bulk ", &format!("{:03}", &index)].concat(),
            targets: vec![["Target ", &format!("{:03}", &index)].concat()],
            comment: None,
            creator_id: comic_fixture.creator_form.id.clone(),
        })
        .collect::<Vec<_>>();

    nucl.coord(async |context| {
        let entries_shapes =
            bulk_entries.iter().map(entry_shape).collect::<Vec<_>>();

        repo.step(
            context,
            &UpsertTerms {
                termbase_id: &entry.id,
                entries: &entries_shapes,
                updates: &[],
            },
        )
        .await
    })
    .await
    .unwrap();

    let bulk_updates = bulk_entries
        .iter()
        .enumerate()
        .map(|(index, term_entry)| TermRepl {
            id: term_entry.id.clone(),
            source: format!("{} updated", term_entry.source),
            targets: vec![
                ["Target ", &format!("{:03}", &index), " updated"].concat(),
            ],
            comment: Some("batch updated".into()),
        })
        .collect::<Vec<_>>();

    nucl.coord(async |context| {
        let updates_shapes =
            bulk_updates.iter().map(repl_shape).collect::<Vec<_>>();

        repo.step(
            context,
            &UpsertTerms {
                termbase_id: &entry.id,
                entries: &[],
                updates: &updates_shapes,
            },
        )
        .await
    })
    .await
    .unwrap();

    let bulk_terms = nucl
        .coord(async |context| {
            repo.step(
                context,
                &ListTermInfos::Termbase {
                    termbase_id: &entry.id,
                },
            )
            .await
        })
        .await
        .unwrap()
        .into_iter()
        .filter(|term_info| term_info.id.contains("bulk-"))
        .collect::<Vec<_>>();

    assert_eq!(bulk_terms.len(), 200);
    assert!(bulk_terms.iter().all(|term_info| {
        term_info.source.ends_with(" updated")
            && term_info.comment.as_deref() == Some("batch updated")
    }));
    let first_bulk_term = bulk_terms.as_slice().first().unwrap();

    assert!(bulk_terms.iter().all(|term_info| {
        term_info.updated_at == first_bulk_term.updated_at
    }));

    // Page across one shared update timestamp in deterministic ID order.
    let mut listed_ids = Vec::new();

    for offset in [0, 100] {
        let page = repo
            .run(&ListTermInfos::Query {
                termbase_id: &entry.id,
                fuzzy_source: Some("Bulk "),
                offset,
                limit: PubListLimit::new(100).unwrap(),
            })
            .await
            .unwrap();

        assert_eq!(page.len(), 100);

        listed_ids.extend(page.into_iter().map(|term| term.id));
    }

    assert!(
        listed_ids
            .iter()
            .eq(bulk_updates.iter().map(|term| &term.id))
    );

    bulk_updates
}

async fn verify_import_upsert(
    repo: &RdbRepo,
    nucl: &RdbNucl<ReptRead>,
    comic_fixture: &ComicFixture,
    termbase_entry: &TermbaseEntry,
    term_entry: &TermEntry,
) {
    let imported_entry = TermEntry {
        id: [PREFIX, "imported"].concat(),
        termbase_id: termbase_entry.id.clone(),
        source: "Alpha".into(),
        targets: vec!["阿尔法".into()],
        comment: None,
        creator_id: comic_fixture.creator_form.id.clone(),
    };

    let imported_update = TermRepl {
        id: term_entry.id.clone(),
        source: term_entry.source.clone(),
        targets: vec!["勇者".into(), "英雄".into(), "主角".into()],
        comment: Some("imported".into()),
    };

    nucl.coord(async |context| {
        let entries_shapes = (std::slice::from_ref(&imported_entry))
            .iter()
            .map(entry_shape)
            .collect::<Vec<_>>();

        let updates_shapes = (std::slice::from_ref(&imported_update))
            .iter()
            .map(repl_shape)
            .collect::<Vec<_>>();

        repo.step(
            context,
            &UpsertTerms {
                termbase_id: &termbase_entry.id,
                entries: &entries_shapes,
                updates: &updates_shapes,
            },
        )
        .await
    })
    .await
    .unwrap();

    let port_terms = nucl
        .coord(async |context| {
            repo.step(
                context,
                &ListTermInfos::Termbase {
                    termbase_id: &termbase_entry.id,
                },
            )
            .await
        })
        .await
        .unwrap();

    assert_eq!(port_terms.len(), 2);

    assert_eq!(port_terms.as_slice().first().unwrap().id, term_entry.id);

    assert_eq!(
        port_terms.as_slice().first().unwrap().targets,
        ["勇者", "英雄", "主角"]
    );

    assert_eq!(port_terms.get(1).unwrap().id, imported_entry.id);
}

/// Verifies term array unique and fuzzy roundtrip.
/// # Panics
/// Panics if fixture setup fails or a scenario assertion is violated.
pub async fn term_array_unique_and_fuzzy_roundtrip(shared: RdbCore) {
    //
    let comic_fixture = test_shared::seed_comic(&shared, PREFIX).await;

    let repo = RdbRepo::new(shared.clone(), RepoConfig::default());

    let nucl = RdbNucl::<ReptRead>::new(shared.clone());

    let termbase_entry = TermbaseEntry {
        id: [PREFIX, "base"].concat(),
        team_id: None,
        comic_id: Some(comic_fixture.comic_info.id.clone()),
        name: "Glossary".into(),
        description: None,
        creator_id: comic_fixture.creator_form.id.clone(),
    };

    nucl.coord(async |context| {
        //
        repo.step(
            context,
            &CreateTermbase {
                entry: &termbase_entry,
            },
        )
        .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    let term_entry = TermEntry {
        id: [PREFIX, "main"].concat(),
        termbase_id: termbase_entry.id.clone(),
        source: "100%_Hero".into(),
        targets: vec!["勇者".into(), "英雄".into()],
        comment: Some("not searchable".into()),
        creator_id: comic_fixture.creator_form.id.clone(),
    };

    nucl.coord(async |context| {
        //
        repo.step(&mut *context, &CreateTerm { entry: &term_entry })
            .await?;

        Ok::<(), BaseError>(())
    })
    .await
    .unwrap();

    let persisted =
        repo.run(&GetTermInfo { id: &term_entry.id }).await.unwrap();

    assert_eq!(persisted.targets, vec!["勇者", "英雄"]);

    let listed = repo
        .run(&ListTermInfos::Query {
            termbase_id: &termbase_entry.id,
            fuzzy_source: Some("%_H"),
            offset: 0,
            limit: crate::value::pagination::PubListLimit::new(10).unwrap(),
        })
        .await
        .unwrap();

    assert_eq!(listed.len(), 1);

    verify_import_upsert(
        &repo,
        &nucl,
        &comic_fixture,
        &termbase_entry,
        &term_entry,
    )
    .await;

    let bulk_updates =
        verify_bulk_upsert(&repo, &nucl, &comic_fixture, &termbase_entry).await;

    verify_wrong_scope_rollback(&repo, &nucl, &comic_fixture, &termbase_entry)
        .await;

    verify_duplicate_updates(&repo, &nucl, &termbase_entry, &bulk_updates)
        .await;

    verify_normalized_duplicate(&repo, &nucl, &term_entry).await;

    test_shared::cleanup(&shared, PREFIX).await.unwrap();

    test_shared::assert_no_leftovers(&shared, PREFIX)
        .await
        .unwrap();
}

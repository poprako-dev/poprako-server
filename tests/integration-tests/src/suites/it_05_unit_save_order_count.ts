// it_05 — Unit save: basic creation, counts, export, import/export.
//
// Covers F1/F2 creation and linked ordering plus F10 import/export.

import assert from "node:assert/strict";

import { grantChapterWorkerRoles, withDatabaseClient } from "../db/seed.ts";
import { expectError, expectStatus } from "../http/assertions.ts";
import type { ErrorBody } from "../http/apiClient.ts";
import { assertPageSourceExportInvariant, assertPageSourceUnitInvariant } from "../http/invariants.ts";
import {
    createChapter,
    exportPoprako,
    exportTranslations,
    getChapter,
    importTranslations,
    joinChapterAssignment,
    listPageSourceUnitDiffStats,
    listPageSourceUnitFlaggedStats,
    newBubbleUnit,
    newPageSourceManifest,
    reserveChapterPageSources,
    savePageSourceUnits,
    searchChapterUnits,
    transformChapterUnits,
} from "../http/fixtures.ts";
import { titled } from "../state/prefix.ts";
import { ROLE } from "../state/roles.ts";
import type { RunCtx } from "../state/runCtx.ts";
import { PHASE, stagePhase } from "../state/stages.ts";
import { verifyUnitNotes } from "./unit_notes.ts";
import { saveWithConcurrentReplay } from "./unit_save_tokens.ts";

export const IMPLEMENTED = true as const;

export async function runIt05Module(ctx: RunCtx): Promise<void> {
    assert.ok(ctx.main, "it_02 must have set ctx.main");
    assert.ok(ctx.main.pageIds.length >= 3, "it_03 must have reserved at least 3 pages on main");

    const mainChapterId = ctx.main.chapterId;
    const p0Id = ctx.main.pageIds[0]!;
    const trans01 = ctx.users.get("trans_01")!;
    const proof02 = ctx.users.get("proof_02")!;

    // Establish the editor assignments needed by this Unit suite itself.
    await joinChapterAssignment(trans01.api, mainChapterId, ROLE.TRANSLATOR);
    await joinChapterAssignment(proof02.api, mainChapterId, ROLE.PROOFREADER);

    // ---------- F1. create 5 bubble units on p0 ----------

    const f1Edits = Array.from({ length: 5 }, (_, i) => newBubbleUnit(`p0_lu_0${i + 1}`, 0.1 * (i + 1), 0.1 * (i + 1)));

    f1Edits[0]!.is_flagged = true;

    const f1Save = await saveWithConcurrentReplay(trans01.api, p0Id, f1Edits);

    assert.deepEqual(f1Save.total_unit_count, 5);
    assert.deepEqual(f1Save.translated_unit_count, 0);
    assert.deepEqual(f1Save.proofread_unit_count, 0);

    const mainAfterF1 = await getChapter(ctx.sadmin, mainChapterId);

    assert.deepEqual(mainAfterF1.total_unit_count, 5);

    const exportAfterF1 = await exportPoprako(ctx.sadmin, mainChapterId);
    const p0ExportAfterF1 = exportAfterF1.pages.find((p) => p.page_id === p0Id);

    assert.ok(p0ExportAfterF1, "export must include p0");
    assert.deepEqual(p0ExportAfterF1!.units.length, 5);

    await assertPageSourceUnitInvariant(ctx.sadmin, p0Id);
    await assertPageSourceExportInvariant(ctx.sadmin, mainChapterId, p0Id);

    // Capture unit IDs in export order for F2.
    const p0UnitIds = f1Save.unit_infos.map((unit) => unit.id);

    // F1 flags: shared ordinary fields, nullable patches, tombstones, and page navigation.
    const flaggedId = p0UnitIds[0]!;
    const flaggedStats = [{ page_source_id: p0Id, index: 0, flagged_unit_count: 1 }];
    const stagesBeforeFlags = (await getChapter(ctx.sadmin, mainChapterId)).stages;

    assert.deepEqual(
        f1Save.unit_infos.map((unit) => unit.is_flagged),
        [true, false, false, false, false],
    );
    assert.deepEqual(await listPageSourceUnitFlaggedStats(proof02.api, mainChapterId), flaggedStats);

    const unchangedFlag = await savePageSourceUnits(trans01.api, p0Id, [
        { edit: "patch", id: flaggedId, is_flagged: null },
    ]);
    assert.ok(unchangedFlag.unit_infos[0]!.is_flagged);
    assert.deepEqual(
        unchangedFlag.unit_infos.map((unit) => unit.updated_at),
        f1Save.unit_infos.map((unit) => unit.updated_at),
    );
    assert.deepEqual(unchangedFlag.translated_unit_count, 0);
    assert.deepEqual(unchangedFlag.proofread_unit_count, 0);

    await savePageSourceUnits(proof02.api, p0Id, [{ edit: "patch", id: flaggedId, is_flagged: false }]);
    assert.deepEqual(await listPageSourceUnitFlaggedStats(trans01.api, mainChapterId), []);
    await savePageSourceUnits(trans01.api, p0Id, [{ edit: "patch", id: flaggedId, is_flagged: true }]);
    await savePageSourceUnits(proof02.api, p0Id, [{ edit: "delete", id: flaggedId }]);
    assert.deepEqual(await listPageSourceUnitFlaggedStats(trans01.api, mainChapterId), []);
    const restoredFlag = await savePageSourceUnits(proof02.api, p0Id, [{ edit: "patch", id: flaggedId }]);
    assert.ok(restoredFlag.unit_infos[0]!.is_flagged);
    assert.deepEqual(await listPageSourceUnitFlaggedStats(trans01.api, mainChapterId), flaggedStats);
    assert.deepEqual((await getChapter(ctx.sadmin, mainChapterId)).stages, stagesBeforeFlags);

    await verifyUnitNotes(ctx);

    // ---------- F2. next_id insert ----------

    const anchoredEdit = {
        edit: "create" as const,
        local_id: "p0_lu_insert_before_02",
        next_id: p0UnitIds[1],
        is_bubble: true,
        coord: {
            x_coord: 0.15,
            y_coord: 0.15,
        },
    };

    const f2Save = await savePageSourceUnits(trans01.api, p0Id, [anchoredEdit]);

    assert.deepEqual(f2Save.total_unit_count, 6, "total 5 -> 6 after next_id insert");

    const exportAfterF2 = await exportPoprako(ctx.sadmin, mainChapterId);
    const p0ExportAfterF2 = exportAfterF2.pages.find((p) => p.page_id === p0Id)!;

    const f2Order = [...p0ExportAfterF2.units].sort((a, b) => a.unit_index - b.unit_index).map((u) => u.unit_id);

    // New unit inserted before the 2nd unit: [u0, inserted, u1, u2, u3, u4]
    assert.deepEqual(f2Order.length, 6);
    assert.deepEqual(f2Order[0], p0UnitIds[0], "u0 stays first");
    assert.deepEqual(f2Order[1], f2Save.unit_infos[1]!.id, "inserted unit before u1");
    assert.deepEqual(f2Order[2], p0UnitIds[1], "u1 shifted to index 2");

    await assertPageSourceExportInvariant(ctx.sadmin, mainChapterId, p0Id);

    // ---------- F3. Chapter Unit search and literal transform ----------

    await savePageSourceUnits(trans01.api, p0Id, [
        {
            edit: "patch",
            id: p0UnitIds[0]!,
            translation: {
                type: "assign",
                value: { translated_text: "alpha beta" },
            },
        },
    ]);

    await savePageSourceUnits(proof02.api, p0Id, [
        {
            edit: "patch",
            id: p0UnitIds[0]!,
            revision: {
                type: "assign",
                value: {
                    is_proofread: false,
                    proofread_text: "alpha reviewed",
                },
            },
        },
    ]);

    const unitDiffStats = await listPageSourceUnitDiffStats(proof02.api, mainChapterId);

    assert.deepEqual(unitDiffStats, [
        {
            page_source_id: p0Id,
            index: 0,
            translated_unit_count: 1,
            editted_unit_count: 1,
            proofreader_append_unit_count: 0,
        },
    ]);

    await savePageSourceUnits(proof02.api, p0Id, [
        {
            edit: "patch",
            id: p0UnitIds[1]!,
            revision: {
                type: "assign",
                value: { is_proofread: false, proofread_text: "revision only" },
            },
        },
    ]);

    const appendedStats = await listPageSourceUnitDiffStats(proof02.api, mainChapterId);

    assert.deepEqual(appendedStats, [{ ...unitDiffStats[0]!, proofreader_append_unit_count: 1 }]);

    await savePageSourceUnits(proof02.api, p0Id, [
        {
            edit: "patch",
            id: p0UnitIds[1]!,
            revision: { type: "clear" },
        },
    ]);

    expectStatus(await proof02.api.get(`/api/v1/chapters/${mainChapterId}/page-sources/editted-diffs`), 404);

    const searchMatches = await searchChapterUnits(trans01.api, mainChapterId, "translated_text", " alpha ");

    assert.deepEqual(
        searchMatches.map((unit) => unit.id),
        [p0UnitIds[0]],
    );

    await savePageSourceUnits(trans01.api, p0Id, [
        {
            edit: "patch",
            id: p0UnitIds[0]!,
            translation: {
                type: "assign",
                value: { translated_text: "Case %_\\ literal" },
            },
        },
    ]);

    const literalMatches = await searchChapterUnits(trans01.api, mainChapterId, "translated_text", "%_\\");

    assert.deepEqual(
        literalMatches.map((unit) => unit.id),
        [p0UnitIds[0]],
    );

    assert.deepEqual(
        await searchChapterUnits(trans01.api, mainChapterId, "translated_text", "case"),
        [],
        "search remains case-sensitive",
    );

    assert.deepEqual(
        await searchChapterUnits(trans01.api, mainChapterId, "translated_text", "reviewed"),
        [],
        "search only examines the requested text field",
    );

    const proofreadMatches = await searchChapterUnits(proof02.api, mainChapterId, "proofread_text", "reviewed");

    assert.deepEqual(
        proofreadMatches.map((unit) => unit.id),
        [p0UnitIds[0]],
    );

    assert.deepEqual(
        await searchChapterUnits(trans01.api, mainChapterId, "translated_text", "\0"),
        [],
        "PostgreSQL-incompatible NUL is a literal non-match",
    );

    const insertedUnitId = f2Save.unit_infos[1]!.id;

    await savePageSourceUnits(trans01.api, p0Id, [
        {
            edit: "patch",
            id: p0UnitIds[0]!,
            translation: {
                type: "assign",
                value: { translated_text: "visible-order-marker" },
            },
        },
        {
            edit: "patch",
            id: insertedUnitId,
            translation: {
                type: "assign",
                value: { translated_text: "visible-order-marker" },
            },
        },
        {
            edit: "patch",
            id: p0UnitIds[1]!,
            translation: {
                type: "assign",
                value: { translated_text: "visible-order-marker" },
            },
        },
    ]);

    await savePageSourceUnits(trans01.api, p0Id, [{ edit: "delete", id: insertedUnitId }]);

    const visibleOrderMatches = await searchChapterUnits(
        trans01.api,
        mainChapterId,
        "translated_text",
        "visible-order-marker",
    );

    assert.deepEqual(
        visibleOrderMatches.map((unit) => unit.id),
        [p0UnitIds[0], p0UnitIds[1]],
        "hidden chain nodes are excluded without changing visible order",
    );

    await savePageSourceUnits(trans01.api, p0Id, [
        {
            edit: "patch",
            id: insertedUnitId,
            translation: {
                type: "assign",
                value: { translated_text: "restored" },
            },
        },
        {
            edit: "patch",
            id: p0UnitIds[0]!,
            translation: {
                type: "assign",
                value: { translated_text: "alpha beta" },
            },
        },
    ]);

    // Check the UTF-8 limit before saving or applying an expanding replacement.
    const oversized = "字".repeat(1365) + "ab";
    for (const fields of [
        { translation: { type: "assign", value: { translated_text: oversized } } },
        { revision: { type: "assign", value: { is_proofread: true, proofread_text: oversized } } },
        { typography_note: { type: "assign", value: oversized } },
        { translation_note: { type: "assign", value: oversized } },
    ]) {
        expectError(
            await trans01.api.post<ErrorBody>(
                `/api/v1/page-sources/${p0Id}/units/save?save_id=${crypto.randomUUID()}`,
                [{ edit: "patch", id: p0UnitIds[0]!, ...fields }],
            ),
            422,
            2,
        );
    }
    expectError(
        await trans01.api.post<ErrorBody>(`/api/v1/chapters/${mainChapterId}/units/transform`, {
            part: "translated_text",
            units: [{ unit_id: p0UnitIds[0]!, transforms: [{ origin: "a", target: "x".repeat(2048) }] }],
        }),
        422,
        2,
    );

    // Reject more than 20 literal transforms on one Unit.
    expectError(
        await trans01.api.post<ErrorBody>(`/api/v1/chapters/${mainChapterId}/units/transform`, {
            part: "translated_text",
            units: [
                {
                    unit_id: p0UnitIds[0]!,
                    transforms: Array.from({ length: 21 }, (_, index) => ({ origin: String(index), target: "x" })),
                },
            ],
        }),
        422,
        2,
    );

    await transformChapterUnits(trans01.api, mainChapterId, "translated_text", [
        {
            unit_id: p0UnitIds[0]!,
            transforms: [
                { origin: "alpha", target: "beta" },
                { origin: "beta", target: "final" },
            ],
        },
        {
            unit_id: "missing-unit-is-skipped",
            transforms: [{ origin: "alpha", target: "unused" }],
        },
    ]);

    const transformed = await searchChapterUnits(trans01.api, mainChapterId, "translated_text", "final");

    assert.deepEqual(transformed[0]!.translated_text, "beta final");

    expectError(
        await trans01.api.get<ErrorBody>(
            `/api/v1/chapters/${mainChapterId}/units/search?part=translated_text&phrase=%20%E3%80%80%20`,
        ),
        422,
        2,
    );

    // ---------- F3a. Chapter Unit search match limit ----------

    const searchLimitChapter = await createChapter(ctx.sadmin, ctx.main.comicId, titled("Unit 搜索上限"));

    await grantChapterWorkerRoles(searchLimitChapter.id, ctx.ids.defaultUserId);

    const searchLimitPageSources = await reserveChapterPageSources(
        ctx.sadmin,
        searchLimitChapter.id,
        newPageSourceManifest(2, "jpg"),
    );

    const firstPageSourceEdits = Array.from({ length: 100 }, (_, unitIndex) => ({
        ...newBubbleUnit(`search-limit-${unitIndex}`, unitIndex / 100, unitIndex / 100),
        translation: { translated_text: `日-${unitIndex}` },
    }));

    await savePageSourceUnits(ctx.sadmin, searchLimitPageSources.pages[0]!.page_source_id, firstPageSourceEdits);

    const hundredMatches = await searchChapterUnits(ctx.sadmin, searchLimitChapter.id, "translated_text", "日");

    assert.deepEqual(hundredMatches.length, 100);

    await savePageSourceUnits(ctx.sadmin, searchLimitPageSources.pages[1]!.page_source_id, [
        {
            ...newBubbleUnit("search-limit-101", 0.5, 0.5),
            translation: { translated_text: "第 101 个日文匹配" },
        },
    ]);

    expectError(
        await ctx.sadmin.get<ErrorBody>(
            `/api/v1/chapters/${searchLimitChapter.id}/units/search?part=translated_text&phrase=%E6%97%A5`,
        ),
        422,
        2,
    );

    expectStatus(await ctx.sadmin.delete<null>(`/api/v1/chapters/${searchLimitChapter.id}`), 204);

    // ---------- F10. import/export regression ----------

    await savePageSourceUnits(trans01.api, p0Id, [{ edit: "patch", id: flaggedId, is_flagged: true }]);

    const mainExports = await exportTranslations(ctx.sadmin, mainChapterId, ["poprako", "label_plus"]);

    assert.ok(mainExports.poprako, "combined export must contain PopRaKo");

    assert.ok(mainExports.label_plus, "combined export must contain LabelPlus");

    const mainExport = mainExports.poprako;

    assert.ok(mainExport.pages.some((page) => page.units.some((unit) => unit.is_flagged)));

    assert.ok(mainExport.chapter_id);
    assert.ok(mainExport.comic_id);
    assert.ok(mainExport.pages.length > 0);

    const mainLabelPlus = mainExports.label_plus;

    assert.ok(mainLabelPlus.length > 0, "label-plus export must be non-empty text");

    // Original names remain opt-in and do not change the native document.
    const rawExports = await exportTranslations(ctx.sadmin, mainChapterId, ["poprako", "label_plus"], true);

    assert.deepEqual(rawExports.poprako, mainExports.poprako);
    assert.ok(rawExports.label_plus?.includes(">>>>>>>>[原稿 01.PNG]<<<<<<<<"));
    assert.ok(rawExports.label_plus?.includes(">>>>>>>>[replacement.JPG]<<<<<<<<"));
    assert.ok(rawExports.label_plus?.includes(">>>>>>>>[001.jpg]<<<<<<<<"));
    assert.ok(!mainLabelPlus.includes("原稿 01.PNG"));
    assert.deepEqual(rawExports.raw_idents, [
        { page_source_id: ctx.main.pageIds[0]!, raw_ident: "原稿 01.PNG" },
        { page_source_id: ctx.main.pageIds[2]!, raw_ident: "replacement.JPG" },
    ]);
    assert.deepEqual(mainExports.raw_idents, null);

    const rawDownload = await ctx.sadmin.get(
        `/api/v1/chapters/${mainChapterId}/translations/export/download?format=poprako,label_plus&with_raw_ident=true`,
    );

    expectStatus(rawDownload, 200);
    assert.deepEqual(JSON.parse(rawDownload.rawText), rawExports);

    const missingSwitch = await ctx.sadmin.get(
        `/api/v1/chapters/${mainChapterId}/translations/export?format=poprako,label_plus`,
    );

    expectStatus(missingSwitch, 200);
    assert.deepEqual(JSON.parse(missingSwitch.rawText), mainExports);

    const gangtieId = ctx.ids.comicIds["钢铁魔女"]!;
    const f10Chapter = await createChapter(ctx.sadmin, gangtieId, titled("第 7 话 F10导入"));

    const guest01 = ctx.users.get("guest_01")!;

    await exportPoprako(guest01.api, f10Chapter.id);

    const chapterAfterUnassignedMemberExport = await getChapter(ctx.sadmin, f10Chapter.id);

    assert.deepEqual(
        stagePhase(chapterAfterUnassignedMemberExport.stages, "typeset-redraw"),
        PHASE.PENDING,
        "an unassigned team member export must not start typeset/redraw",
    );

    // F10.roles: only chapter artwork workers start typesetting on export.
    await exportPoprako(ctx.sadmin, f10Chapter.id);

    await joinChapterAssignment(trans01.api, f10Chapter.id, ROLE.TRANSLATOR);

    await exportPoprako(trans01.api, f10Chapter.id);

    assert.deepEqual(
        stagePhase((await getChapter(ctx.sadmin, f10Chapter.id)).stages, "typeset-redraw"),
        PHASE.PENDING,
        "team administration and translation assignment must not start typesetting on export",
    );

    const type01 = ctx.users.get("type_01")!;

    await joinChapterAssignment(type01.api, f10Chapter.id, ROLE.TYPESETTER);

    await exportPoprako(type01.api, f10Chapter.id);

    await exportPoprako(type01.api, f10Chapter.id);

    assert.deepEqual(
        stagePhase((await getChapter(ctx.sadmin, f10Chapter.id)).stages, "typeset-redraw"),
        PHASE.ACTIVE,
        "a typesetter export starts typesetting idempotently",
    );

    await grantChapterWorkerRoles(f10Chapter.id, ctx.ids.defaultUserId);

    await withDatabaseClient(async (client) => {
        await client.query(
            `
              UPDATE "t_assignment"
              SET
                "f_assigned_proofreader_at" = NOW(),
                "f_updated_at" = NOW()
              WHERE "f_chapter_id" = $1
                AND "f_user_id" = $2
            `,
            [f10Chapter.id, ctx.ids.defaultUserId],
        );
    });

    const f10Reserve = await reserveChapterPageSources(
        ctx.sadmin,
        f10Chapter.id,
        newPageSourceManifest(mainExport.pages.length, "jpg"),
    );

    assert.deepEqual(f10Reserve.pages.length, mainExport.pages.length);

    // JSON body and query enum values use snake_case.
    expectStatus(
        await ctx.sadmin.post<ErrorBody>(`/api/v1/chapters/${f10Chapter.id}/translations/import`, {
            content: "garbage-content",
            format: "label-plus",
            mode: "overwrite",
        }),
        422,
    );

    // Mode is required even when the source content is otherwise valid.
    expectStatus(
        await ctx.sadmin.post<ErrorBody>(`/api/v1/chapters/${f10Chapter.id}/translations/import`, {
            content: JSON.stringify(mainExport),
            format: "poprako",
        }),
        422,
    );

    // Valid format with invalid content -> 422/2.
    expectError(
        await ctx.sadmin.post<ErrorBody>(`/api/v1/chapters/${f10Chapter.id}/translations/import`, {
            content: "garbage-content",
            format: "label_plus",
            mode: "overwrite",
        }),
        422,
        2,
    );

    const imported = await importTranslations(
        ctx.sadmin,
        f10Chapter.id,
        "poprako",
        "overwrite",
        JSON.stringify(mainExport),
    );

    const populatedPageSourceCount = mainExport.pages.filter((page) => page.units.length > 0).length;

    assert.deepEqual(imported.imported_page_source_count, populatedPageSourceCount);
    assert.deepEqual(
        imported.imported_unit_count,
        mainExport.pages.reduce((count, page) => count + page.units.length, 0),
    );

    const importedExport = await exportPoprako(ctx.sadmin, f10Chapter.id);

    assert.deepEqual(importedExport.pages.length, mainExport.pages.length);

    mainExport.pages.forEach((sourcePageSource, pageIndex) => {
        const targetPageSource = importedExport.pages[pageIndex]!;
        const sourceUnits = [...sourcePageSource.units].sort((a, b) => a.unit_index - b.unit_index);
        const targetUnits = [...targetPageSource.units].sort((a, b) => a.unit_index - b.unit_index);

        assert.deepEqual(targetUnits.length, sourceUnits.length);

        sourceUnits.forEach((sourceUnit, unitIndex) => {
            const targetUnit = targetUnits[unitIndex]!;

            assert.deepEqual(targetUnit.unit_index, sourceUnit.unit_index);
            assert.deepEqual(targetUnit.x_coord, sourceUnit.x_coord);
            assert.deepEqual(targetUnit.y_coord, sourceUnit.y_coord);
            assert.deepEqual(targetUnit.is_bubble, sourceUnit.is_bubble);
            assert.deepEqual(targetUnit.is_flagged, sourceUnit.is_flagged);
            assert.deepEqual(targetUnit.translated_text, sourceUnit.translated_text);
            assert.deepEqual(targetUnit.is_proofread, sourceUnit.is_proofread);
            assert.deepEqual(targetUnit.proofread_text, sourceUnit.proofread_text);
            assert.notDeepEqual(targetUnit.unit_id, sourceUnit.unit_id);
        });
    });

    await importTranslations(ctx.sadmin, f10Chapter.id, "poprako", "overwrite", JSON.stringify(mainExport));

    const repeatedExport = await exportPoprako(ctx.sadmin, f10Chapter.id);
    assert.deepEqual(
        repeatedExport.pages.map((page) => page.units.length),
        importedExport.pages.map((page) => page.units.length),
    );

    const keepSource = JSON.parse(JSON.stringify(mainExport)) as typeof mainExport;
    const keepSourcePageSource = keepSource.pages.find((page) => page.units.length > 0);

    assert.ok(keepSourcePageSource, "export fixture must contain a populated page");

    keepSourcePageSource.units[0]!.translated_text = "keep must not replace this text";
    keepSourcePageSource.units[0]!.is_flagged = !keepSourcePageSource.units[0]!.is_flagged;

    const beforeKeepExport = await exportPoprako(ctx.sadmin, f10Chapter.id);
    const kept = await importTranslations(ctx.sadmin, f10Chapter.id, "poprako", "keep", JSON.stringify(keepSource));
    const afterKeepExport = await exportPoprako(ctx.sadmin, f10Chapter.id);

    assert.deepEqual(kept.imported_page_source_count, 0);
    assert.deepEqual(kept.imported_unit_count, 0);
    assert.deepEqual(afterKeepExport, beforeKeepExport);

    // Older PopRaKo documents without flags still import as unflagged.
    const legacyExport = JSON.stringify(mainExport, (key, value) => (key === "is_flagged" ? undefined : value));
    await importTranslations(ctx.sadmin, f10Chapter.id, "poprako", "overwrite", legacyExport);
    const legacyRoundtrip = await exportPoprako(ctx.sadmin, f10Chapter.id);
    assert.ok(legacyRoundtrip.pages.every((page) => page.units.every((unit) => unit.is_flagged === false)));
    assert.deepEqual(await listPageSourceUnitFlaggedStats(ctx.sadmin, f10Chapter.id), []);

    // cleanup F10 aux chapter
    expectStatus(await ctx.sadmin.delete<null>(`/api/v1/chapters/${f10Chapter.id}`), 204);
}

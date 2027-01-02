// it_09 — Cross-team isolation, outsider permissions, and online-user leases.
//
// Preconditions:
//   - it_00 + it_01 have run. it_02 has run (default team has worksets/comics
//     to probe isolation against).
//
// Postconditions:
//   - `ctx.secondTeam = { teamId, outsider: UserClient }`.
//   - `ctx.users.set("outsider_01", outsiderClient)`.
//   - outsider_01 is a member of the SECOND team only (RAW_PROVIDER).
//
// Covers test-plan: I1 and team-scoped online-user presence.
//
// Grounded pins:
//   - team create: sadmin only. sadmin auto-becomes ADMIN of the new team.
//   - team delete: team admin (sadmin for the new team).
//   - workset/comic/chapter list/get on a team the caller is not a member of
//     -> 403/4.
//   - announcement/comment/member-invitation/assignment-invitation create
//     targeting a team the caller is not a member of -> 403/4.
//   - `GET /api/v1/teams?user_id={outsiderId}` returns only teams the outsider
//     joined (the second team), NOT the default team.
//
// Status: IMPLEMENTED.

import assert from "node:assert/strict";

import { testEnv } from "../config/env.ts";
import { expectError, expectNoContent, expectSuccessData, expectSuccessList } from "../http/assertions.ts";
import type { ErrorBody, SuccessBody } from "../http/apiClient.ts";
import { ApiClient } from "../http/apiClient.ts";
import {
    createMemberInvitation,
    createTeam,
    getMyInfo,
    getUserInfo,
    listMyMembers,
    listTeamMembers,
    listTeams,
    registerInvitee,
} from "../http/fixtures.ts";
import type { ComicInfoView, ListComicInfosVal, MemberInfoView } from "../http/types.ts";
import { nickname, password, qid, titled } from "../state/prefix.ts";
import { ROLE } from "../state/roles.ts";
import { OUTSIDER_PERSONA, type RunCtx, type UserClient } from "../state/runCtx.ts";

export const IMPLEMENTED = true as const;

export async function runIt09Module(ctx: RunCtx): Promise<void> {
    const defaultTeamId = ctx.ids.defaultTeamId;
    const trans01 = ctx.users.get("trans_01")!;

    // ---------- I1.1 sadmin creates the second team ----------

    const secondTeam = await createTeam(ctx.sadmin, titled("外包协作组"), "cross-team isolation");

    ctx.secondTeam = { teamId: secondTeam.id, outsider: null, outsiderInvitationId: "", outsiderMemberId: "" };

    // ---------- I1.2 invite outsider_01 to the second team ----------

    const outsiderPersona = { ...OUTSIDER_PERSONA, qid: qid(OUTSIDER_PERSONA.persona) };
    const outsiderInv = await createMemberInvitation(ctx.sadmin, secondTeam.id, outsiderPersona.qid, ROLE.RAW_PROVIDER);

    // ---------- I1.3 outsider registers + logs in ----------

    const { api: outsiderApi, userId: outsiderUserId } = await registerInvitee(
        outsiderInv.code,
        outsiderPersona.qid,
        nickname(outsiderPersona.persona),
        password(outsiderPersona.persona),
    );

    const outsiderMembers = await listMyMembers(outsiderApi);

    assert.deepEqual(outsiderMembers.length, 1, "outsider must have exactly one membership (second team)");
    assert.deepEqual(outsiderMembers[0]!.team_id, secondTeam.id, "outsider must be in the second team");
    assert.deepEqual(outsiderMembers[0]!.roles, ROLE.RAW_PROVIDER);

    const outsiderClient: UserClient = {
        persona: outsiderPersona.persona,
        api: outsiderApi,
        userId: outsiderUserId,
        qid: outsiderPersona.qid,
        memberIds: { [secondTeam.id]: outsiderMembers[0]!.id },
        roles: ROLE.RAW_PROVIDER,
    };

    ctx.secondTeam.outsider = outsiderClient;
    ctx.secondTeam.outsiderInvitationId = outsiderInv.id;
    ctx.secondTeam.outsiderMemberId = outsiderMembers[0]!.id;
    ctx.users.set("outsider_01", outsiderClient);

    // ---------- I1.4 outsider cannot see/touch default-team descendants ----------

    const defaultMemberId = trans01.memberIds[defaultTeamId];

    assert.ok(defaultMemberId);

    // I1.tags: only the membership owner can change tags.
    const memberPath = `/api/v1/members/${defaultMemberId}`;
    const memberTags = `${memberPath}/tags`;
    const tags = ["日语", "A,B", "a,b"];
    const fullTags = Array.from({ length: 16 }, (_, index) => "字".repeat(21) + index.toString(16));
    const invalidTags = [[...fullTags, "extra"], ["字".repeat(21) + "ab"]];
    expectNoContent(await trans01.api.put<null>(memberTags, { tags: fullTags }));
    const duplicate = { tags: ["new", "other", "new"] };
    expectNoContent(await trans01.api.put<null>(memberTags, { tags }));
    expectError(await ctx.sadmin.put<ErrorBody>(memberTags, { tags: [] }), 403, 4);
    expectError(await ctx.sadmin.delete<ErrorBody>(memberTags), 403, 4);
    const plain = expectSuccessData<MemberInfoView>(await ctx.sadmin.get(memberPath), 200);
    assert.equal(Object.hasOwn(plain, "tags"), false);
    const readTags = async () =>
        expectSuccessData<MemberInfoView>(await ctx.sadmin.get(`${memberPath}?incl=tags`), 200).tags;
    assert.deepEqual(await readTags(), tags);
    for (const invalid of invalidTags) {
        expectError(await trans01.api.put<ErrorBody>(memberTags, { tags: invalid }), 422, 2);
    }
    expectError(await trans01.api.put<ErrorBody>(memberTags, duplicate), 422, 2);
    assert.deepEqual(await readTags(), tags);
    const mine = await listMyMembers(trans01.api, "&incl=tags");
    const teamMembers = await listTeamMembers(ctx.sadmin, defaultTeamId, "&incl=user&incl=tags");
    for (const members of [mine, teamMembers]) {
        assert.deepEqual(members.find((member) => member.id === defaultMemberId)?.tags, tags);
    }
    expectNoContent(await trans01.api.put<null>(memberTags, { tags: [] }));
    assert.deepEqual(await readTags(), []);
    expectNoContent(await trans01.api.put<null>(memberTags, { tags }));
    expectNoContent(await trans01.api.delete<null>(memberTags));
    expectNoContent(await trans01.api.delete<null>(memberTags));
    assert.deepEqual(await readTags(), []);

    expectError(await outsiderApi.get<ErrorBody>(`/api/v1/members/${defaultMemberId}?incl=working_state`), 403, 4);
    expectError(
        await outsiderApi.get<ErrorBody>(`/api/v1/members/${defaultMemberId}/participations?offset=0&limit=20`),
        403,
        4,
    );
    expectError(
        await outsiderApi.get<ErrorBody>(
            `/api/v1/members?owner_id=${trans01.userId}&incl=working_state&offset=0&limit=20`,
        ),
        403,
        4,
    );

    // user-scoped team list returns only the second team
    const outsiderTeams = await listTeams(outsiderApi, outsiderUserId);

    assert.ok(
        !outsiderTeams.find((t) => t.id === defaultTeamId),
        "outsider must not see default team in user-scoped list",
    );
    assert.ok(
        outsiderTeams.find((t) => t.id === secondTeam.id),
        "outsider must see the second team",
    );

    // outsider list default-team worksets -> 403/4
    expectError(await outsiderApi.get<ErrorBody>(`/api/v1/teams/${defaultTeamId}/worksets?offset=0&limit=20`), 403, 4);

    // The it_02 fixtures are required for comic isolation and tag checks.
    const defaultWorksetId = ctx.ids.worksetIds["连载池"];

    assert.ok(defaultWorksetId);
    expectError(await outsiderApi.get<ErrorBody>(`/api/v1/worksets/${defaultWorksetId}`), 403, 4);

    // outsider list comics / chapters / pages / units on default-team descendants
    expectError(
        await outsiderApi.get<ErrorBody>(`/api/v1/worksets/${defaultWorksetId}/comics?offset=0&limit=20`),
        403,
        4,
    );

    const defaultComicId = ctx.ids.comicIds["星尘旅人"];

    assert.ok(defaultComicId);
    // I1.tags: only the comic's own team administrator can change tags.
    const comicPath = `/api/v1/comics/${defaultComicId}`;
    const comicTags = `${comicPath}/tags`;
    expectNoContent(await ctx.sadmin.put<null>(comicTags, { tags: ["old"] }));
    expectNoContent(await ctx.sadmin.put<null>(comicTags, { tags }));
    expectError(await trans01.api.put<ErrorBody>(comicTags, { tags: [] }), 403, 4);
    expectError(await trans01.api.delete<ErrorBody>(comicTags), 403, 4);
    expectError(await outsiderApi.put<ErrorBody>(comicTags, { tags }), 403, 4);
    const readComicTags = async () =>
        expectSuccessData<ComicInfoView>(await trans01.api.get(`${comicPath}?incl=tags`), 200).tags;
    assert.deepEqual(await readComicTags(), tags);
    for (const invalid of invalidTags) {
        expectError(await ctx.sadmin.put<ErrorBody>(comicTags, { tags: invalid }), 422, 2);
    }
    expectError(await ctx.sadmin.put<ErrorBody>(comicTags, duplicate), 422, 2);
    assert.deepEqual(await readComicTags(), tags);
    const comics = expectSuccessData<ListComicInfosVal>(
        await trans01.api.get(`/api/v1/worksets/${defaultWorksetId}/comics?incl=tags&offset=0&limit=50`),
        200,
    ).comics;
    assert.deepEqual(comics.find((comic) => comic.id === defaultComicId)?.tags, tags);
    expectNoContent(await ctx.sadmin.delete<null>(comicTags));
    assert.deepEqual(await readComicTags(), []);
    expectNoContent(await ctx.sadmin.put<null>(comicTags, { tags }));
    expectNoContent(await ctx.sadmin.put<null>(comicTags, { tags: [] }));
    assert.deepEqual(await readComicTags(), []);

    expectError(await outsiderApi.get<ErrorBody>(`/api/v1/comics/${defaultComicId}?incl=workset.team`), 403, 4);

    expectError(
        await outsiderApi.get<ErrorBody>(`/api/v1/comics/${defaultComicId}/chapters?offset=0&limit=20`),
        403,
        4,
    );

    if (ctx.main) {
        expectError(await outsiderApi.get<ErrorBody>(`/api/v1/chapters/${ctx.main.chapterId}`), 403, 4);

        expectError(
            await outsiderApi.get<ErrorBody>(`/api/v1/chapters/${ctx.main.chapterId}/page-sources?offset=0&limit=20`),
            403,
            4,
        );

        expectError(
            await outsiderApi.get<ErrorBody>(
                `/api/v1/chapters/${ctx.main.chapterId}/workflow-records?offset=0&limit=20`,
            ),
            403,
            4,
        );
    }

    // outsider create comment / announcement / member invitation / assignment
    // invitation targeting the default team -> 403/4
    expectError(
        await outsiderApi.post<ErrorBody>("/api/v1/comments", {
            content: "x",
            team_id: defaultTeamId,
        }),
        403,
        4,
    );

    expectError(
        await outsiderApi.post<ErrorBody>("/api/v1/announcements", {
            content: "x",
            team_id: defaultTeamId,
            title: "x",
        }),
        403,
        4,
    );

    expectError(
        await outsiderApi.post<ErrorBody>("/api/v1/member-invitations", {
            invitee_qid: qid("outsider_99"),
            roles: ROLE.RAW_PROVIDER,
            team_id: defaultTeamId,
        }),
        403,
        4,
    );

    // outsider receives no default-team workflow mails (no earlier module
    // addressed mails to outsider; the mail list must be empty).
    const outsiderMails = await (await import("../http/fixtures.ts")).listSystemMails(outsiderApi);

    assert.deepEqual(outsiderMails.length, 0, "outsider must have no system mails");

    // ---------- I1.9 default-team members have no second-team powers ----------

    // trans_01 list second-team worksets -> 403/4
    expectError(await trans01.api.get<ErrorBody>(`/api/v1/teams/${secondTeam.id}/worksets?offset=0&limit=20`), 403, 4);

    // trans_01 create workset in the second team -> 403/4
    expectError(
        await trans01.api.post<ErrorBody>("/api/v1/worksets", {
            description: "x",
            name: titled("trans-second-ws"),
            team_id: secondTeam.id,
        }),
        403,
        4,
    );

    // ---------- I1.10 online-user leases stay team-scoped ----------

    const inactiveUser = await getMyInfo(trans01.api);

    await new Promise((resolve) => setTimeout(resolve, 10));

    assert.deepEqual((await getMyInfo(trans01.api)).last_active_at, inactiveUser.last_active_at);
    assert.deepEqual((await getUserInfo(trans01.api, trans01.userId)).last_active_at, inactiveUser.last_active_at);

    expectNoContent(await trans01.api.put<null>(`/api/v1/teams/${defaultTeamId}/mark-self-online`));

    const activeUser = await getMyInfo(trans01.api);
    const activeMembers = await listMyMembers(trans01.api);

    assert.ok(activeUser.last_active_at > inactiveUser.last_active_at);
    assert.ok(activeMembers.every((member) => member.last_active_at === activeUser.last_active_at));

    // Repeated marks renew the same lease and remain idempotent.
    expectNoContent(await trans01.api.put<null>(`/api/v1/teams/${defaultTeamId}/mark-self-online`));

    expectNoContent(await ctx.sadmin.put<null>(`/api/v1/teams/${defaultTeamId}/mark-self-online`));

    expectNoContent(await outsiderApi.put<null>(`/api/v1/teams/${secondTeam.id}/mark-self-online`));

    expectNoContent(await ctx.sadmin.put<null>(`/api/v1/teams/${secondTeam.id}/mark-self-online`));

    const defaultOnlineUserIds = expectSuccessList<string>(
        await ctx.sadmin.get<SuccessBody<string[]>>(`/api/v1/teams/${defaultTeamId}/online-users`),
        200,
    );

    assert.deepEqual(
        defaultOnlineUserIds,
        [ctx.ids.defaultUserId, trans01.userId].sort(),
        "default team online users must be sorted and team-scoped",
    );

    const secondOnlineUserIds = expectSuccessList<string>(
        await outsiderApi.get<SuccessBody<string[]>>(`/api/v1/teams/${secondTeam.id}/online-users`),
        200,
    );

    assert.deepEqual(
        secondOnlineUserIds,
        [ctx.ids.defaultUserId, outsiderUserId].sort(),
        "second team online users must not include default-team-only users",
    );

    const outsiderBeforeRejectedMark = await getMyInfo(outsiderApi);

    expectError(await outsiderApi.put<ErrorBody>(`/api/v1/teams/${defaultTeamId}/mark-self-online`), 403, 4);

    assert.deepEqual((await getMyInfo(outsiderApi)).last_active_at, outsiderBeforeRejectedMark.last_active_at);

    expectError(await outsiderApi.get<ErrorBody>(`/api/v1/teams/${defaultTeamId}/online-users`), 403, 4);

    expectError(await trans01.api.put<ErrorBody>(`/api/v1/teams/${secondTeam.id}/mark-self-online`), 403, 4);

    expectError(await trans01.api.get<ErrorBody>(`/api/v1/teams/${secondTeam.id}/online-users`), 403, 4);

    const anon = new ApiClient(testEnv.apiBaseUrl);

    expectError(await anon.put<ErrorBody>(`/api/v1/teams/${defaultTeamId}/mark-self-online`), 401, 3);

    expectError(await anon.get<ErrorBody>(`/api/v1/teams/${defaultTeamId}/online-users`), 401, 3);

    // ---------- I1.11 sadmin can list all teams ----------

    const allTeams = await listTeams(ctx.sadmin);

    assert.ok(
        allTeams.find((t) => t.id === defaultTeamId),
        "sadmin sees default team",
    );
    assert.ok(
        allTeams.find((t) => t.id === secondTeam.id),
        "sadmin sees second team",
    );
}

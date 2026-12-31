// Presentation-side value types mirroring `crate::data::*` `*Val` structs.
// Field names match the JSON serialization (snake_case) exactly.

export interface UserInfoView {
    id: string;
    nickname: string;
    qid: string;
    is_sadmin: boolean;
    avatar_url?: string;
    avatar_thumbnail_url?: string;
    last_active_at: number;
    created_at: number;
    updated_at: number;
}

export interface TeamInfoView {
    id: string;
    name: string;
    description: string;
    avatar_url?: string;
    avatar_thumbnail_url?: string;
    created_at: number;
    updated_at: number;
}

export interface WorksetInfoView {
    id: string;
    team_id: string;
    index: number;
    name: string;
    description: string | null;
    comic_count: number;
    created_at: number;
    updated_at: number;
}

export interface ComicInfoView {
    tags?: string[];
    id: string;
    workset_id: string;
    index: number;
    title: string;
    author: string;
    description: string | null;
    cover_url?: string;
    cover_thumbnail_url?: string;
    chapter_count: number;
    creator_id: string;
    workset: WorksetInfoView | null;
    team: TeamInfoView | null;
    creator: UserInfoView | null;
    last_active_at: number;
    is_archived: boolean;
    archived_at?: number;
    created_at: number;
    updated_at: number;
}

export interface TermbaseInfoView {
    id: string;
    team_id?: string;
    comic_id?: string;
    name: string;
    description?: string;
    term_count: number;
    creator_id: string;
    created_at: number;
    updated_at: number;
}

export interface TermInfoView {
    id: string;
    termbase_id: string;
    source: string;
    targets: string[];
    comment?: string;
    creator_id: string;
    created_at: number;
    updated_at: number;
}

export interface TermPortView {
    source: string;
    targets: string[];
    comment: string | null;
}

export interface ExportTermbaseVal {
    name: string;
    description: string | null;
    terms: TermPortView[];
}

export interface ImportTermInstr extends Record<string, unknown> {
    source: string;
    targets: string[];
    comment: string | null;
}

export interface ImportTermbaseInstr extends Record<string, unknown> {
    name: string;
    description: string | null;
    terms: ImportTermInstr[];
}

export interface AppendTermbaseInstr extends Record<string, unknown> {
    terms: { source: string; targets: string[]; comment?: string | null }[];
}

export interface AppendTermbaseVal {
    added: number;
    updated: number;
    unchanged: number;
}

export interface ImportTermbaseVal {
    id: string;
    created: boolean;
    created_term_count: number;
    merged_term_count: number;
}

export interface ListComicInfosVal {
    comics: ComicInfoView[];
    pinned_chapters: (ChapterInfoView | null)[];
    pinned_chapter_assignments: AssignmentInfoView[][];
}

export interface ChapterInfoView {
    id: string;
    comic_id: string;
    comic: ComicInfoView | null;
    is_pinned: boolean;
    index: number;
    subtitle: string;
    page_source_count: number;
    total_unit_count: number;
    translated_unit_count: number;
    proofread_unit_count: number;
    stages: number;
    creator_id: string;
    creator: UserInfoView | null;
    created_at: number;
    updated_at: number;
}

export type ChapterWorkflowRecordEventView =
    | { kind: "chapter_created" }
    | {
          kind: "chapter_subtitle_updated";
          data: {
              previous_subtitle: string;
              next_subtitle: string;
          };
      }
    | { kind: "chapter_pinned" }
    | { kind: "chapter_unpinned" }
    | {
          kind: "assignment_created";
          data: {
              subject_user_id: string;
              roles: number;
          };
      }
    | {
          kind: "assignment_roles_updated";
          data: {
              subject_user_id: string;
              previous_roles: number;
              next_roles: number;
          };
      }
    | {
          kind: "assignment_deleted";
          data: {
              subject_user_id: string;
              previous_roles: number;
          };
      }
    | {
          kind: "translation_imported";
          data: {
              format: "label_plus" | "poprako";
              imported_page_source_count: number;
              imported_unit_count: number;
          };
      }
    | {
          kind: "translation_exported";
          data: {
              formats: {
                  label_plus: boolean;
                  poprako: boolean;
              };
          };
      }
    | {
          kind: "artwork_exported";
          data: {
              artwork_version: number;
          };
      }
    | {
          kind: "stage_transitioned";
          data: {
              stage: "raw_provide" | "translate" | "proofread" | "typeset_redraw" | "review" | "publish";
              previous_phase: "pending" | "active" | "completed";
              next_phase: "pending" | "active" | "completed";
              origin:
                  | "manual"
                  | "unit_edit"
                  | "translation_import"
                  | "translation_export"
                  | "raw_provide_check"
                  | "artwork_upload";
          };
      };

export interface ChapterWorkflowRecordInfoView {
    id: string;
    chapter_id: string;
    actor_user_id: string | null;
    event: ChapterWorkflowRecordEventView;
    created_at: number;
}

export interface PageSourceInfoView {
    raw_ident: string | null;
    image_version: number | null;
    image_uploaded: boolean;
    id: string;
    chapter_id: string;
    index: number;
    image_url?: string;
    image_optimized_url?: string;
    image_thumbnail_url?: string;
    image_hash?: string;
    ext?: ImageExtension;
    total_unit_count: number;
    translated_unit_count: number;
    proofread_unit_count: number;
    created_at: number;
    updated_at: number;
}

export interface UnitInfoView {
    id: string;
    page_source_id: string;
    is_bubble: boolean;
    is_flagged: boolean;
    is_proofread: boolean;
    x_coord: number;
    y_coord: number;
    typography_note?: string | null;
    translation_note?: string | null;

    translated_text: string | null;
    last_translator_id: string | null;
    proofread_text: string | null;
    last_proofreader_id: string | null;
    created_at: number;
    updated_at: number;
}

export type UnitTextPart = "translated_text" | "proofread_text";

export interface UnitTextTransformInput {
    origin: string;
    target: string;
}

export interface UnitTransformInput {
    unit_id: string;
    transforms: UnitTextTransformInput[];
}

export interface MemberInfoView {
    tags?: string[];
    id: string;
    user_id: string;
    nickname: string;
    last_active_at: number;
    team_id: string;
    user: UserInfoView | null;
    team: TeamInfoView | null;
    roles: number;
    working_state?: "idle" | "busy";
}

export interface MemberParticipationInfoView {
    assignment_id: string;
    chapter_id: string;
    chapter_index: number;
    chapter_subtitle: string;
    comic_id: string;
    comic_title: string;
    roles: Array<{
        role: number;
        assigned_at: number;
        completed_at: number | null;
    }>;
}

export interface MemberInvitationInfoView {
    id: string;
    team_id: string;
    invitor_id: string;
    invitor: UserInfoView | null;
    invitee_qid: string;
    code: string;
    is_pending: boolean;
    roles: number;
}

export interface AssignmentInfoView {
    id: string;
    chapter_id: string;
    user_id: string;
    roles: number;
    user: UserInfoView | null;
    chapter: ChapterInfoView | null;
}

export interface AssignmentInvitationInfoView {
    id: string;
    chapter_id: string;
    inviter_id: string;
    invitee_qid: string;
    code: string;
    is_pending: boolean;
    roles: number;
    created_at: number;
    updated_at: number;
}

export interface AnnouncementInfoView {
    id: string;
    team_id: string;
    user_id: string;
    title: string;
    content: string;
    user: UserInfoView | null;
    created_at: number;
}

export interface CommentInfoView {
    id: string;
    team_id: string;
    user_id: string;
    content: string;
    user: UserInfoView | null;
    created_at: number;
}

export interface SystemMailInfoView {
    id: string;
    title: string;
    content: string;
    is_read: boolean;
    created_at: number;
}

// Create/result payloads.

export interface IdVal {
    id: string;
}

export interface CodeVal extends IdVal {
    code: string;
}

export interface CreateComicVal extends IdVal {
    chapter_id: string;
}

export interface ArchiveComicVal {
    archived_id: string;
}

export type ImageExtension = "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "avif" | "bmp" | "tif" | "tiff";

export interface PageSourceImageInput {
    raw_ident?: string | null;
    page_source_id?: string | null;
    image_hash: string;
    new_byte_len?: number;
    ext: ImageExtension;
}

export interface UploadHeader {
    name: string;
    value: string;
}

export function uploadHeaders(headers: UploadHeader[]): Record<string, string> {
    return Object.fromEntries(headers.map((header) => [header.name, header.value]));
}

export interface UploadSlotVal {
    put_url: string;
    image_version: number;
    headers: UploadHeader[];
}

export interface ReservedPageSourceVal {
    image_version: number;
    page_source_id: string;
    index: number;
    image_hash: string;
    ext: ImageExtension;
    slot: UploadSlotVal | null;
}

export interface ReserveChapterPageSourcesVal {
    pages: ReservedPageSourceVal[];
}

export interface ReserveImageVal {
    slot: UploadSlotVal | null;
}

export interface ListPageSourceUnitInfosVal {
    unit_infos: UnitInfoView[];
    total_unit_count: number;
    translated_unit_count: number;
    proofread_unit_count: number;
}

export interface PageSourceUnitDiffStatsVal {
    page_source_id: string;
    index: number;
    translated_unit_count: number;
    editted_unit_count: number;
    proofreader_append_unit_count: number;
}

export interface LoginVal {
    user_id: string;
    token: string;
}

// PopRaKo JSON export/import shape (unenveloped). Field names mirror
// `ChapterTranslationPortView`, `PageSourceTranslationPortView`, and
// `UnitTranslationPortView` in the Rust data view modules.
export interface UnitTranslationPortView {
    unit_id: string;
    unit_index: number;

    page_id: string;
    page_index: number;

    x_coord: number;
    y_coord: number;

    is_bubble: boolean;
    is_flagged: boolean;

    typography_note?: string | null;
    translation_note?: string | null;

    translated_text: string | null;
    translator_id: string | null;

    is_proofread: boolean;

    proofread_text: string | null;
    proofreader_id: string | null;
}

export interface PageSourceTranslationPortView {
    page_id: string;
    page_index: number;

    units: UnitTranslationPortView[];
}

export interface ChapterTranslationPortView {
    chapter_id: string;
    chapter_index: number;
    chapter_subtitle: string | null;

    comic_id: string;
    comic_title: string;

    pages: PageSourceTranslationPortView[];
}

export interface ExportChapterTranslationsVal {
    label_plus: string | null;
    poprako: ChapterTranslationPortView | null;
    raw_idents: ChapterPageSourceRawIdentVal[] | null;
}

export interface ChapterPageSourceRawIdentVal {
    page_source_id: string;
    raw_ident: string;
}

export interface SavePageSourceUnitEditsVal {
    created_unit_ids: { local_id: string; unit_id: string }[];
}

export interface PageSourceUnitFlaggedStatsVal {
    page_source_id: string;
    index: number;
    flagged_unit_count: number;
}

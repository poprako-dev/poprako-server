error-internal = Internal server error
error-unavailable = Service temporarily unavailable

error-already-exists = Resource already exists
error-concurrent-conflict = The resource changed concurrently; retry the request

error-assignment-already-exists = Assignment already exists

error-user-not-found = User not found
error-no-pending-invitation = No pending invitation
error-invitation-not-found = Invitation record not found
error-invalid-invitation-code = Invalid invitation code
error-unauthorized = Invalid authorization info, please try logging in again
error-forbidden = You do not have perm to perform this operation
error-stale-avatar-upload = Avatar upload version is stale
error-stale-cover-upload = Cover upload version is stale
error-stale-page-image-upload = Source page image upload version is stale
error-team-not-found = Team not found
error-team-or-user-required = Either team_id or user_id must be provided
error-chapter-or-user-required = Either chapter_id or owner_id must be provided
error-pinned-chapter-with-required = with=pinned_chapter_assignment requires with=pinned_chapter
error-workset-not-found = Workset not found
error-member-not-found = Member not found
error-team-member-required = You are not a member of this team
error-team-admin-required = You are not an admin of this team
error-sadmin-required = Only super admins can perform this operation
error-already-team-member = You are already a member of this team
error-system-mail-not-found = System mail not found
error-announcement-not-found = Announcement not found
error-wrong-credentials = User does not exist or password is incorrect
error-invalid-role = role must be a single role value
error-chapter-not-found = Chapter not found
error-assignment-not-found = Assignment not found
error-page-not-found = Source page not found
error-invalid-workflow-transition = Invalid workflow transition
error-invalid-stage = Invalid workflow stage value
error-invalid-stage-phase = Invalid workflow stage phase
error-chapter-workflow-role-required = Required chapter workflow role is missing
error-chapter-no-role-holder = No one on the chapter holds the required workflow role
error-chapter-translator-or-proofreader-required = Chapter translator or proofreader assignment is required
error-chapter-role-not-assignable = Chapter role is not assignable
error-invalid-page-count = Source page count must be between {$min_count} and {$max_count}
error-page-reserve-role-required = Raw provider or reviewer role is required to reserve pages
error-page-upload-role-required = Raw provider or reviewer role is required to confirm source page uploads
error-invalid-unit-oper = Invalid unit operation
error-invalid-unit-edit-count = Unit edit count must be between {$min_count} and {$max_count}
error-invalid-unit-transform-count = Unit transform count must be between {$min_count} and {$max_count}
error-invalid-chapter-import-content = Invalid chapter import content
error-chapter-import-page-count = A chapter import can contain at most {$limit} pages
error-chapter-import-unit-count = An imported page can contain at most {$limit} Units
error-chapter-import-page-count-mismatch = Imported page count does not match chapter page count
error-chapter-import-both-label-plus = LabelPlus import can target only translation or proofread
error-chapter-port-export-perm-required = Only team members or chapter assignees can export chapter translations
error-chapter-port-import-perm-required = Translator or proofreader assignment is required to import chapter translations
error-chapter-port-import-target-perm-required = The selected import text fields require their matching chapter roles
error-unit-list-perm-required = Only team members or chapter assignees can view units
error-unit-edit-perm-required = Translator or proofreader role is required to edit units
error-unit-transform-perm-required = The selected Unit text field requires its matching chapter role
error-unit-search-phrase-required = Unit search phrase cannot be empty
error-unit-search-too-many-matches = A Unit search can return at most {$match_limit} matches
error-invalid-unit-transform = Invalid Unit transform
error-unit-duplicate = Unit already exists
error-invalid-termbase-scope = Exactly one of team_id or comic_id is required
error-termbase-name-required = Termbase name is required
error-team-translator-or-proofreader-required = Team translator or proofreader role is required
error-termbase-not-found = Termbase not found
error-term-not-found = Term not found
error-term-source-required = Term source is required
error-term-targets-required = At least one term target is required
error-term-target-required = Term targets cannot be empty
error-term-target-duplicate = Term targets cannot contain duplicates
error-invalid-term-count = Term count cannot be negative
error-termbase-term-limit = A terminology base can contain at most {$term_limit} terms
error-image-extension-mismatch = The image extension does not match the existing image content
error-term-source-duplicate = Imported term sources must be distinct
error-not-found = Record not found
error-comic-not-found = Comic not found
error-avatar-version-mismatch = Avatar image version does not match
error-cover-version-mismatch = Cover image version does not match
error-duplicate-tag = Tags must be unique
error-duplicate-page-id = Source page manifest contains a duplicate explicit page id
error-invalid-image-byte-length = Image length must be between {$min_bytes} byte and {$max_mib} MiB
error-chapter-published-frozen = Published chapters cannot be modified
error-invalid-comic-archive-month-count = Select between {$min_count} and {$max_count} archive months
error-invalid-comic-archive-month = Archive month must use YYYY-MM format
error-duplicate-comic-archive-month = Archive months must be distinct
error-comic-archive-incomplete = Every chapter must be published before archiving
error-comic-archived = Archived comics cannot be modified

chapter-default-subtitle = Ch. { $number }

mail-invitation-used-title = Your Invitation Code Has Been Used
mail-invitation-used-body = Your invitation code has been used. "{$invitee_qid}" has joined the team "{$team_name}"

mail-workflow-upload = upload
mail-workflow-translate = translation
mail-workflow-proofread = proofread
mail-workflow-typeset = typesetting
mail-workflow-review = review
mail-workflow-publish = publish
mail-chapter-progress-title = Your assigned comic "{ $comic_title }" chapter #{ $chapter_index } has a progress update
mail-chapter-progress-body = "{ $team_name }" - "{ $workset_name }" comic #{ $comic_index } "{ $comic_title }" chapter #{ $chapter_index } "{ $workflow }" is complete.
mail-comic-archive-purged-title = Comic archives purged
mail-comic-archive-purged-body = Expired comic archives were purged by the retention policy

error-invalid-artwork-upload = Artwork size or file extension is invalid.
error-invalid-page-raw-ident = Original page filename must be nonblank and contain no control characters or path separators.
error-artwork-upload-role-required = A chapter typesetter or redrawer assignment, or owning-team administrator role, is required.
error-stale-artwork-upload = The artwork upload version is missing or stale.
error-artwork-unavailable = No artwork is currently available for this chapter.

error-issue-reviewer-required = Only an assigned chapter reviewer may import review issues.
error-issue-input = Issue categories and supplied layer names must not be blank.
error-issue-rect = The issue rectangle must be finite, positive, and contained within the page.

error-page-artwork-not-found = Composite page not found.
error-page-artwork-target = Composite page identities must be distinct and belong to this chapter.
error-page-artwork-write-role-required = A typesetter, redrawer, reviewer assignment or team administration is required.
error-stale-page-artwork-upload = The composite upload generation is no longer current.

error-review-changed = The page or review changed. Reload before retrying.
error-review-category-name = Category names must be nonblank, unique, and must not change defaults.
error-review-save-reused = This save ID was already used for different contents.

error-text-limit = Each text field may contain at most 4096 UTF-8 bytes
error-tag-limit = Supply at most 16 tags of up to 64 UTF-8 bytes each
error-target-limit = A term may have at most 16 translations
error-page-issue-limit = A page may have at most 100 issues

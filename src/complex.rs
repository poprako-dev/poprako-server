// Shared utility helpers for complex-layer operations.
mod util;

// Repository-driven permission checks and cascade orchestration belong in
// use cases; this layer evaluates the domain data supplied by its callers.

/// Announcement business rules and perm checks.
pub mod announcement;
/// Assignment management business rules and perm checks.
pub mod assignment;
/// Chapter lifecycle business rules and perm checks.
pub mod chapter;
/// Chapter port (import/export) business rules and perm checks.
pub mod chapter_port;
/// Comic lifecycle business rules and perm checks.
pub mod comic;
/// Immutable comic archive payload construction.
pub mod comic_archive;
/// Comment business rules and perm checks.
pub mod comment;
/// Image handling business rules and signed URL generation.
pub mod image;
/// Current chapter review issues.
pub mod issue;
/// Versioned review editing.
pub mod issue_edit;
/// Member business rules and perm checks.
pub mod member;
/// Member invitation business rules and perm checks.
pub mod member_invitation;
/// Composite artwork pages.
pub mod page_artwork;
/// source page business rules and perm checks.
pub mod page_source;
/// System mail business rules and perm checks.
pub mod system_mail;
/// Shared member and comic tag rules.
pub mod tag;
/// Team business rules and perm checks.
pub mod team;
/// Terminology-entry construction and validation rules.
pub mod term;
/// Termbase perm checks and cascade rules.
pub mod termbase;
/// Unit ordering, mutation, and perm rules.
pub mod unit;
/// Immutable Unit save receipt rules.
pub mod unit_save;
/// User business rules and perm checks.
pub mod user;
/// Workset lifecycle business rules and perm checks.
pub mod workset;

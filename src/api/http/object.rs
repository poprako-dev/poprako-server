//! HTTP wire objects for request bodies and response payloads.

/// Wire objects for the `announcement` domain.
pub mod announcement;
/// Wire objects for the `assignment` domain.
pub mod assignment;
/// Wire objects for the `assignment_invitation` domain.
pub mod assignment_invitation;
/// Wire objects for the `auth` domain.
pub mod auth;
/// Wire objects for the `chapter` domain.
pub mod chapter;
/// Wire objects for the `chapter_port` domain.
pub mod chapter_port;
/// Wire objects for the `chapter_workflow_record` domain.
pub mod chapter_workflow_record;
/// Wire objects for the `comic` domain.
pub mod comic;
/// Wire objects for the `comic_archive` domain.
pub mod comic_archive;
/// Wire objects for the `comic_list` domain.
pub mod comic_list;
/// Wire objects for the `comment` domain.
pub mod comment;
/// Bounded batch decoding for HTTP requests.
pub mod decoded_batch;
/// Wire objects for the `issue` domain.
pub mod issue;
/// Wire objects for the `issue_edit` domain.
pub mod issue_edit;
/// Wire objects for the `member` domain.
pub mod member;
/// Wire objects for the `member_invitation` domain.
pub mod member_invitation;
/// Wire objects for the `page_artwork` domain.
pub mod page_artwork;
/// Wire objects for the `page_source` domain.
pub mod page_source;
/// Wire objects for the `page_source_port` domain.
pub mod page_source_port;
/// Wire objects for shared pagination parameters.
pub mod pagination;
/// Wire objects for the `system_mail` domain.
pub mod system_mail;
/// Wire objects for the `team` domain.
pub mod team;
/// Wire objects for the `term` domain.
pub mod term;
/// Wire objects for the `termbase` domain.
pub mod termbase;
/// Wire objects for the `termbase_port` domain.
pub mod termbase_port;
/// Wire objects for the `unit` domain.
pub mod unit;
/// Wire objects for the `unit_port` domain.
pub mod unit_port;
/// Wire objects for the `upload` domain.
pub mod upload;
/// Wire objects for the `user` domain.
pub mod user;
/// Wire objects for the `workset` domain.
pub mod workset;

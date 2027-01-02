//! Business limits apply to individual UTF-8 values and ordered collections.
use poprako_util::container::bounded_string::BoundedString;
use poprako_util::i18n::trl;

use crate::result::{BaseError, BaseRest, ExpectedVariant};

/// Maximum UTF-8 bytes in one user-authored text field.
pub const TEXT_BYTES: usize = 4 * 1024;

/// Maximum UTF-8 bytes per tag.
pub const TAG_BYTES: usize = 64;

/// Maximum tags per comic or member.
pub const TAG_COUNT: usize = 16;

/// Maximum distinct translations of a term, including merged values.
pub const TERM_TARGET_COUNT: usize = 16;

/// Maximum annotations on one composite page.
pub const PAGE_ISSUE_COUNT: usize = 100;

/// Reject oversized text before trimming or other normalization.
pub fn ensure_text_bounded<'a, I>(fields: I) -> BaseRest<()>
where
    I: IntoIterator<Item = Option<&'a str>>,
{
    //
    if fields
        .into_iter()
        .flatten()
        .any(|text| !BoundedString::<TEXT_BYTES>::fits(text))
    {
        return Err(exceeded("error-text-limit"));
    }

    accept!(())
}

/// Build a localized argument error without logging submitted text.
pub fn exceeded(key: &str) -> BaseError {
    //
    expected_error! {
        ExpectedVariant::Args,
        message: trl(key);
        key,
        "content limit exceeded",
    }
}

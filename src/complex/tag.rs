//! Validation shared by ordered member and comic tag collections.
use std::collections::HashSet;

use poprako_util::container::bounded_string::BoundedString;
use poprako_util::i18n::trl;

use crate::result::{BaseRest, ExpectedVariant};
use crate::value::content_limit;

/// Reject exact duplicates without normalizing or reordering the input.
pub fn ensure_unique(tags: &[String]) -> BaseRest<()> {
    //
    if tags.len() > content_limit::TAG_COUNT
        || tags.iter().any(|tag| {
            !BoundedString::<{ content_limit::TAG_BYTES }>::fits(tag)
        })
    {
        return Err(content_limit::exceeded("error-tag-limit"));
    }

    let mut seen = HashSet::with_capacity(tags.len());

    for tag in tags {
        //
        if !seen.insert(tag.as_str()) {
            //
            return Err(expected_error! {
                ExpectedVariant::Args,
                message: trl("error-duplicate-tag");
                "duplicate tag",
            });
        }
    }

    accept!(())
}

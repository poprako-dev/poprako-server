//! Validation shared by ordered member and comic tag collections.
use std::collections::HashSet;

use poprako_util::i18n::trl;

use crate::result::{BaseRest, ExpectedVariant};

/// Reject exact duplicates without normalizing or reordering the input.
pub fn ensure_unique(tags: &[String]) -> BaseRest<()> {
    //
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

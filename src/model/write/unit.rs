use poprako_util::container::bounded_string::BoundedString;
use poprako_util::container::bounded_vector::BoundedVector;

use crate::model::shared::unit::{UnitCoord, UnitRevision, UnitTranslation};
use crate::util::Patch;
use crate::value::content_limit::TEXT_BYTES;
use crate::value::unit::MAX_UNIT_LITERAL_COUNT;

/// One literal text transform applied against an original Unit field value.
#[derive(Clone, PartialEq, Eq)]
pub struct UnitTextTransform {
    /// Literal text selected in the original value.
    pub origin: BoundedString<TEXT_BYTES>,
    /// Literal text inserted in place of each match.
    pub target: BoundedString<TEXT_BYTES>,
}

/// Text transforms requested for one permanent Unit.
#[derive(Clone, PartialEq, Eq)]
pub struct UnitTransform {
    /// Permanent target Unit ID.
    pub unit_id: String,
    /// Literal transforms evaluated against the same original text.
    pub transforms: BoundedVector<UnitTextTransform, MAX_UNIT_LITERAL_COUNT>,
}

/// One normalized Unit mutation.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum UnitEdit {
    /// Creates one Unit with complete structural fields.
    Create {
        /// Permanent Unit ID.
        id: String,
        /// Unit before which this Unit is inserted, or the tail.
        next_id: Option<String>,

        /// Whether this Unit identifies a speech bubble.
        is_bubble: bool,
        /// Whether this Unit is flagged for later review.
        is_flagged: bool,
        /// Initial page-relative coordinate.
        coord: UnitCoord,

        /// Initial text annotation delivered to typesetters.
        typography_note: Option<String>,
        /// Initial communication between translators and proofreaders.
        translation_note: Option<String>,

        /// Optional initial translation.
        translation: Option<UnitTranslation>,
        /// Optional initial revision.
        revision: Option<UnitRevision>,
    },

    /// Restores or patches one persisted Unit.
    Save {
        /// Permanent target Unit ID.
        id: String,
        /// Three-state successor pointer patch.
        next_id: Patch<String>,

        /// Optional updated speech-bubble flag.
        is_bubble: Option<bool>,
        /// Optional review flag replacement.
        is_flagged: Option<bool>,
        /// Optional updated coordinate.
        coord: Option<UnitCoord>,

        /// Three-state typesetting annotation patch.
        typography_note: Patch<String>,
        /// Three-state translator and proofreader communication patch.
        translation_note: Patch<String>,

        /// Three-state translation patch.
        translation: Patch<UnitTranslation>,
        /// Three-state revision patch.
        revision: Patch<UnitRevision>,
    },

    /// Hide one persisted Unit while retaining its chain node and content.
    Delete {
        /// Permanent target Unit ID.
        id: String,
    },
}

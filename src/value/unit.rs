use serde::Deserialize;

#[cfg(feature = "swagger")]
use utoipa::ToSchema;

/// Maximum simultaneous literal replacements per Unit.
pub const MAX_UNIT_LITERAL_COUNT: usize = 20;

/// Maximum number of Unit edits accepted in one request.
pub const MAX_UNIT_EDIT_COUNT: usize = 100;

/// Maximum number of Unit transforms accepted in one request.
pub const MAX_UNIT_TRANSFORM_COUNT: usize = 100;

/// Maximum number of visible Units allowed on one page.
pub const MAX_PAGE_UNIT_COUNT: usize = 100;

/// Maximum number of Unit search matches returned by one request.
pub const MAX_UNIT_SEARCH_MATCH_COUNT: usize = 100;

/// Text field selected by a Unit search or transform request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "swagger", derive(ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum UnitTextPart {
    /// Current translated text.
    TranslatedText,

    /// Current proofread text.
    ProofreadText,
}

/// Content-field perms derived from the current assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitEditPerm {
    /// Whether translation content may be changed.
    pub can_translate: bool,
    /// Whether revision content may be changed.
    pub can_proofread: bool,
}

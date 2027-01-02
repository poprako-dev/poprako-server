//! Instr DTOs for the unit domain.
//! Data transfer objects for page Unit use cases.
//!
//! Types in this module describe how client-supplied edit payloads are
//! represented and how persisted Unit rows are projected back into API-facing
//! response types.
use std::collections::{HashMap, HashSet};

use poprako_util::container::bounded_vector::BoundedVector;
use poprako_util::i18n::{trl, trl_kv};

use crate::model::shared::unit::{UnitCoord, UnitRevision, UnitTranslation};
use crate::model::write::unit::{UnitEdit, UnitTextTransform, UnitTransform};
use crate::result::{BaseError, BaseRest, ExpectedVariant};
use crate::util::Patch;
use crate::value::content_limit;
use crate::value::unit::{
    MAX_UNIT_EDIT_COUNT, MAX_UNIT_LITERAL_COUNT, MAX_UNIT_TRANSFORM_COUNT,
    UnitTextPart,
};

/// Input parameters for listing visible Units under one source page.
#[derive(Debug)]
pub struct ListPageSourceUnitInfosInstr {
    /// source page whose visible Units are listed.
    pub page_source_id: String,
}

/// Input parameters for searching visible Units under one Chapter.
#[derive(Debug)]
pub struct SearchChapterUnitInfosInstr {
    /// Chapter whose visible Units are searched.
    pub chapter_id: String,
    /// Unit text field selected for matching.
    pub part: UnitTextPart,
    /// Literal substring to search after normalization.
    pub phrase: String,
}

/// Input parameters for saving a batch of Unit edits.
pub struct SavePageSourceUnitEditsInstr {
    /// Client-generated identity of this immutable save batch.
    pub save_id: String,

    /// source page whose Units are being edited.
    pub page_source_id: String,

    /// Ordered batch of Unit edits.
    pub edits: Vec<UnitEditInstr>,
}

/// One literal text transform supplied by the client.
pub struct UnitTextTransformInstr {
    /// Literal text selected in the original value.
    pub origin: String,
    /// Literal text inserted for each selected match.
    pub target: String,
}

impl UnitTextTransformInstr {
    // Validate and convert one transport transform into its write model.
    fn into_model(self) -> BaseRest<UnitTextTransform> {
        //
        if self.origin.is_empty() {
            return Err(invalid_unit_transform("empty_origin"));
        }

        accept!(UnitTextTransform {
            origin: self
                .origin
                .try_into()
                .map_err(|_| content_limit::exceeded("error-text-limit"))?,
            target: self
                .target
                .try_into()
                .map_err(|_| content_limit::exceeded("error-text-limit"))?,
        })
    }
}

/// Text transforms supplied for one permanent Unit.
pub struct UnitTransformInstr {
    /// Permanent target Unit ID.
    pub unit_id: String,
    /// Literal transforms evaluated against the same original text.
    pub transforms: Vec<UnitTextTransformInstr>,
}

impl UnitTransformInstr {
    // Validate and convert one Unit transform request into its write model.
    fn into_model(self) -> BaseRest<UnitTransform> {
        //
        if self.unit_id.is_empty() {
            return Err(invalid_unit_transform("empty_unit_id"));
        }

        if !(1..=MAX_UNIT_LITERAL_COUNT).contains(&self.transforms.len()) {
            return Err(invalid_unit_transform("transform_count"));
        }

        let mut origins = HashSet::with_capacity(self.transforms.len());

        for transform in &self.transforms {
            //
            if !origins.insert(transform.origin.as_str()) {
                return Err(invalid_unit_transform("duplicate_origin"));
            }
        }

        let transforms = self
            .transforms
            .into_iter()
            .map(UnitTextTransformInstr::into_model)
            .collect::<BaseRest<Vec<_>>>()?;

        accept!(UnitTransform {
            unit_id: self.unit_id,
            transforms: transforms
                .try_into()
                .map_err(|_| invalid_unit_transform("transform_count"))?,
        })
    }
}

/// Input parameters for transforming selected Units under one Chapter.
pub struct TransformChapterUnitsInstr {
    /// Unit text field selected for transformation.
    pub part: UnitTextPart,
    /// Selected Units and their literal transforms.
    pub units: Vec<UnitTransformInstr>,
}

/// Converts transport Unit transforms into validated write models.
pub fn into_unit_transforms(
    units: Vec<UnitTransformInstr>,
) -> BaseRest<BoundedVector<UnitTransform, MAX_UNIT_TRANSFORM_COUNT>> {
    //
    if !(1..=MAX_UNIT_TRANSFORM_COUNT).contains(&units.len()) {
        //
        let args = HashMap::from([
            ("min_count".into(), 1_usize.into()),
            ("max_count".into(), MAX_UNIT_TRANSFORM_COUNT.into()),
        ]);

        return Err(expected_error! {
            ExpectedVariant::Args,
            message: trl_kv("error-invalid-unit-transform-count", &args);
            unit_count = units.len(),
            max_unit_count = MAX_UNIT_TRANSFORM_COUNT,
            "Unit transform count is invalid",
        });
    }

    let mut unit_ids = HashSet::with_capacity(units.len());

    for unit in &units {
        //
        if !unit_ids.insert(unit.unit_id.as_str()) {
            return Err(invalid_unit_transform("duplicate_unit_id"));
        }
    }

    units
        .into_iter()
        .map(UnitTransformInstr::into_model)
        .collect::<BaseRest<Vec<_>>>()?
        .try_into()
        .map_err(|_| invalid_unit_transform("unit_count"))
}

/// One transport-facing Unit edit.
pub enum UnitEditInstr {
    /// Creates one Unit with a request-local ID.
    Create {
        /// Request-local ID used for references within this batch.
        local_id: String,

        /// Unit before which the new Unit is inserted, or the tail when null.
        next_id: Option<String>,

        /// Whether the Unit identifies a speech bubble.
        is_bubble: bool,
        /// Initial review flag; omitted values are false and excluded from save digests.
        is_flagged: bool,
        /// Initial page-relative coordinate.
        coord: UnitCoordInstr,

        /// Initial text annotation delivered to typesetters.
        typography_note: Option<String>,
        /// Initial communication between translators and proofreaders.
        translation_note: Option<String>,

        /// Optional initial translation assignment.
        translation: Option<UnitTranslationInstr>,
        /// Optional initial revision assignment.
        revision: Option<UnitRevisionInstr>,
    },

    /// Patches or restores one permanent Unit.
    Patch {
        /// Permanent target Unit ID.
        id: String,

        /// Three-state linked-list successor patch.
        next_id: Patch<String>,

        /// Optional speech-bubble flag replacement.
        is_bubble: Option<bool>,
        /// Optional review flag replacement; null leaves it unchanged.
        is_flagged: Option<bool>,
        /// Optional coordinate replacement.
        coord: Option<UnitCoordInstr>,

        /// Three-state typesetting annotation patch.
        typography_note: Patch<String>,
        /// Three-state translator and proofreader communication patch.
        translation_note: Patch<String>,

        /// Three-state translation patch.
        translation: Patch<UnitTranslationInstr>,
        /// Three-state revision patch.
        revision: Patch<UnitRevisionInstr>,
    },

    /// Soft-deletes one permanent Unit.
    Delete {
        /// Permanent target Unit ID.
        id: String,
    },
}

/// source page-relative Unit coordinates.
pub struct UnitCoordInstr {
    /// Horizontal page-relative coordinate.
    pub x_coord: f64,
    /// Vertical page-relative coordinate.
    pub y_coord: f64,
}

impl From<UnitCoordInstr> for UnitCoord {
    // Convert API coordinate value into domain coordinate.
    fn from(value: UnitCoordInstr) -> Self {
        Self {
            x_coord: value.x_coord,
            y_coord: value.y_coord,
        }
    }
}

/// Translation assignment accepted from the client.
pub struct UnitTranslationInstr {
    /// Replacement translated text.
    pub translated_text: String,
}

/// Revision assignment accepted from the client.
pub struct UnitRevisionInstr {
    /// Replacement approval state.
    pub is_proofread: bool,

    /// Replacement proofread text.
    pub proofread_text: Option<String>,
}

impl UnitEditInstr {
    // Convert one transport edit operation into a repository edit command.
    fn into_model(
        self,
        user_id: &str,
        local_id_map: &HashMap<String, String>,
    ) -> BaseRest<UnitEdit> {
        //
        match self {
            //
            Self::Create {
                local_id,
                next_id,
                is_bubble,
                is_flagged,
                coord,
                typography_note,
                translation_note,
                translation,
                revision,
            } => {
                //
                content_limit::ensure_text_bounded([
                    typography_note.as_deref(),
                    translation_note.as_deref(),
                    translation
                        .as_ref()
                        .map(|item| item.translated_text.as_str()),
                    revision
                        .as_ref()
                        .and_then(|item| item.proofread_text.as_deref()),
                ])?;

                let id = resolve_id(local_id, local_id_map)?;

                let next_id = next_id
                    .map(|next_id| resolve_id(next_id, local_id_map))
                    .transpose()?;

                let translation = translation.map(|value| UnitTranslation {
                    translated_text: value.translated_text,
                    last_translator_id: user_id.to_string(),
                });

                let revision = revision.map(|value| UnitRevision {
                    is_proofread: value.is_proofread,
                    proofread_text: value.proofread_text,
                    last_proofreader_id: user_id.to_string(),
                });

                accept!(UnitEdit::Create {
                    id,
                    next_id,
                    is_bubble,
                    is_flagged,
                    coord: coord.into(),
                    typography_note,
                    translation_note,
                    translation,
                    revision,
                })
            }

            Self::Patch {
                id,
                next_id,
                is_bubble,
                is_flagged,
                coord,
                typography_note,
                translation_note,
                translation,
                revision,
            } => {
                //
                content_limit::ensure_text_bounded([
                    assigned(&typography_note).map(String::as_str),
                    assigned(&translation_note).map(String::as_str),
                    assigned(&translation)
                        .map(|item| item.translated_text.as_str()),
                    assigned(&revision)
                        .and_then(|item| item.proofread_text.as_deref()),
                ])?;

                let id = resolve_id(id, local_id_map)?;

                let next_id = resolve_patch_id(next_id, local_id_map)?;

                accept!(UnitEdit::Save {
                    id,
                    next_id,
                    is_bubble,
                    is_flagged,
                    coord: coord.map(UnitCoord::from),
                    typography_note,
                    translation_note,
                    translation: translation.map(|value| UnitTranslation {
                        translated_text: value.translated_text,
                        last_translator_id: user_id.to_string(),
                    }),
                    revision: revision.map(|value| UnitRevision {
                        is_proofread: value.is_proofread,
                        proofread_text: value.proofread_text,
                        last_proofreader_id: user_id.to_string(),
                    }),
                })
            }

            Self::Delete { id } => accept!(UnitEdit::Delete {
                id: resolve_id(id, local_id_map)?,
            }),
        }
    }
}

/// Converts transport edits into domain Saves and Deletes.
///
/// The returned list preserves input order and maps request-local references.
pub fn into_unit_edits<F>(
    edits: Vec<UnitEditInstr>,
    user_id: &str,
    mut gen_id: F,
) -> BaseRest<Vec<UnitEdit>>
where
    F: FnMut(&str) -> String,
{
    let count = edits.len();

    let edits = BoundedVector::<_, MAX_UNIT_EDIT_COUNT>::try_from(edits)
        .map_err(|_| {
            //
            let args = HashMap::from([
                ("min_count".into(), 1_usize.into()),
                ("max_count".into(), MAX_UNIT_EDIT_COUNT.into()),
            ]);

            expected_error! {
                ExpectedVariant::Args,
                message: trl_kv("error-invalid-unit-edit-count", &args);
                edit_count = count,
                "unit edit count is invalid",
            }
        })?;

    let mut local_id_map = HashMap::new();

    for edit in &edits {
        //
        let UnitEditInstr::Create { local_id, .. } = edit else {
            continue;
        };

        validate_id(local_id)?;

        let unit_id = gen_id(local_id);

        if local_id_map.insert(local_id.clone(), unit_id).is_some() {
            //
            return Err(expected_error! {
                ExpectedVariant::Args,
                message: trl("error-invalid-unit-oper");
                local_id = %local_id,
                "duplicate unit edit local id",
            });
        }
    }

    let edits = edits
        .into_iter()
        .map(|edit| edit.into_model(user_id, &local_id_map))
        .collect::<BaseRest<Vec<_>>>()?;

    accept!(edits)
}

// Build the client-visible error for an invalid Unit transform request.
fn invalid_unit_transform(reason: &'static str) -> BaseError {
    //
    expected_error! {
        ExpectedVariant::Args,
        message: trl("error-invalid-unit-transform");
        reason,
        "invalid unit transform",
    }
}

// Validate a unit edit local reference id is non-empty.
fn validate_id(id: &str) -> BaseRest<()> {
    //
    if id.is_empty() {
        //
        return Err(expected_error! {
            ExpectedVariant::Args,
            message: trl("error-invalid-unit-oper");
            local_or_unit_id = %id,
            "empty unit edit id",
        });
    }

    accept!(())
}

// Resolve a local reference id or return it as-is if it is already a real id.
fn resolve_id(
    id: String,
    local_id_map: &HashMap<String, String>,
) -> BaseRest<String> {
    //
    validate_id(&id)?;

    local_id_map
        .get(&id)
        .map_or_else(|| accept!(id), |resolved_id| accept!(resolved_id.clone()))
}

// Resolve a patch id, handling Clear, Assign, and Skip variants.
fn resolve_patch_id(
    value: Patch<String>,
    local_id_map: &HashMap<String, String>,
) -> BaseRest<Patch<String>> {
    //
    match value {
        //
        Patch::Clear => accept!(Patch::Clear),

        Patch::Assign { value: id } => accept!(Patch::Assign {
            value: resolve_id(id, local_id_map)?,
        }),

        Patch::Skip => accept!(Patch::Skip),
    }
}

// Borrow only explicit assignments when checking text limits.
const fn assigned<T>(patch: &Patch<T>) -> Option<&T> {
    //
    match patch {
        //
        Patch::Assign { value } => Some(value),

        Patch::Skip | Patch::Clear => None,
    }
}

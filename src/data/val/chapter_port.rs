//! Val DTOs for the chapter port domain.
//! Data transfer objects for chapter import/export port use cases.
use crate::data::view::chapter_port::{
    ChapterArtworkUploadSlotView, ChapterTranslationPortView,
};
use crate::value::artwork::ArtworkHash;

/// Translation documents generated together by one chapter export.
pub struct ExportChapterTranslationsVal {
    /// `LabelPlus` text, absent when that format was not selected.
    pub label_plus: Option<String>,
    /// Native `PopRaKo` document, absent when that format was not selected.
    pub poprako: Option<ChapterTranslationPortView>,
    /// source page-to-original-filename mappings, absent unless requested.
    pub raw_idents: Option<Vec<ChapterPageSourceRawIdentVal>>,
}

/// One exported source page's original filename mapping.
pub struct ChapterPageSourceRawIdentVal {
    /// Stable source page identifier.
    pub page_source_id: String,
    /// Complete original image filename.
    pub raw_ident: String,
}

/// Summary returned after importing chapter translations.
pub struct ImportChapterTranslationVal {
    /// Number of pages whose visible Unit content changed.
    pub imported_page_source_count: usize,
    /// Number of Units created from the imported source.
    pub imported_unit_count: usize,
}

/// Chapter artwork allocation result, including the version on a deduplication hit.
pub struct AllocChapterArtworkVal {
    /// Current artwork generation to confirm.
    pub artwork_ver: u32,
    /// Absent when the requested content is already available.
    pub slot: Option<ChapterArtworkUploadSlotView>,
}

/// Current available artwork and its direct object-storage download address.
pub struct ExportChapterArtworkVal {
    /// Current available object generation.
    pub artwork_ver: u32,
    /// Canonical Base64 SHA-256 identity supplied by the uploader.
    pub artwork_hash: ArtworkHash,
    /// Complete artwork archive suffix, always `tar.zst`.
    pub ext: String,
    /// Original object URL; file bytes never pass through the API server.
    pub download_url: String,
}

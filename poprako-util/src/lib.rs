// Shared error for bounded containers.
mod limit_exceeded;

/// Capacity-limited collections and shared text.
pub mod container;
/// Fluent localization helpers.
pub mod i18n;
/// Timestamp conversion helpers.
pub mod time;

pub use crate::limit_exceeded::LimitExceeded;

// Shared UTF-8 storage.
mod immut_string;

/// Immutable text with a byte limit.
pub mod bounded_string;
/// Lazily allocated sequences.
pub mod bounded_vector;

#[cfg(test)]
mod tests;

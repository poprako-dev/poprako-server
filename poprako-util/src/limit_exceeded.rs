/// A collection cannot accommodate the new size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitExceeded;

impl std::fmt::Display for LimitExceeded {
    // Describe the exceeded container bound.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("collection limit exceeded")
    }
}

impl std::error::Error for LimitExceeded {}

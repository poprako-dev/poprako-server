use std::borrow::Borrow;
use std::fmt::{Debug, Display};
use std::ops::Deref;
use std::sync::Arc;

/// Shared immutable UTF-8 text.
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ImmutString(Arc<str>);

impl ImmutString {
    /// Creates empty shared text.
    #[must_use]
    pub fn new() -> Self {
        Self(String::new().into())
    }

    /// Appends a slice, sharing the existing allocation for an empty suffix.
    #[must_use]
    pub fn push_str(self, slice: &str) -> Self {
        //
        if slice.is_empty() {
            return self;
        }

        let mut text =
            String::with_capacity(self.len().saturating_add(slice.len()));

        text.push_str(&self);

        text.push_str(slice);

        text.into()
    }

    /// Returns the UTF-8 byte length.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl Default for ImmutString {
    // Start with empty text.
    fn default() -> Self {
        Self::new()
    }
}

impl From<String> for ImmutString {
    // Move owned text into shared storage.
    fn from(v: String) -> Self {
        Self(v.into())
    }
}

impl From<Box<str>> for ImmutString {
    // Move a boxed slice into shared storage.
    fn from(v: Box<str>) -> Self {
        Self(v.into())
    }
}

impl Deref for ImmutString {
    // Expose the underlying UTF-8 slice.
    type Target = str;

    // Borrow the shared text.
    fn deref(&self) -> &Self::Target {
        self.0.deref()
    }
}

impl AsRef<str> for ImmutString {
    // Expose the text without copying.
    fn as_ref(&self) -> &str {
        self.0.as_ref()
    }
}

impl Borrow<str> for ImmutString {
    // Borrow the text for lookups.
    fn borrow(&self) -> &str {
        self.0.borrow()
    }
}

impl Debug for ImmutString {
    // Format the text with its type name.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ImmutString").field(&self.0).finish()
    }
}

impl Display for ImmutString {
    // Format the underlying text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for ImmutString {
    // Copy borrowed text into shared storage.
    fn from(value: &str) -> Self {
        Self(value.into())
    }
}

impl From<ImmutString> for String {
    // Copy the shared text into an owned string.
    fn from(v: ImmutString) -> Self {
        v.0.to_string()
    }
}

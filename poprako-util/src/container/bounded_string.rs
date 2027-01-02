use std::borrow::Borrow;
use std::ops::Deref;

use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::container::immut_string::ImmutString;
use crate::limit_exceeded::LimitExceeded;

/// Shared immutable text containing at most N UTF-8 bytes.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct BoundedString<const N: usize>(ImmutString);

impl<const N: usize> BoundedString<N> {
    /// Checks a borrowed value without allocating shared storage.
    #[must_use]
    pub const fn fits(value: &str) -> bool {
        value.len() <= N
    }

    /// Appends a suffix after checking the combined UTF-8 byte length.
    ///
    /// # Errors
    /// Returns an error without allocating when the result would exceed N.
    pub fn try_push_str(self, suffix: &str) -> Result<Self, LimitExceeded> {
        //
        if suffix.len() > N - self.len() {
            return Err(LimitExceeded);
        }

        Ok(Self(self.0.push_str(suffix)))
    }
}

impl<const N: usize> TryFrom<&str> for BoundedString<N> {
    // Reports text that is wider than the byte limit.
    type Error = LimitExceeded;

    // Validate the byte length before sharing borrowed text.
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        //
        if !Self::fits(value) {
            return Err(LimitExceeded);
        }

        Ok(Self(value.into()))
    }
}

impl<const N: usize> TryFrom<String> for BoundedString<N> {
    // Reports text that is wider than the byte limit.
    type Error = LimitExceeded;

    // Validate owned text using the same byte limit.
    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.as_str().try_into()
    }
}

impl<const N: usize> Deref for BoundedString<N> {
    // Expose the underlying string slice.
    type Target = str;

    // Borrow the shared text.
    fn deref(&self) -> &str {
        &self.0
    }
}

impl<const N: usize> Borrow<str> for BoundedString<N> {
    // Borrow the string for lookups.
    fn borrow(&self) -> &str {
        self
    }
}

impl<const N: usize> AsRef<str> for BoundedString<N> {
    // Expose the text without copying.
    fn as_ref(&self) -> &str {
        self
    }
}

impl<const N: usize> std::fmt::Display for BoundedString<N> {
    // Format the underlying text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}

impl<const N: usize> Serialize for BoundedString<N> {
    // Serialize the value as a plain string.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self)
    }
}

impl<'de, const N: usize> Deserialize<'de> for BoundedString<N> {
    // Deserialize through the bounded string visitor.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(TextVisitor::<N>)
    }
}

// Validate borrowed text during deserialization.
struct TextVisitor<const N: usize>;

impl<const N: usize> Visitor<'_> for TextVisitor<N> {
    // Produce text that fits the byte limit.
    type Value = BoundedString<N>;

    // Describe the accepted byte length.
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "text up to {} UTF-8 bytes", N)
    }

    // Check the decoded UTF-8 length.
    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        value.try_into().map_err(E::custom)
    }
}

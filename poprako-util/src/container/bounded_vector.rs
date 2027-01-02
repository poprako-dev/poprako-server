use std::ops::Deref;

use serde::de::{DeserializeSeed, Error as _, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::limit_exceeded::LimitExceeded;

/// A sequence whose length and usable capacity never exceed N.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct BoundedVector<T, const N: usize> {
    /// Owned allocation for the bounded elements.
    inner: Vec<T>,
}

impl<T, const N: usize> BoundedVector<T, N> {
    /// Creates an empty sequence without allocating.
    #[must_use]
    pub const fn new() -> Self {
        Self { inner: Vec::new() }
    }

    /// Returns usable capacity, including the logical bound for zero-sized elements.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.inner.capacity().min(N)
    }

    /// Appends an element with geometric growth capped at N.
    ///
    /// # Errors
    /// Returns an error on overflow or allocation failure.
    pub fn try_push(&mut self, value: T) -> Result<(), LimitExceeded> {
        //
        let len = self.inner.len();

        if len == N {
            return Err(LimitExceeded);
        }

        if len == self.inner.capacity() {
            //
            let target = len.saturating_mul(2).max(1).min(N);

            self.inner
                .try_reserve_exact(target - len)
                .map_err(|_| LimitExceeded)?;
        }

        self.inner.push(value);

        Ok(())
    }

    /// Collects items without trusting the iterator size hint.
    ///
    /// # Errors
    /// Stops on the first element that does not fit.
    pub fn try_from_iter<I>(items: I) -> Result<Self, LimitExceeded>
    where
        I: IntoIterator<Item = T>,
    {
        //
        let mut collected = Self::new();

        for item in items {
            collected.try_push(item)?;
        }

        Ok(collected)
    }

    /// Consumes the bound and returns the allocation.
    #[must_use]
    pub fn into_vec(self) -> Vec<T> {
        self.inner
    }
}

impl<T, const N: usize> Default for BoundedVector<T, N> {
    // Start with an empty allocation.
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> TryFrom<Vec<T>> for BoundedVector<T, N> {
    // Reports a collection that exceeds its bound.
    type Error = LimitExceeded;

    // Reuse the allocation when its usable capacity fits.
    fn try_from(mut inner: Vec<T>) -> Result<Self, Self::Error> {
        //
        if inner.len() > N {
            return Err(LimitExceeded);
        }

        if inner.capacity() > N {
            inner = inner.into_boxed_slice().into_vec();
        }

        Ok(Self { inner })
    }
}

impl<T, const N: usize> Deref for BoundedVector<T, N> {
    // Expose the elements as a slice.
    type Target = [T];

    // Borrow the elements without taking ownership.
    fn deref(&self) -> &[T] {
        &self.inner
    }
}

impl<T, const N: usize> IntoIterator for BoundedVector<T, N> {
    // Yield each owned element.
    type Item = T;
    // Transfer the allocation to the iterator.
    type IntoIter = std::vec::IntoIter<T>;

    // Consume the sequence to iterate over its elements.
    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a BoundedVector<T, N> {
    // Yield a reference to each element.
    type Item = &'a T;
    // Iterate over a borrowed slice.
    type IntoIter = std::slice::Iter<'a, T>;

    // Iterate over shared references to the elements.
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'de, T, const N: usize> Deserialize<'de> for BoundedVector<T, N>
where
    T: Deserialize<'de>,
{
    // Decode the sequence through its length-checking visitor.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(Sequence::<T, N>(std::marker::PhantomData))
    }
}

// Reject an excess element before deserializing its contents.
struct Excess;

impl<'de> DeserializeSeed<'de> for Excess {
    // An excess element is never produced.
    type Value = ();

    // Reject the excess element before reading its contents.
    fn deserialize<D>(self, _: D) -> Result<(), D::Error>
    where
        D: Deserializer<'de>,
    {
        Err(D::Error::custom(LimitExceeded))
    }
}

// Decode a sequence without allocating beyond its element limit.
struct Sequence<T, const N: usize>(std::marker::PhantomData<T>);

impl<'de, T, const N: usize> Visitor<'de> for Sequence<T, N>
where
    T: Deserialize<'de>,
{
    // Produce a sequence that fits the element limit.
    type Value = BoundedVector<T, N>;

    // Describe the accepted sequence length.
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "at most {} elements", N)
    }

    // Collect values up to the bound, then detect overflow.
    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        //
        let mut items = BoundedVector::new();

        while items.len() < N {
            //
            let Some(item) = seq.next_element()? else {
                return Ok(items);
            };

            items.try_push(item).map_err(A::Error::custom)?;
        }

        seq.next_element_seed(Excess)?;

        Ok(items)
    }
}

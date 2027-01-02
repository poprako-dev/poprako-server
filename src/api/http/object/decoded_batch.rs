//! Retain overflow as a validation failure so HTTP can return a localized error.
use std::collections::HashMap;
use std::fmt;

use serde::de::{Error as _, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use poprako_util::container::bounded_vector::BoundedVector;
use poprako_util::i18n::trl_kv;

use crate::api::http::result::HttpError;
use crate::result::ExpectedVariant;

/// A decoded batch or an overflow marker. Partial results are never exposed.
#[derive(Debug)]
pub struct DecodedBatch<T, const N: usize>(Option<BoundedVector<T, N>>);

impl<T, const N: usize> DecodedBatch<T, N> {
    /// Returns the complete batch as an iterator.
    ///
    /// # Errors
    /// Returns a localized argument error if the batch exceeded its limit.
    pub fn into_items(
        self,
        key: &str,
    ) -> Result<std::vec::IntoIter<T>, HttpError> {
        //
        if let Some(items) = self.0 {
            return Ok(items.into_iter());
        }

        let args = HashMap::from([
            ("min_count".into(), 1_usize.into()),
            ("max_count".into(), N.into()),
            ("term_limit".into(), N.into()),
        ]);

        Err(HttpError::expected(
            ExpectedVariant::Args,
            &trl_kv(key, &args),
        ))
    }
}

// Reads at most the allowed number of items from a request array.
struct BatchVisitor<T, const N: usize>(std::marker::PhantomData<T>);

impl<'de, T, const N: usize> Visitor<'de> for BatchVisitor<T, N>
where
    T: Deserialize<'de>,
{
    // Preserve either all decoded items or an overflow marker.
    type Value = DecodedBatch<T, N>;

    // Describe the expected request array for Serde errors.
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "an array of at most {} items", N)
    }

    // Decode only the items within the bound.
    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        //
        let mut items = BoundedVector::new();

        while items.len() < N {
            //
            let Some(item) = seq.next_element()? else {
                return Ok(DecodedBatch(Some(items)));
            };

            items.try_push(item).map_err(A::Error::custom)?;
        }

        if seq.next_element::<IgnoredAny>()?.is_none() {
            return Ok(DecodedBatch(Some(items)));
        }

        // Finish parsing the enclosing document without allocating more items.
        drop(items);

        while seq.next_element::<IgnoredAny>()?.is_some() {}

        Ok(DecodedBatch(None))
    }
}

impl<'de, T, const N: usize> Deserialize<'de> for DecodedBatch<T, N>
where
    T: Deserialize<'de>,
{
    // Decode the batch while retaining overflow for HTTP validation.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        //
        deserializer
            .deserialize_seq(BatchVisitor::<T, N>(std::marker::PhantomData))
    }
}

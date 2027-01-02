#![allow(
    clippy::unwrap_used,
    reason = "Fixture values must fit their declared limits"
)]

use super::bounded_string::BoundedString;
use super::bounded_vector::BoundedVector;

#[test]
fn growth_is_lazy_and_stops_at_a_non_power_of_two() {
    let mut items = BoundedVector::<_, 5>::new();

    assert_eq!(items.capacity(), 0);

    for i in 0..5 {
        items.try_push(i).unwrap();

        assert!(items.capacity() <= 5);

        assert!(items.capacity() >= items.len());
    }

    assert!(items.try_push(5).is_err());

    assert_eq!(items.into_vec().capacity(), 5);
}

#[test]
fn conversion_does_not_retain_an_oversized_allocation() {
    let mut oversized_vec = Vec::with_capacity(32);

    oversized_vec.push(1);

    let items = BoundedVector::<_, 3>::try_from(oversized_vec).unwrap();

    assert!(items.into_vec().capacity() <= 3);

    assert!(BoundedVector::<_, 0>::try_from(vec![1]).is_err());

    let mut units = BoundedVector::<(), 1>::new();

    units.try_push(()).unwrap();

    assert_eq!(units.capacity(), 1);

    assert!(units.try_push(()).is_err());
}

#[test]
fn shared_strings_count_bytes_and_clone_without_copying() {
    let text = BoundedString::<3>::try_from("字").unwrap();

    let copy = text.clone();

    assert!(std::ptr::eq(text.as_ref(), copy.as_ref()));

    assert!(BoundedString::<3>::try_from("字!").is_err());

    assert!(BoundedString::<0>::try_from("").is_ok());
}

#[test]
fn nested_json_checks_each_limit_before_accepting_values() {
    type Items = BoundedVector<BoundedString<3>, 1>;

    let items: Items = serde_json::from_str(r#"["字"]"#).unwrap();

    assert_eq!(serde_json::to_string(&items).unwrap(), r#"["字"]"#);

    assert!(serde_json::from_str::<Items>(r#"["a","b"]"#).is_err());

    assert!(serde_json::from_str::<Items>(r#"["\u5b57a"]"#).is_err());

    assert!(serde_json::from_str::<BoundedVector<u8, 0>>("[]").is_ok());

    assert!(serde_json::from_str::<BoundedVector<u8, 0>>("[0]").is_err());
}

#[test]
fn append_preserves_shared_text_and_checks_the_combined_size() {
    let original = super::immut_string::ImmutString::from("a");

    let same = original.clone().push_str("");

    assert!(std::ptr::eq(original.as_ref(), same.as_ref()));

    assert_eq!(same.push_str("字").as_ref(), "a字");

    assert_eq!(original.as_ref(), "a");

    let text = BoundedString::<4>::try_from("a").unwrap();

    assert_eq!(text.clone().try_push_str("字").unwrap().as_ref(), "a字");

    assert!(text.try_push_str("字!").is_err());
}

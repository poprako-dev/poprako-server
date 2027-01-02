#![allow(
    clippy::unwrap_used,
    reason = "Test fixtures and assertions fail immediately when their invariants are violated"
)]

// Calendar-month parsing and validation tests for comic archive export.

use super::*;

#[test]
fn parse_retained_accepts_distinct_selected_slots() {
    //
    let now = OffsetDateTime::from_unix_timestamp(1_784_678_400).unwrap();

    let months = ComicArchiveMonth::parse_retained(
        vec!["2026-06".into(), "2025-07".into()],
        now,
    )
    .unwrap();

    assert_eq!(months.first().unwrap().label.as_ref(), "2025-07");

    assert_eq!(months.get(1).unwrap().label.as_ref(), "2026-06");
}

#[test]
fn parse_retained_accepts_historical_slots() {
    //
    let now = OffsetDateTime::from_unix_timestamp(1_784_678_400).unwrap();

    let months =
        ComicArchiveMonth::parse_retained(vec!["2025-06".into()], now).unwrap();

    assert_eq!(months.first().unwrap().label.as_ref(), "2025-06");
}

#[test]
fn month_batch_checks_count_and_utf8_width() {
    let now = OffsetDateTime::UNIX_EPOCH;

    let mut labels = (1..=12)
        .map(|month| format!("2026-{month:02}"))
        .collect::<Vec<_>>();

    assert!(ComicArchiveMonth::parse_retained(labels.clone(), now).is_ok());

    labels.push("2027-01".into());

    assert!(ComicArchiveMonth::parse_retained(labels, now).is_err());

    assert!(
        ComicArchiveMonth::parse_retained(vec!["2026-001".into()], now)
            .is_err()
    );
}

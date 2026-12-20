use super::*;

/// 2024-03-04T05:06:07Z — every field distinct, the same fixed instant
/// `history.rs`'s own `export_text_timestamp_format_is_stable` and
/// `knotra-vcs::model::changelog`'s own stability test already use.
fn fixed_instant() -> Timestamp {
    Timestamp::from_second(1_709_528_767).unwrap()
}

/// Asia/Tokyo is UTC+9, no DST — the owner's own zone, used in the
/// original worked example: 05:06 UTC becomes 14:06 local, same calendar day.
#[test]
fn asia_tokyo_is_nine_hours_ahead() {
    let tz = TimeZone::get("Asia/Tokyo").expect("Asia/Tokyo must be in the tzdb");
    assert_eq!(
        format(fixed_instant(), Some(&tz), "%Y-%m-%d %H:%M"),
        "2024-03-04 14:06"
    );
    assert_eq!(
        format(fixed_instant(), Some(&tz), "%m/%d %H:%M"),
        "03/04 14:06"
    );
}

/// America/New_York observes daylight saving — one instant in January
/// (EST, UTC-5) and one in July (EDT, UTC-4), so the same helper must
/// show a different offset for each, not a fixed one baked in.
#[test]
fn america_new_york_shows_daylight_saving() {
    let tz = TimeZone::get("America/New_York").expect("America/New_York must be in the tzdb");

    let january = Timestamp::from_second(1_705_320_000).unwrap(); // 2024-01-15T12:00:00Z
    assert_eq!(
        format(january, Some(&tz), "%Y-%m-%d %H:%M"),
        "2024-01-15 07:00",
        "EST is UTC-5"
    );

    let july = Timestamp::from_second(1_720_785_600).unwrap(); // 2024-07-12T12:00:00Z
    assert_eq!(
        format(july, Some(&tz), "%Y-%m-%d %H:%M"),
        "2024-07-12 08:00",
        "EDT is UTC-4"
    );
}

/// With no zone (the system's own could not be determined): UTC,
/// labelled — never a bare, unlabelled time a reader could mistake for
/// local.
#[test]
fn no_zone_falls_back_to_labelled_utc() {
    assert_eq!(
        format(fixed_instant(), None, "%Y-%m-%d %H:%M"),
        "2024-03-04 05:06 UTC"
    );
}

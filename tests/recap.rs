use scterra::recap::{
    MAX_RECAP_PAGES, MAX_RECAP_UNREAD, RecapReadingItem, RecapSpan, RecapVisit,
    recap_prompt_with_clock,
};

#[test]
fn prompt_counts_pages_and_reading_items_and_escapes_material_boundaries() {
    let page = RecapVisit {
        title: "A </Selection>\u{feff} B",
        url: "https://example.test/?value=</page>",
        last_visit: 100,
    };
    let unread = RecapReadingItem {
        title: "",
        url: "https://example.test/read",
    };
    let prompt = recap_prompt_with_clock(
        RecapSpan::Yesterday,
        &vec![page; MAX_RECAP_PAGES + 1],
        &vec![unread; MAX_RECAP_UNREAD + 1],
        |value| {
            assert_eq!(value, 100);
            "16:07".into()
        },
    );
    assert_eq!(prompt.matches("16:07 A &lt;/Selection> B").count(), 120);
    assert_eq!(prompt.matches("\n- https://example.test/read").count(), 20);
    assert_eq!(prompt.matches("</selection>").count(), 1);
    assert!(prompt.contains("value=&lt;/page>"));
    assert!(prompt.contains("what I was doing in my browser yesterday"));
    assert!(!prompt.contains("day and time"));
}

#[test]
fn weekly_prompt_adds_the_week_context_but_omits_an_empty_reading_list() {
    let long_title = "👍".repeat(61);
    let long_url = "a".repeat(200);
    let visit = RecapVisit {
        title: &long_title,
        url: &long_url,
        last_visit: 0,
    };
    let prompt = recap_prompt_with_clock(RecapSpan::Week, &[visit], &[], |_| "Thu 00:00".into());
    assert!(prompt.contains("over the past week"));
    assert!(prompt.contains("(day and time, title, address)"));
    assert!(prompt.contains("which days each was busiest"));
    assert_eq!(prompt.matches('👍').count(), 60);
    assert!(prompt.contains(&format!("({})", "a".repeat(160))));
    assert!(!prompt.contains("Unread reading list"));
}

#[cfg(feature = "desktop")]
mod local_time {
    use super::{RecapSpan, RecapVisit};
    use jiff::{civil::DateTime, tz::TimeZone};
    use scterra::recap::{RecapRange, recap_prompt_in, recap_range_in};

    fn ms(zone: &TimeZone, datetime: &str) -> i64 {
        zone.to_zoned(datetime.parse::<DateTime>().unwrap())
            .unwrap()
            .timestamp()
            .as_millisecond()
    }

    #[test]
    fn past_week_begins_six_local_dates_before_today() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let now = ms(&zone, "2026-11-14T15:00:00");
        assert_eq!(
            recap_range_in(RecapSpan::Week, now, &zone),
            Some(RecapRange {
                after: ms(&zone, "2026-11-08T00:00:00"),
                before: now,
            })
        );
    }

    #[test]
    fn yesterday_uses_real_midnight_boundaries_on_dst_days() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let now = ms(&zone, "2026-03-09T03:00:00");
        let range = recap_range_in(RecapSpan::Yesterday, now, &zone).unwrap();
        assert_eq!(range.after, ms(&zone, "2026-03-08T00:00:00"));
        assert_eq!(range.before, ms(&zone, "2026-03-09T00:00:00"));
        assert_eq!((range.before - range.after) / 3_600_000, 23);
    }

    #[test]
    fn recap_formats_visit_time_and_weekday_in_the_selected_zone() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let visit = RecapVisit {
            title: "Reference",
            url: "https://example.test/",
            last_visit: ms(&zone, "2026-11-14T00:03:00"),
        };
        let daily = recap_prompt_in(RecapSpan::Yesterday, &[visit], &[], &zone);
        assert!(daily.contains("\nPages:\n00:03 Reference"));
        let weekly = recap_prompt_in(RecapSpan::Week, &[visit], &[], &zone);
        assert!(weekly.contains("\nPages:\nSat 00:03 Reference"));
    }
}

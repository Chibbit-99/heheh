use scterra::snooze::{MAX_SNOOZED, SNOOZE_CHOICES, SnoozeChoice, SnoozedTab, snooze_host};

#[test]
fn choices_hosts_and_payload_match_the_reference() {
    let choices = [
        ("hour", "In an hour"),
        ("evening", "This evening, 6:00"),
        ("tomorrow", "Tomorrow morning, 9:00"),
        ("week", "Next Monday, 9:00"),
        ("site", "Until I open this site again"),
    ];
    for (choice, (name, label)) in SNOOZE_CHOICES.into_iter().zip(choices) {
        assert_eq!(SnoozeChoice::parse(name), Some(choice));
        assert_eq!(choice.label(), label);
        assert_eq!(serde_json::to_value(choice).unwrap(), name);
    }
    assert_eq!(SnoozeChoice::parse("Hour"), None);
    assert_eq!(
        snooze_host("https://www.Example.org:8080/path"),
        "example.org"
    );
    assert_eq!(
        snooze_host("https://www.www.example.org"),
        "www.example.org"
    );
    assert_eq!(snooze_host("https://[::1]:444/"), "[::1]");
    assert_eq!(snooze_host("not a URL"), "");
    assert_eq!(snooze_host("file:///tmp/page.html"), "");
    assert_eq!(MAX_SNOOZED, 100);

    let json = serde_json::json!({
        "id": "one", "url": "https://example.org", "title": "Example",
        "container": null, "snoozedAt": 1000, "wakeAt": 2000
    });
    let tab: SnoozedTab = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(tab.wake_host, None);
    assert_eq!(tab.group, None);
    assert_eq!(serde_json::to_value(tab).unwrap(), json);
}

#[cfg(feature = "desktop")]
mod local_time {
    use super::SnoozeChoice;
    use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
    use scterra::snooze::snooze_until_in;

    fn local(zone: &TimeZone, input: &str) -> i64 {
        let dt: DateTime = input.parse().unwrap();
        zone.to_zoned(dt).unwrap().timestamp().as_millisecond()
    }

    #[test]
    fn local_calendar_choices_match_original() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let wednesday = local(&zone, "2026-11-11T12:00:00");
        assert_eq!(
            snooze_until_in(SnoozeChoice::Hour, wednesday, &zone),
            Some(wednesday + 3_600_000)
        );
        assert_eq!(
            snooze_until_in(SnoozeChoice::Evening, wednesday, &zone),
            Some(local(&zone, "2026-11-11T18:00:00"))
        );
        assert_eq!(
            snooze_until_in(
                SnoozeChoice::Evening,
                local(&zone, "2026-11-11T17:00:00"),
                &zone
            ),
            None
        );
        assert_eq!(
            snooze_until_in(
                SnoozeChoice::Evening,
                local(&zone, "2026-11-11T21:00:00"),
                &zone
            ),
            None
        );
        assert_eq!(
            snooze_until_in(SnoozeChoice::Tomorrow, wednesday, &zone),
            Some(local(&zone, "2026-11-12T09:00:00"))
        );
        assert_eq!(
            snooze_until_in(SnoozeChoice::Week, wednesday, &zone),
            Some(local(&zone, "2026-11-16T09:00:00"))
        );
        assert_eq!(
            snooze_until_in(
                SnoozeChoice::Week,
                local(&zone, "2026-11-16T08:00:00"),
                &zone
            ),
            Some(local(&zone, "2026-11-23T09:00:00"))
        );
        assert_eq!(
            snooze_until_in(SnoozeChoice::Site, wednesday, &zone),
            Some(wednesday + 30 * 86_400_000)
        );
    }

    #[test]
    fn tomorrow_preserves_wall_clock_time_through_dst() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let before = local(&zone, "2026-03-07T09:00:00");
        let wake = snooze_until_in(SnoozeChoice::Tomorrow, before, &zone).unwrap();
        assert_eq!(wake - before, 23 * 3_600_000);
        assert_eq!(
            Timestamp::from_millisecond(wake)
                .unwrap()
                .to_zoned(zone)
                .hour(),
            9
        );
    }
}

#[test]
fn original_snooze_suite_brief_helpers() {
    use scterra::briefs_text::{brief_sites, speech_text};
    assert_eq!(
        brief_sites("https://www.TheVerge.com/tech, arstechnica.com nonsense arstechnica.com"),
        ["theverge.com", "arstechnica.com"]
    );
    assert_eq!(
        speech_text("## Big news\n- **OpenAI** shipped a thing [1]\n- More [2: \"quote\"]"),
        "Big news.\nOpenAI shipped a thing\nMore"
    );
}

#[test]
fn brief_sites_validate_host_labels_and_limit_unique_results() {
    use scterra::briefs_text::brief_sites;
    assert_eq!(
        brief_sites(
            "HTTP://WWW.Example.COM/a?b#c;example.com\tbad_host.test -bad.test bad-.test a.c 12.34 foo.test:80"
        ),
        ["example.com"]
    );
    assert_eq!(
        brief_sites("a.co b.co a.co c.co d.co e.co f.co"),
        ["a.co", "b.co", "c.co", "d.co", "e.co"]
    );
    assert_eq!(
        brief_sites("www.www.example.com a-b.test \u{feff}other.test"),
        ["www.example.com", "a-b.test", "other.test"]
    );
}

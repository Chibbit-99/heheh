use scterra::privacy::site_notifications::{SiteNotifications, secure_notification_address};

#[test]
fn only_original_secure_origins_can_use_the_notification_bridge() {
    for address in [
        "https://site.test/",
        "http://localhost/",
        "http://127.0.0.1:8080/",
        "http://[::1]/",
    ] {
        assert!(secure_notification_address(address), "{address}");
    }
    for address in [
        "http://site.test/",
        "http://192.168.1.2/",
        "http://127.1.2.3/",
        "http://localhost.evil.test/",
        "sc://settings/",
        "data:text/html,test",
        "file:///tmp/test",
        "bad",
    ] {
        assert!(!secure_notification_address(address), "{address}");
    }
}

#[test]
fn closing_a_tab_retains_entries_but_revokes_navigation_and_clear_keeps_rate_limit() {
    let mut inbox = SiteNotifications::default();
    for n in 0..12 {
        assert!(inbox.record("https://site.test/", "Hi", "Body", Some(5), true, n));
    }
    assert_eq!(inbox.all().count(), 10);
    assert_eq!(inbox.unread(), 10);
    inbox.forget_tab(5);
    assert!(
        inbox
            .all()
            .all(|entry| entry.tab_id.is_none() && entry.held)
    );
    inbox.mark_read();
    assert_eq!(inbox.unread(), 0);
    inbox.clear();
    inbox.record("https://site.test/", "Spam", "", Some(6), false, 20);
    assert_eq!(inbox.all().count(), 0);
    inbox.record("https://site.test/", "Later", "", Some(6), false, 60_020);
    assert_eq!(inbox.all().count(), 1);
}

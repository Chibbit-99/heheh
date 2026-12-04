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

#[test]
fn shared_inbox_resolves_window_local_tab_collisions_and_detaches_only_the_owner() {
    use scterra::privacy::site_notifications::NotificationInbox;
    let mut inbox = NotificationInbox::default();
    inbox.record((1, 1), "https://one.test/", "One", "", true, 0);
    inbox.record((2, 1), "https://two.test/", "Two", "", false, 0);
    let ids = inbox.all().map(|entry| entry.id).collect::<Vec<_>>();
    assert_eq!(inbox.target(ids[0]), Some((2, 1)));
    assert_eq!(inbox.target(ids[1]), Some((1, 1)));
    inbox.forget_tab(1, 1);
    assert_eq!(inbox.target(ids[1]), None);
    assert_eq!(inbox.target(ids[0]), Some((2, 1)));
    inbox.mark_read();
    assert_eq!(inbox.unread(), 0);
    inbox.forget_window(2);
    assert!(inbox.all().all(|entry| entry.tab_id.is_none()));
    assert_eq!(inbox.target(ids[0]), None);
    // A reused local tab number must not revive an old notification target.
    inbox.record((2, 1), "https://two.test/", "Replacement", "", false, 1);
    assert_eq!(inbox.target(ids[0]), None);
    assert_eq!(inbox.target(inbox.all().next().unwrap().id), Some((2, 1)));
    inbox.clear();
    assert_eq!(inbox.all().count(), 0);
    assert_eq!(inbox.target(ids[0]), None);
}

#[test]
fn evicted_or_cleared_entries_never_activate_reused_sources() {
    use scterra::privacy::site_notifications::NotificationInbox;
    let mut inbox = NotificationInbox::default();
    inbox.record((1, 1), "https://first.test/", "First", "", false, 0);
    let first_id = inbox.all().next().unwrap().id;
    for n in 0..150 {
        inbox.record(
            (2, n),
            &format!("https://site-{n}.test/"),
            "Next",
            "",
            false,
            0,
        );
    }
    assert_eq!(inbox.all().count(), 100);
    assert_eq!(inbox.target(first_id), None);
    assert_eq!(inbox.target(inbox.all().next().unwrap().id), Some((2, 149)));
    inbox.clear();
    inbox.record((1, 1), "https://first.test/", "New", "", false, 60_000);
    assert_eq!(inbox.target(first_id), None);
    assert_eq!(inbox.target(inbox.all().next().unwrap().id), Some((1, 1)));
}

#[test]
fn source_authorization_requires_an_exact_granted_secure_origin() {
    use scterra::privacy::{
        permissions::PermissionStore, site_notifications::permitted_notification_source,
    };
    let mut permissions = PermissionStore::default();
    permissions.set("https://site.test", "notifications", true);
    permissions.set("http://site.test", "notifications", true);
    permissions.set("http://127.0.0.1:8080", "notifications", true);
    assert!(permitted_notification_source(
        "https://site.test/path#fragment",
        &permissions
    ));
    assert!(permitted_notification_source(
        "http://127.0.0.1:8080/path",
        &permissions
    ));
    for address in [
        "https://site.test:444/",
        "https://sub.site.test/",
        "http://site.test/",
        "http://127.0.0.1:8081/",
        "sc://settings/",
    ] {
        assert!(
            !permitted_notification_source(address, &permissions),
            "{address}"
        );
    }
    permissions.set("https://site.test", "notifications", false);
    assert!(!permitted_notification_source(
        "https://site.test/",
        &permissions
    ));
    permissions.revoke("http://127.0.0.1:8080", "notifications");
    assert!(!permitted_notification_source(
        "http://127.0.0.1:8080/",
        &permissions
    ));
}

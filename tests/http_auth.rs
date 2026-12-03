use scterra::http_auth::{AuthQueue, Context, MAX_PENDING_PROMPTS, Proxy, QueueError};

fn tab(view_id: u64, tab_id: u64) -> Context {
    Context {
        view_id,
        tab_id: Some(tab_id),
    }
}
const ADDRESS: &str = "https://example.org/protected";

#[test]
fn only_exposes_and_consumes_the_first_prompt_for_the_active_view() {
    let mut queue = AuthQueue::default();
    let a = tab(10, 1);
    let b = tab(11, 1); // A new view using the same tab ID cannot address A's prompts.
    let first = queue.enqueue(a, ADDRESS, None, "First").unwrap();
    let other = queue.enqueue(b, ADDRESS, None, "Other").unwrap();
    let next = queue.enqueue(a, ADDRESS, None, "Next").unwrap();

    assert!(queue.visible(None).is_none());
    assert_eq!(queue.visible(Some(a)).unwrap().request_id, first);
    assert_eq!(queue.visible(Some(b)).unwrap().request_id, other);
    assert!(!queue.dismiss_visible(Some(a), other));
    assert!(!queue.dismiss_visible(Some(a), next));
    assert!(!queue.dismiss_visible(None, first));
    assert!(queue.dismiss_visible(Some(a), first));
    assert!(!queue.dismiss_visible(Some(a), first));
    assert_eq!(queue.visible(Some(a)).unwrap().request_id, next);
    assert_eq!(queue.visible(Some(b)).unwrap().request_id, other);
}

#[test]
fn drops_requests_for_the_navigated_or_closed_context_without_affecting_other_views() {
    let mut queue = AuthQueue::default();
    let a = tab(10, 1);
    let b = tab(11, 2);
    let first = queue.enqueue(a, ADDRESS, None, "First").unwrap();
    let other = queue.enqueue(b, ADDRESS, None, "Other").unwrap();
    let next = queue.enqueue(a, ADDRESS, None, "Next").unwrap();
    assert_eq!(queue.abandon_context(a), vec![first, next]);
    assert!(queue.abandon_context(a).is_empty());
    assert!(queue.visible(Some(a)).is_none());
    assert_eq!(queue.visible(Some(b)).unwrap().request_id, other);
    let fresh = queue.enqueue(a, ADDRESS, None, "Fresh").unwrap();
    assert!(fresh.0 > next.0);
}

#[test]
fn uses_normalized_authority_and_bounded_plain_text_in_site_and_proxy_prompts() {
    let mut queue = AuthQueue::default();
    let site = tab(1, 1);
    let proxy = tab(2, 2);
    queue
        .enqueue(
            site,
            "http://example.com:8080/private?opaque=example",
            None,
            "Members\n\u{202e}",
        )
        .unwrap();
    let prompt = queue.visible(Some(site)).unwrap();
    assert_eq!(prompt.host, "example.com:8080");
    assert_eq!(prompt.realm, "Members");
    assert!(prompt.insecure);
    queue
        .enqueue(
            proxy,
            "http://example.org/",
            Some(Proxy {
                host: "::1",
                port: 3128,
            }),
            &"あ".repeat(300),
        )
        .unwrap();
    let prompt = queue.visible(Some(proxy)).unwrap();
    assert_eq!(prompt.host, "Proxy [::1]:3128");
    assert_eq!(prompt.realm.chars().count(), 256);
    assert!(!prompt.insecure);
    let secure = tab(3, 3);
    queue
        .enqueue(secure, "https://EXAMPLE.com:443/path", None, "")
        .unwrap();
    let prompt = queue.visible(Some(secure)).unwrap();
    assert_eq!(prompt.host, "example.com");
    assert!(!prompt.insecure);
}

#[test]
fn refuses_non_web_addresses_invalid_proxy_hosts_and_unbounded_queues() {
    let mut queue = AuthQueue::default();
    let context = tab(1, 1);
    assert_eq!(
        queue.enqueue(context, "file:///etc/hosts", None, ""),
        Err(QueueError::InvalidAddress)
    );
    assert_eq!(
        queue.enqueue(context, "https://username@example.org/", None, ""),
        Err(QueueError::InvalidAddress)
    );
    assert_eq!(
        queue.enqueue(
            context,
            ADDRESS,
            Some(Proxy {
                host: "not a host",
                port: 99
            }),
            ""
        ),
        Err(QueueError::InvalidAddress)
    );
    for _ in 0..MAX_PENDING_PROMPTS {
        queue.enqueue(context, ADDRESS, None, "").unwrap();
    }
    assert_eq!(
        queue.enqueue(context, ADDRESS, None, ""),
        Err(QueueError::Full)
    );
    assert_eq!(queue.abandon_context(context).len(), MAX_PENDING_PROMPTS);
    assert!(queue.enqueue(context, ADDRESS, None, "").is_ok());
}

use scterra::site_controls_view::{
    BlockedHostRow, ForgetRule, QrGraphic, SITE_POPUP_WIDTH, SiteCertificate, SiteContentRowInput,
    SiteControlsInput, SitePermissionRowInput, SiteWorkspaceOption, site_controls_view,
};
use scterra::site_font::SiteFont;

fn sample_input() -> SiteControlsInput {
    SiteControlsInput {
        site: "example.com".into(),
        url: "https://www.example.com/docs/intro".into(),
        secure: true,
        certificate: Some(SiteCertificate {
            subject: "example.com".into(),
            issuer: "Let's Encrypt".into(),
            valid_from_ms: 1_769_990_400_000, // 2 Feb 2026 UTC
            valid_to_ms: 1_801_612_800_000,   // 3 Feb 2027 UTC
        }),
        qr_open: false,
        tracking: Some(true),
        blocked: 3,
        blocked_open: true,
        blocked_hosts: vec![BlockedHostRow {
            host: "ads.example.net".into(),
            count: 3,
        }],
        ai: true,
        forget_on_close: false,
        forget_on_tabs_close: true,
        zoom_percent: 110,
        font: SiteFont::Serif,
        workspace: Some("2".into()),
        workspaces: vec![
            SiteWorkspaceOption {
                id: "0".into(),
                name: "Personal".into(),
            },
            SiteWorkspaceOption {
                id: "2".into(),
                name: "Work".into(),
            },
        ],
        content_open: false,
        content: vec![
            SiteContentRowInput {
                id: "scripts".into(),
                label: "JavaScript".into(),
                hint: "Blocked: most sites won’t work".into(),
                blocked: true,
                locked: false,
            },
            SiteContentRowInput {
                id: "images".into(),
                label: "Images".into(),
                hint: "Blocked".into(),
                blocked: true,
                locked: false,
            },
            SiteContentRowInput {
                id: "autoplay".into(),
                label: "Autoplay".into(),
                hint: "Muted".into(),
                blocked: true,
                locked: false,
            },
        ],
        permissions: vec![SitePermissionRowInput {
            permission: "notifications".into(),
            label: "Show notifications".into(),
            allowed: false,
        }],
        cookies: Some(1),
    }
}

#[test]
fn formats_certificates_tracking_content_summary_permissions_and_cookies() {
    let input = sample_input();
    let view = site_controls_view(&input, false);
    assert_eq!(view.dialog_label, "Controls for example.com");
    assert_eq!(view.width, SITE_POPUP_WIDTH);
    assert_eq!(
        view.connection_text,
        "Secure · Let's Encrypt, until 3 Feb 2027"
    );
    assert!(
        view.connection_tooltip
            .as_deref()
            .unwrap()
            .contains("Valid 2 Feb 2026 to 3 Feb 2027")
    );
    assert_eq!(view.tracking_caption, "3 blocked on this page");
    assert!(view.tracking_expandable);
    assert_eq!(view.blocked_hosts.len(), 1);
    assert_eq!(view.forget_rule, ForgetRule::Tabs);
    assert_eq!(view.forget_hint, "Signs you out when its last tab closes");
    assert_eq!(view.zoom_label, "110%");
    assert_eq!(view.font, SiteFont::Serif);
    assert!(view.workspace_select.is_some());
    // Autoplay is excluded from the collapsed blocked-content callout.
    assert_eq!(
        view.content_summary.as_deref(),
        Some("JavaScript, images blocked")
    );
    assert_eq!(view.permissions[0].status_suffix, " · blocked");
    assert_eq!(view.forget_now_badge.as_deref(), Some("1 cookie"));
    assert_eq!(
        view.forget_now_tooltip.as_deref(),
        Some("example.com keeps 1 cookie, besides its storage and cache")
    );

    // QR view strips https://www. and falls back gracefully on overlong addresses.
    let mut qr_input = input.clone();
    qr_input.qr_open = true;
    let qr_view = site_controls_view(&qr_input, true);
    assert_eq!(qr_view.qr_button_label, "Back to the site’s controls");
    let qr = qr_view.qr.unwrap();
    assert_eq!(qr.shown_url, "example.com/docs/intro");
    assert_eq!(qr.copy_label, "Copied");
    assert!(matches!(qr.graphic, QrGraphic::Svg { .. }));

    qr_input.url = format!("https://example.com/{}", "a".repeat(3_200));
    let too_long = site_controls_view(&qr_input, false).qr.unwrap();
    assert_eq!(
        too_long.graphic,
        QrGraphic::TooLong("This address is too long for a QR code.")
    );

    // Insecure connection and global-off tracking states.
    let mut insecure = input;
    insecure.secure = false;
    insecure.tracking = None;
    insecure.workspaces.truncate(1);
    insecure.cookies = Some(4);
    let insecure_view = site_controls_view(&insecure, false);
    assert_eq!(insecure_view.connection_text, "Not secure");
    assert_eq!(
        insecure_view.tracking_caption,
        "Off everywhere, in Settings"
    );
    assert_eq!(insecure_view.tracking_switch_checked, None);
    assert!(insecure_view.workspace_select.is_none());
    assert_eq!(insecure_view.forget_now_badge.as_deref(), Some("4 cookies"));
}

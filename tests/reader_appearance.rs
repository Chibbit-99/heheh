use scterra::{
    native_theme::Theme as BrowserTheme,
    page_tools::reader::{Font, ReaderArticle, ReaderStyle, Size, Theme, Width},
};

fn sample_article() -> ReaderArticle {
    ReaderArticle {
        title: "Field Notes".into(),
        byline: Some("Ada".into()),
        html: format!(
            "<h1>Field Notes</h1><p>{}</p><p><a href=\"sc://reader/change?theme=dark\">spoof</a></p>",
            "observation ".repeat(240)
        ),
        url: "https://www.example.org:8443/notes/1".into(),
    }
}

#[test]
fn reader_style_persists_all_four_axes_and_defaults_partial_json() {
    let saved = ReaderStyle {
        font: Font::Serif,
        size: Size::Large,
        width: Width::Wide,
        theme: Theme::Sepia,
    };
    let json = serde_json::to_string(&saved).expect("serialize ReaderStyle");
    assert_eq!(
        serde_json::from_str::<ReaderStyle>(&json).expect("deserialize ReaderStyle"),
        saved
    );

    let partial: ReaderStyle =
        serde_json::from_str(r#"{"font":"serif","width":"narrow"}"#).expect("partial ReaderStyle");
    assert_eq!(
        partial,
        ReaderStyle {
            font: Font::Serif,
            size: Size::Medium,
            width: Width::Narrow,
            theme: Theme::Auto,
        }
    );
}

#[test]
fn apply_query_updates_atomically_and_rejects_unknown_parameters() {
    let mut style = ReaderStyle::default();
    assert!(!style.apply_query(std::iter::empty::<(&str, &str)>()));
    assert!(!style.apply_query([("font", "sans")]));

    assert!(style.apply_query([("font", "serif")]));
    assert!(style.apply_query([("size", "larger"), ("width", "wide"), ("theme", "sepia")]));
    assert_eq!(
        style,
        ReaderStyle {
            font: Font::Serif,
            size: Size::Larger,
            width: Width::Wide,
            theme: Theme::Sepia,
        }
    );

    let snapshot = style;
    assert!(!style.apply_query([("font", "sans"), ("theme", "neon")]));
    assert!(!style.apply_query([("unknown", "1")]));
    assert!(!style.apply_query([("reset", "0")]));
    assert_eq!(style, snapshot);

    assert!(style.apply_query([("reset", "1")]));
    assert_eq!(style, ReaderStyle::default());
    assert!(!style.apply_query([("reset", "1")]));
}

#[test]
fn rendered_reader_bar_marks_active_choices_and_blocks_article_spoof_links() {
    let article = sample_article();
    let default_html = article.render_for_browser(ReaderStyle::default(), BrowserTheme::System);
    assert!(default_html.contains("data-reader-font=\"sans\""));
    assert!(default_html.contains("data-reader-size=\"medium\""));
    assert!(default_html.contains("data-reader-width=\"medium\""));
    assert!(default_html.contains("data-reader-theme=\"auto\""));
    assert!(
        default_html.contains("<span class=\"reader-option\" aria-current=\"true\">Sans</span>")
    );
    assert!(default_html.contains("href=\"sc://reader/change?font=serif\""));
    assert!(!default_html.contains("sc://reader/change?reset=1"));
    assert!(default_html.contains("Ada · example.org:8443 · 1 min read"));

    let styled = ReaderStyle {
        font: Font::Serif,
        size: Size::Large,
        width: Width::Wide,
        theme: Theme::Sepia,
    };
    let styled_html = article.render_for_browser(styled, BrowserTheme::Dark);
    assert!(styled_html.contains("data-reader-font=\"serif\""));
    assert!(styled_html.contains("data-reader-size=\"large\""));
    assert!(styled_html.contains("data-reader-width=\"wide\""));
    assert!(styled_html.contains("data-reader-theme=\"sepia\""));
    assert!(
        styled_html.contains("<span class=\"reader-option\" aria-current=\"true\">Serif</span>")
    );
    assert!(
        styled_html.contains("<span class=\"reader-option\" aria-current=\"true\">Large</span>")
    );
    assert!(
        styled_html.contains("<span class=\"reader-option\" aria-current=\"true\">Wide</span>")
    );
    assert!(
        styled_html.contains("<span class=\"reader-option\" aria-current=\"true\">Sepia</span>")
    );
    assert!(styled_html.contains("href=\"sc://reader/change?font=sans\""));
    assert!(styled_html.contains("href=\"sc://reader/change?reset=1\""));
    assert!(styled_html.contains("#f4ebd9"));
    assert!(
        !styled_html.contains(">spoof</a>")
            || !styled_html.contains("href=\"sc://reader/change?theme=dark\">spoof")
    );
}

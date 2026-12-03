/// What the page-view script reads from a page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageView {
    pub title: String,
    pub description: String,
    pub text: String,
    pub visible: String,
    pub links: String,
    pub body_chars: usize,
    pub scrolled: f64,
}

/// Long articles occupying most of a page are sent as article text; otherwise retain page structure.
pub fn page_text(article_text: &str, view: &PageView) -> String {
    // Match JavaScript String.length, which counts UTF-16 code units.
    let article_len = article_text.encode_utf16().count();
    let is_article = article_len >= 1_500 && (article_len as f64) >= view.body_chars as f64 * 0.6;
    let body = if is_article {
        article_text
    } else if !view.text.is_empty() {
        &view.text
    } else {
        article_text
    };

    let mut parts = Vec::with_capacity(4);
    if !view.description.is_empty() {
        parts.push(format!("Description: {}", view.description));
    }
    if !view.visible.is_empty() {
        parts.push(format!(
            "On screen now (scrolled {}% down):\n{}",
            view.scrolled, view.visible
        ));
    }
    parts.push(format!(
        "{}:\n{}",
        if is_article {
            "The article"
        } else {
            "The whole page"
        },
        body
    ));
    if !view.links.is_empty() {
        parts.push(format!("Links on the page:\n{}", view.links));
    }
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_long_article_that_dominates_page() {
        let article = "a".repeat(1_500);
        let view = PageView {
            body_chars: 2_000,
            text: "whole page".into(),
            ..Default::default()
        };
        assert_eq!(
            page_text(&article, &view),
            format!("The article:\n{article}")
        );
    }

    #[test]
    fn retains_structure_for_short_or_non_dominant_article() {
        let view = PageView {
            body_chars: 4_000,
            text: "buttons and tables".into(),
            ..Default::default()
        };
        assert_eq!(
            page_text("short article", &view),
            "The whole page:\nbuttons and tables"
        );
    }

    #[test]
    fn orders_description_visible_body_and_links() {
        let view = PageView {
            description: "A useful page".into(),
            text: "full text".into(),
            visible: "visible text".into(),
            links: "https://example.test".into(),
            scrolled: 25.0,
            body_chars: 10,
            ..Default::default()
        };
        assert_eq!(
            page_text("tiny", &view),
            "Description: A useful page\n\nOn screen now (scrolled 25% down):\nvisible text\n\nThe whole page:\nfull text\n\nLinks on the page:\nhttps://example.test"
        );
    }

    #[test]
    fn falls_back_to_article_when_page_text_is_empty() {
        assert_eq!(
            page_text("fallback", &PageView::default()),
            "The whole page:\nfallback"
        );
    }
}

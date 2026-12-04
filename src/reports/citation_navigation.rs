use url::Url;

pub fn same_page(a: &str, b: &str) -> bool {
    fn video(url: &Url) -> Option<String> {
        url.query_pairs()
            .find(|(key, _)| key == "v")
            .map(|(_, value)| value.into_owned())
    }
    let (Ok(a), Ok(b)) = (Url::parse(a), Url::parse(b)) else {
        return false;
    };
    // Browser URL.origin serializes opaque origins as "null".
    a.origin().ascii_serialization() == b.origin().ascii_serialization()
        && a.path() == b.path()
        && video(&a) == video(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_origin_path_and_video_parameter_including_opaque_origins() {
        assert!(same_page(
            "https://www.youtube.com/watch?v=abc&t=10",
            "https://www.youtube.com/watch?v=abc#top"
        ));
        assert!(!same_page(
            "https://www.youtube.com/watch?v=abc",
            "https://www.youtube.com/watch?v=xyz"
        ));
        assert!(same_page(
            "file:///tmp/report.html#a",
            "file:///tmp/report.html#b"
        ));
        assert!(!same_page("file:///tmp/a.html", "file:///tmp/b.html"));
        assert!(!same_page("not a url", "https://example.com/"));
    }
}

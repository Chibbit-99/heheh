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

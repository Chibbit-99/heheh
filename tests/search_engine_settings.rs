use scterra::{
    internal_pages::settings,
    navigation::{SEARCH_ENGINES, resolve},
    profile::Profile,
};

#[test]
fn original_search_engines_are_selectable_persistent_and_used_by_navigation() {
    let directory = tempfile::tempdir().unwrap();
    for (name, expected) in [
        (
            "Brave Search",
            "https://search.brave.com/search?q=blue%20sky",
        ),
        (
            "Startpage",
            "https://www.startpage.com/do/search?q=blue%20sky",
        ),
        ("Ecosia", "https://www.ecosia.org/search?q=blue%20sky"),
        (
            "Wikipedia",
            "https://en.wikipedia.org/w/index.php?search=blue%20sky",
        ),
    ] {
        let mut profile = Profile::open(directory.path().to_owned()).unwrap();
        assert!(settings::set(
            &mut profile.data.settings,
            "search-engine",
            name
        ));
        profile.changed();
        profile.flush().unwrap();
        drop(profile);
        let profile = Profile::open(directory.path().to_owned()).unwrap();
        assert_eq!(
            settings::value(&profile.data.settings, "search-engine").as_deref(),
            Some(name)
        );
        assert_eq!(
            resolve("blue sky", &profile.data.settings.search_template),
            expected
        );
    }
    assert_eq!(SEARCH_ENGINES.len(), 7); // Six original choices and legacy Wikipedia.
}

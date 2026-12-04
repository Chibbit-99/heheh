use scterra::release_notes::historical_release_notes;

#[test]
fn bundled_historical_notes_match_the_original_snapshot() {
    // Git can check text files out with CRLF on Windows; compare the original
    // content rather than the checkout's platform-specific line endings.
    let text = include_str!("../assets/release_notes.json").replace("\r\n", "\n");
    let actual = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    let expected: [u8; 32] = [
        0xb9, 0xcb, 0xdc, 0xbd, 0xba, 0xa9, 0xb2, 0xb7, 0xd7, 0x61, 0x92, 0x42, 0x02, 0x29, 0x89,
        0x41, 0x9c, 0x3e, 0x39, 0xf4, 0xa5, 0xf2, 0x3c, 0x8e, 0x56, 0x08, 0xf8, 0x64, 0x93, 0x7e,
        0x76, 0x42,
    ];
    assert_eq!(actual.as_ref(), expected);
    let notes = historical_release_notes();
    assert_eq!(notes.len(), 23);
    assert_eq!(
        notes
            .iter()
            .map(|release| release.items.len())
            .sum::<usize>(),
        248
    );
    assert_eq!(notes.first().unwrap().version, "1.0.4");
    assert_eq!(notes.last().unwrap().version, "0.5.3");
    assert!(std::ptr::eq(notes, historical_release_notes()));
}

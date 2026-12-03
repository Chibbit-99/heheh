use scterra::site_icon_validation::{MAX_ICON_BYTES, SiteIconFormat, inspect_site_icon};

fn ico_fixture() -> [u8; 23] {
    let mut bytes = [0; 23];
    bytes[2] = 1; // icon
    bytes[4] = 1; // one directory entry
    bytes
}

#[test]
fn supported_signatures_map_to_fixed_raster_mime_types() {
    let ico = ico_fixture();
    let cases: &[(&[u8], SiteIconFormat, &str)] = &[
        (b"\x89PNG\r\n\x1a\n", SiteIconFormat::Png, "image/png"),
        (&ico, SiteIconFormat::Ico, "image/x-icon"),
        (b"GIF87a", SiteIconFormat::Gif, "image/gif"),
        (b"GIF89a", SiteIconFormat::Gif, "image/gif"),
        (b"\xff\xd8\xff\xe0", SiteIconFormat::Jpeg, "image/jpeg"),
        (b"RIFF\x0e\0\0\0WEBP", SiteIconFormat::Webp, "image/webp"),
    ];
    for &(bytes, format, mime) in cases {
        assert_eq!(inspect_site_icon(bytes), Some(format));
        assert_eq!(format.mime_type(), mime);
    }
}

#[test]
fn refuses_text_markup_and_unrelated_binary() {
    for bytes in [
        b"".as_slice(),
        b"not an image",
        b"<svg xmlns='http://www.w3.org/2000/svg'></svg>",
        b"<?xml version='1.0'?><svg/>",
        b"<!doctype html><title>Not an icon</title>",
        b"%PDF-1.7",
        b"RIFF\x01\0\0\0WAVE",
        b"\x89PNGx\r\n\x1a\n",
        b"junkGIF89a",
    ] {
        assert_eq!(inspect_site_icon(bytes), None);
    }
}

#[test]
fn rejects_incomplete_signatures_and_ico_directories() {
    let mut ico = ico_fixture();
    for incomplete in [
        b"\x89PNG\r\n\x1a".as_slice(),
        b"GIF89",
        b"\xff\xd8",
        b"RIFF\0\0\0\0WEB",
        &ico[..22],
        &ico[..4],
    ] {
        assert_eq!(inspect_site_icon(incomplete), None);
    }
    ico[4] = 0;
    assert_eq!(inspect_site_icon(&ico), None);
    ico[4] = 2;
    assert_eq!(inspect_site_icon(&ico), None);
    ico[2] = 2; // cursor, not an icon
    assert_eq!(inspect_site_icon(&ico), None);
}

#[test]
fn accepts_the_size_limit_without_accepting_one_extra_byte() {
    let mut bytes = vec![0; MAX_ICON_BYTES];
    bytes[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    assert_eq!(inspect_site_icon(&bytes), Some(SiteIconFormat::Png));
    bytes.push(0);
    assert_eq!(inspect_site_icon(&bytes), None);
}

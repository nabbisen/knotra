//! RFC-068 D5 follow-up: the Flatpak manifest installs one 512×512 PNG icon
//! rendered from the owner's own SVG artwork. The render step (`rsvg-convert`)
//! can add chunks a plain PNG viewer ignores but which still bulk up and
//! fingerprint the file (a background-colour hint, a timestamp, a text
//! comment) — this keeps the tracked file to just the image.

use std::fs;
use std::path::Path;

const REPO_RELATIVE_PATH: &str =
    "packaging/linux/icons/hicolor/512x512/apps/io.github.nabbisen.knotra.png";

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

fn read_icon() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join(REPO_RELATIVE_PATH);
    fs::read(&path).unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()))
}

/// The chunk type of every chunk in the file, in order — plain byte
/// walking (length, 4-byte type, data, 4-byte CRC), not an image library,
/// since the point is to see exactly what bytes are there.
fn chunk_types(bytes: &[u8]) -> Vec<String> {
    assert_eq!(
        bytes.get(..8),
        Some(&PNG_SIGNATURE[..]),
        "{REPO_RELATIVE_PATH} does not start with the PNG signature"
    );
    let mut pos = 8;
    let mut kinds = Vec::new();
    while pos < bytes.len() {
        let length_bytes = bytes.get(pos..pos + 4).unwrap_or_else(|| {
            panic!("{REPO_RELATIVE_PATH} is truncated mid-chunk-length at byte {pos}")
        });
        let length = u32::from_be_bytes(length_bytes.try_into().unwrap()) as usize;
        let kind_bytes = bytes.get(pos + 4..pos + 8).unwrap_or_else(|| {
            panic!("{REPO_RELATIVE_PATH} is truncated mid-chunk-type at byte {pos}")
        });
        let kind = std::str::from_utf8(kind_bytes)
            .unwrap_or_else(|_| {
                panic!("{REPO_RELATIVE_PATH} has a non-ASCII chunk type at byte {pos}")
            })
            .to_owned();
        pos += 8 + length + 4;
        kinds.push(kind);
    }
    assert_eq!(
        pos,
        bytes.len(),
        "{REPO_RELATIVE_PATH}'s last chunk does not end exactly at the file's end"
    );
    kinds
}

#[test]
fn icon_512_is_exactly_512_by_512() {
    let bytes = read_icon();
    assert_eq!(
        bytes.get(..8),
        Some(&PNG_SIGNATURE[..]),
        "{REPO_RELATIVE_PATH} does not start with the PNG signature"
    );
    let ihdr_data = bytes
        .get(16..24)
        .unwrap_or_else(|| panic!("{REPO_RELATIVE_PATH} is too short to hold an IHDR chunk"));
    let width = u32::from_be_bytes(ihdr_data[0..4].try_into().unwrap());
    let height = u32::from_be_bytes(ihdr_data[4..8].try_into().unwrap());
    assert_eq!(
        (width, height),
        (512, 512),
        "{REPO_RELATIVE_PATH} is {width}x{height}, not the 512x512 the Flatpak manifest expects"
    );
}

#[test]
fn icon_512_carries_only_the_image() {
    let bytes = read_icon();
    let kinds = chunk_types(&bytes);

    assert_eq!(
        kinds.first().map(String::as_str),
        Some("IHDR"),
        "{REPO_RELATIVE_PATH}'s first chunk is not IHDR: {kinds:?}"
    );
    assert_eq!(
        kinds.last().map(String::as_str),
        Some("IEND"),
        "{REPO_RELATIVE_PATH}'s last chunk is not IEND (nothing may follow it): {kinds:?}"
    );
    for kind in &kinds[1..kinds.len() - 1] {
        assert_eq!(
            kind, "IDAT",
            "{REPO_RELATIVE_PATH} carries a chunk other than IHDR/IDAT/IEND: {kinds:?} - \
             strip it (e.g. a background-colour, timestamp or text chunk the renderer added)"
        );
    }
}

//! The details a camera or phone hides in a picture's file (ADR-0090): where it was taken (a GPS
//! position), the camera or phone, a name, the time and more, in EXIF, XMP and IPTC records, PNG
//! text chunks, a JPEG's comments, thumbnails and pictures appended after it. A picture added to a
//! case would carry them into every report and export, so they are taken out when it is added,
//! unless the person chooses to keep the file as it is.
//!
//! Taken out at the level of the file's own parts, never by drawing the picture again: what the
//! picture shows stays byte for byte as it was (a JPEG's compressed scans, a PNG's image data).
//! Kept: what draws the picture and its colours (a JPEG's frame, tables and scans, its JFIF and
//! Adobe colour records and its ICC colour profile; a PNG's header, palette, image data,
//! transparency and colour chunks), and a JPEG's orientation, written again as the only entry
//! of a new EXIF record, so a photo taken sideways still shows upright.
//!
//! `lib/pictureClean.ts` does the same, byte for byte: the tests of both clean the same files to
//! the same bytes (`tests/fixtures/pictures`).

use serde::{Deserialize, Serialize};

use super::PictureFormat;

/// What a picture's file held besides the picture, in the order the app names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HiddenKind {
    /// Where it was taken: a GPS position, or a place's name.
    Location,
    /// The camera or phone: its make, model, lens or serial number.
    Camera,
    /// A name: of its author, its owner, or in its copyright.
    Author,
    /// Anything else the file keeps besides the picture (the time, the software, a thumbnail).
    Other,
}

/// A picture's file without its hidden details, and what it held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    pub bytes: Vec<u8>,
    /// In the order of [`HiddenKind`], each once; never empty.
    pub found: Vec<HiddenKind>,
}

/// The file without its hidden details; `None` when it holds none (it is kept as it is).
pub fn clean(bytes: &[u8], format: PictureFormat) -> Option<Cleaned> {
    let mut found = Found::default();
    let out = match format {
        PictureFormat::Jpeg => clean_jpeg(bytes, &mut found),
        PictureFormat::Png => clean_png(bytes, &mut found),
    };
    let found = found.list();
    (!found.is_empty()).then_some(Cleaned { bytes: out, found })
}

#[derive(Default)]
struct Found([bool; 4]);

impl Found {
    fn add(&mut self, k: HiddenKind) {
        self.0[k as usize] = true;
    }

    fn list(&self) -> Vec<HiddenKind> {
        [
            HiddenKind::Location,
            HiddenKind::Camera,
            HiddenKind::Author,
            HiddenKind::Other,
        ]
        .into_iter()
        .filter(|k| self.0[*k as usize])
        .collect()
    }
}

fn starts(b: &[u8], prefix: &[u8]) -> bool {
    b.len() >= prefix.len() && &b[..prefix.len()] == prefix
}

fn contains(b: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && b.windows(needle.len()).any(|w| w == needle)
}

// ---- JPEG ------------------------------------------------------------------------------

const EXIF: &[u8] = b"Exif\0\0";

/// The EXIF record a cleaned JPEG keeps: one entry, its orientation (big-endian TIFF).
fn orientation_segment(o: u16) -> Vec<u8> {
    let mut s = vec![0xFF, 0xE1, 0x00, 0x22];
    s.extend_from_slice(EXIF);
    s.extend_from_slice(b"MM\x00\x2A\x00\x00\x00\x08");
    s.extend_from_slice(&[0x00, 0x01]);
    s.extend_from_slice(&[0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01]);
    s.extend_from_slice(&o.to_be_bytes());
    s.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    s
}

fn clean_jpeg(b: &[u8], found: &mut Found) -> Vec<u8> {
    let n = b.len();
    let mut out = Vec::with_capacity(n);
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut i = 2;
    let mut exif_seen = false;
    let mut ended = false;
    while i < n {
        if b[i] != 0xFF {
            // Bytes where a part should start: not the picture's.
            found.add(HiddenKind::Other);
            while i < n && b[i] != 0xFF {
                i += 1;
            }
            continue;
        }
        while i + 1 < n && b[i + 1] == 0xFF {
            i += 1;
        }
        if i + 1 >= n {
            found.add(HiddenKind::Other);
            i = n;
            break;
        }
        let m = b[i + 1];
        if m == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            i += 2;
            ended = true;
            break;
        }
        if (0xD0..=0xD8).contains(&m) || m == 0x01 {
            out.extend_from_slice(&[0xFF, m]);
            i += 2;
            continue;
        }
        if m == 0x00 || i + 4 > n {
            found.add(HiddenKind::Other);
            i = if m == 0x00 { i + 2 } else { n };
            continue;
        }
        let len = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        if len < 2 {
            found.add(HiddenKind::Other);
            i = n;
            break;
        }
        let end = (i + 2 + len).min(n);
        let payload = &b[(i + 4).min(end)..end];
        let keep = match m {
            // JFIF without a thumbnail (one would show the picture as taken, uncropped).
            0xE0 => {
                starts(payload, b"JFIF\0")
                    && len == 16
                    && payload.get(12) == Some(&0)
                    && payload.get(13) == Some(&0)
            }
            0xE2 => starts(payload, b"ICC_PROFILE\0"),
            0xEE => starts(payload, b"Adobe"),
            0xE1 => {
                if starts(payload, EXIF) {
                    let info = read_exif(&payload[EXIF.len()..]);
                    for k in &info.kinds {
                        found.add(*k);
                    }
                    if !exif_seen && let Some(o) = info.orientation.filter(|o| (2..=8).contains(o))
                    {
                        out.extend_from_slice(&orientation_segment(o));
                    }
                    exif_seen = true;
                } else {
                    xmp_kinds(payload, found);
                }
                false
            }
            0xED => {
                iptc_kinds(payload, found);
                false
            }
            0xE3..=0xEF | 0xFE => false,
            _ => true,
        };
        if keep {
            out.extend_from_slice(&b[i..end]);
        } else if !(m == 0xE1 && starts(payload, EXIF)) {
            // An EXIF record counts by what it holds: its orientation alone is no hidden detail.
            found.add(HiddenKind::Other);
        }
        i = end;
        if m == 0xDA {
            // The compressed scan runs to the next marker that is neither a stuffed byte nor a
            // restart.
            let mut j = i;
            while j < n {
                if b[j] == 0xFF
                    && j + 1 < n
                    && (b[j + 1] == 0x00 || (0xD0..=0xD7).contains(&b[j + 1]))
                {
                    j += 2;
                } else if b[j] == 0xFF {
                    break;
                } else {
                    j += 1;
                }
            }
            out.extend_from_slice(&b[i..j]);
            i = j;
        }
    }
    if ended && i < n {
        // Pictures and records appended after the end of the picture (a phone's second picture,
        // a depth map, its own EXIF).
        found.add(HiddenKind::Other);
    }
    out
}

/// What an EXIF record (from its TIFF header on) holds: its kinds of details, and the picture's
/// orientation when it gives one.
struct ExifInfo {
    kinds: Vec<HiddenKind>,
    orientation: Option<u16>,
}

fn read_exif(t: &[u8]) -> ExifInfo {
    let mut f = Found::default();
    let mut orientation = None;
    let le = match t.get(..4) {
        Some(b"II\x2A\x00") => true,
        Some(b"MM\x00\x2A") => false,
        _ => {
            return ExifInfo {
                kinds: vec![HiddenKind::Other],
                orientation: None,
            };
        }
    };
    let u16_at = |at: usize| -> Option<u16> {
        let x: [u8; 2] = t.get(at..at + 2)?.try_into().ok()?;
        Some(if le {
            u16::from_le_bytes(x)
        } else {
            u16::from_be_bytes(x)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let x: [u8; 4] = t.get(at..at + 4)?.try_into().ok()?;
        Some(if le {
            u32::from_le_bytes(x)
        } else {
            u32::from_be_bytes(x)
        })
    };
    // The entries of the directory at `at` (tag, type, count, the value's place), and the
    // offset of the next directory; `None` when it is not inside the record.
    type Entry = (u16, u16, u32, usize);
    let ifd = |at: usize| -> Option<(Vec<Entry>, u32)> {
        let count = usize::from(u16_at(at)?);
        let mut entries = Vec::with_capacity(count);
        for k in 0..count {
            let e = at + 2 + 12 * k;
            entries.push((u16_at(e)?, u16_at(e + 2)?, u32_at(e + 4)?, e + 8));
        }
        Some((entries, u32_at(at + 2 + 12 * count)?))
    };
    let Some((ifd0, next)) = u32_at(4).and_then(|at| ifd(at as usize)) else {
        return ExifInfo {
            kinds: vec![HiddenKind::Other],
            orientation: None,
        };
    };
    if next != 0 {
        // A second directory: a thumbnail of the picture as taken.
        f.add(HiddenKind::Other);
    }
    for &(tag, kind, count, value) in &ifd0 {
        match tag {
            0x0112 if kind == 3 && count == 1 => orientation = u16_at(value),
            0x010F | 0x0110 => f.add(HiddenKind::Camera),
            0x013B | 0x8298 | 0x9C9D => f.add(HiddenKind::Author),
            0x8825 => {
                let gps = u32_at(value).and_then(|at| ifd(at as usize));
                match gps {
                    Some((entries, _)) => {
                        if entries.iter().any(|e| e.0 == 0x0002 || e.0 == 0x0004) {
                            f.add(HiddenKind::Location);
                        }
                        f.add(HiddenKind::Other);
                    }
                    // A position that cannot be read may still be one.
                    None => f.add(HiddenKind::Location),
                }
            }
            0x8769 => {
                if let Some((entries, _)) = u32_at(value).and_then(|at| ifd(at as usize)) {
                    for e in entries {
                        match e.0 {
                            0xA430 => f.add(HiddenKind::Author),
                            0xA431 | 0xA433 | 0xA434 | 0xA435 => f.add(HiddenKind::Camera),
                            _ => {}
                        }
                    }
                }
                f.add(HiddenKind::Other);
            }
            0x0112 => f.add(HiddenKind::Other),
            _ => f.add(HiddenKind::Other),
        }
    }
    ExifInfo {
        kinds: f.list(),
        orientation,
    }
}

/// The kinds of details XMP text names (it is text: its properties are found by their names).
fn xmp_kinds(x: &[u8], found: &mut Found) {
    const LOCATION: [&[u8]; 6] = [
        b"GPSLatitude",
        b"GPSLongitude",
        b"photoshop:City",
        b"Iptc4xmpCore:Location",
        b"LocationCreated",
        b"LocationShown",
    ];
    const CAMERA: [&[u8]; 6] = [
        b"tiff:Make",
        b"tiff:Model",
        b"aux:SerialNumber",
        b"aux:Lens",
        b"exifEX:LensModel",
        b"exifEX:BodySerialNumber",
    ];
    const AUTHOR: [&[u8]; 6] = [
        b"dc:creator",
        b"dc:rights",
        b"tiff:Artist",
        b"photoshop:Author",
        b"xmpRights:Owner",
        b"Iptc4xmpCore:CreatorContactInfo",
    ];
    for (names, kind) in [
        (&LOCATION, HiddenKind::Location),
        (&CAMERA, HiddenKind::Camera),
        (&AUTHOR, HiddenKind::Author),
    ] {
        if names.iter().any(|n| contains(x, n)) {
            found.add(kind);
        }
    }
    found.add(HiddenKind::Other);
}

/// The kinds of details an IPTC record (inside a JPEG's Photoshop segment) names by its datasets.
fn iptc_kinds(x: &[u8], found: &mut Found) {
    // 2:80 by-line, 2:116 copyright; 2:90 city, 2:92 sub-location, 2:95 province, 2:101 country.
    if contains(x, &[0x1C, 0x02, 0x50]) || contains(x, &[0x1C, 0x02, 0x74]) {
        found.add(HiddenKind::Author);
    }
    if [0x5A, 0x5C, 0x5F, 0x65]
        .iter()
        .any(|&d| contains(x, &[0x1C, 0x02, d]))
    {
        found.add(HiddenKind::Location);
    }
    found.add(HiddenKind::Other);
}

// ---- PNG -------------------------------------------------------------------------------

/// The PNG chunks that draw the picture and its colours.
const PNG_KEEP: [&[u8; 4]; 16] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB",
    b"cICP", b"mDCV", b"cLLI", b"bKGD", b"hIST", b"pHYs",
];

fn clean_png(b: &[u8], found: &mut Found) -> Vec<u8> {
    let n = b.len();
    let mut out = Vec::with_capacity(n);
    out.extend_from_slice(&b[..8.min(n)]);
    let mut i = 8;
    let mut ended = false;
    while i + 8 <= n {
        let len = u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
        let kind: &[u8] = &b[i + 4..i + 8];
        let end = i.saturating_add(12).saturating_add(len).min(n);
        let data = &b[(i + 8).min(end)..(i + 8 + len).min(end)];
        // A chunk the picture needs, or one named as needed (an upper-case first letter) that
        // this list does not know: a viewer cannot draw the picture without it.
        let keep = PNG_KEEP.iter().any(|k| &k[..] == kind) || kind[0].is_ascii_uppercase();
        if keep {
            out.extend_from_slice(&b[i..end]);
        } else {
            match kind {
                b"eXIf" => {
                    for k in read_exif(data).kinds {
                        found.add(k);
                    }
                }
                b"tEXt" | b"zTXt" | b"iTXt" => text_kinds(kind, data, found),
                _ => {}
            }
            found.add(HiddenKind::Other);
        }
        i = end;
        if kind == b"IEND" {
            ended = true;
            break;
        }
    }
    if i < n && (ended || i + 8 > n) {
        // Bytes after the end of the picture, or a part too short to be a chunk.
        found.add(HiddenKind::Other);
    }
    out
}

/// The kinds of details a PNG text chunk names: XMP by its properties, else by its keyword.
fn text_kinds(kind: &[u8], data: &[u8], found: &mut Found) {
    let key_end = data.iter().position(|&c| c == 0).unwrap_or(data.len());
    let key = &data[..key_end];
    if key == b"XML:com.adobe.xmp" {
        // An iTXt chunk's text, when not compressed: keyword, NUL, the compression flag, …
        if kind == b"iTXt" && data.get(key_end + 1) == Some(&0) {
            xmp_kinds(&data[key_end..], found);
        }
    } else if [&b"Author"[..], b"Artist", b"Copyright", b"Owner"]
        .iter()
        .any(|k| key.eq_ignore_ascii_case(k))
    {
        found.add(HiddenKind::Author);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use HiddenKind::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/pictures")
                .join(name),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    /// Each picture with hidden details cleans to the file beside it (`*.clean.*`), which the
    /// fixtures' script checked: the same pixels, no EXIF but the orientation, no XMP, IPTC,
    /// comments, text chunks or appended pictures. The UI's cleaner gives the same bytes.
    #[test]
    fn cleans_the_fixtures_to_their_clean_files() {
        for (name, clean_name, format, kinds) in [
            (
                "phone.jpg",
                "phone.clean.jpg",
                PictureFormat::Jpeg,
                vec![Location, Camera, Author, Other],
            ),
            (
                "progressive.jpg",
                "progressive.clean.jpg",
                PictureFormat::Jpeg,
                vec![Location, Camera, Other],
            ),
            (
                "screenshot.png",
                "screenshot.clean.png",
                PictureFormat::Png,
                vec![Location, Camera, Author, Other],
            ),
        ] {
            let c =
                clean(&fixture(name), format).unwrap_or_else(|| panic!("{name}: nothing found"));
            if std::env::var_os("CT_WRITE_PICTURE_FIXTURES").is_some() {
                let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures/pictures");
                std::fs::write(dir.join(clean_name), &c.bytes).unwrap();
            }
            assert_eq!(c.found, kinds, "{name}");
            assert!(c.bytes == fixture(clean_name), "{name}: not its clean file");
            // A clean file holds nothing more, and is kept as it is.
            assert_eq!(clean(&c.bytes, format), None, "{clean_name}");
        }
    }

    #[test]
    fn a_picture_without_hidden_details_is_kept_as_it_is() {
        for (name, format) in [
            ("plain.jpg", PictureFormat::Jpeg),
            ("plain.png", PictureFormat::Png),
            ("upright.jpg", PictureFormat::Jpeg),
        ] {
            assert_eq!(clean(&fixture(name), format), None, "{name}");
        }
        // The header the case checks pictures by reads the same after cleaning.
        let c = clean(&fixture("phone.jpg"), PictureFormat::Jpeg).unwrap();
        assert_eq!(
            super::super::picture_header(&c.bytes),
            super::super::picture_header(&fixture("phone.jpg"))
        );
    }

    /// The orientation survives as the only entry of a new EXIF record, so a phone's photo taken
    /// sideways still shows upright; the GPS position, the camera and the name do not.
    #[test]
    fn keeps_only_the_orientation() {
        let c = clean(&fixture("phone.jpg"), PictureFormat::Jpeg).unwrap();
        let seg = orientation_segment(6);
        assert!(contains(&c.bytes, &seg));
        for gone in [
            &b"FixtureCam"[..],
            b"FixturePhone",
            b"Fixture Artist",
            b"GPS",
            b"xmp",
            b"Fixture comment",
        ] {
            assert!(
                contains(&fixture("phone.jpg"), gone),
                "{gone:?} not in the fixture"
            );
            assert!(!contains(&c.bytes, gone), "{gone:?} left in");
        }
        let info = read_exif(&seg[10..]);
        assert_eq!((info.kinds, info.orientation), (vec![], Some(6)));
    }

    #[test]
    fn damaged_or_odd_files_never_fail() {
        let jpeg = fixture("phone.jpg");
        let png = fixture("screenshot.png");
        for cut in [3, 10, 40, jpeg.len() / 2, jpeg.len() - 1] {
            let _ = clean(&jpeg[..cut], PictureFormat::Jpeg);
        }
        for cut in [8, 12, 30, png.len() / 2, png.len() - 1] {
            let _ = clean(&png[..cut], PictureFormat::Png);
        }
        // An EXIF record whose directory points outside it says nothing it can be trusted on.
        assert_eq!(read_exif(b"MM\x00\x2A\xFF\xFF\xFF\xFF").kinds, vec![Other]);
        assert_eq!(read_exif(b"nonsense").kinds, vec![Other]);
    }
}

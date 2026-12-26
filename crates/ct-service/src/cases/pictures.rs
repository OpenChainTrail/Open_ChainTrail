//! A case's pictures (ADR-0075): snips of a saved trace's views, and pictures the investigator
//! supplied (an exchange's reply, for example).
//!
//! Each picture is a file `pictures/<id>.png` (or `.jpg`), written once, and a record in
//! `case.json` with its SHA-256 fingerprint. The fingerprint is checked every time the file is
//! read: a file whose bytes no longer give it is never handed out. Nothing here changes a kept
//! file: a crop is kept as an area, applied where the picture is shown or printed.
//!
//! The words with a snip are the app's caption (`shows`, written from the record when it was
//! taken) and the investigator's own (`words`), always shown as theirs. A supplied picture has
//! only the investigator's words.
//!
//! The details a camera or phone hides in a file (where it was taken, the camera, a name: EXIF,
//! XMP, IPTC, PNG text) are taken out when a picture is added or imported, unless the person
//! chose to keep the file as it is (`clean`, ADR-0090). The fingerprint is of the file as kept,
//! the one shown, printed and exported; the file as added keeps its own in `hidden`.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{
    ActivityEntry, ActivityKind, CaseFile, CaseStore, check_text, check_trace_id, conflict, now,
};
use crate::error::{ErrorKind, Result, ServiceError};
use crate::fsutil::write_atomic_no_backup;

mod clean;
pub use clean::HiddenKind;

/// Most pictures in one case.
pub const MAX_PICTURES: usize = 300;
/// Largest picture file (bytes).
pub const MAX_PICTURE_BYTES: usize = 10 * 1024 * 1024;
/// Widest or tallest picture (pixels).
pub const MAX_PICTURE_SIDE: u32 = 8_000;
/// Longest caption the app writes for a snip (characters).
pub const MAX_SHOWS: usize = 400;
/// Longest words of the investigator's on a picture (characters).
pub const MAX_PICTURE_WORDS: usize = 2_000;
/// Most points a snip records as in view.
pub const MAX_PICTURE_POINTS: usize = 500;
/// Longest id of a point in view.
const MAX_POINT_ID: usize = 200;
/// Smallest crop (pixels a side).
const MIN_CROP: u32 = 8;

/// The tabs of a trace's board a snip can be taken of (`lib/boardView.ts`).
const VIEWS: [&str; 6] = ["story", "graph", "route", "river", "space", "timeline"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureKind {
    /// A snip of a saved trace's view.
    View,
    /// A picture the investigator added to the case.
    Supplied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureFormat {
    Png,
    Jpeg,
}

impl PictureFormat {
    fn extension(self) -> &'static str {
        match self {
            PictureFormat::Png => "png",
            PictureFormat::Jpeg => "jpg",
        }
    }
}

/// The part of a picture shown and printed, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureCrop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A picture as `case.json` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CasePicture {
    /// `p1`, `p2`, …: never reused in a case; the file `pictures/<id>.<png|jpg>`.
    pub id: String,
    pub kind: PictureKind,
    /// The saved trace a snip is of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<String>,
    /// The tab it was taken of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// The lead chosen when it was taken (its index in the trace's leads, or in the followed
    /// trace's when `follow` is set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<usize>,
    /// The lead chosen is one of a trace followed on from a point of this one (ADR-0074): its
    /// number on the board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<u32>,
    /// The points in view, by their ids on the board's graph.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<String>,
    /// The app's caption, written from this record when it was taken (empty for a supplied one).
    #[serde(default)]
    pub shows: String,
    /// The investigator's own words (what a supplied picture shows: required for one).
    #[serde(default)]
    pub words: String,
    pub taken_at: u64,
    pub format: PictureFormat,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    /// SHA-256 of the file, lowercase hex.
    pub sha256: String,
    /// Kept, but not printed in the reports.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left_out: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<PictureCrop>,
    /// Moved by the investigator to "Your pictures" at the end of the trace's part.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
    /// The investigator's place for it in its part (1 first), once they ordered the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<u32>,
    /// The details a camera or phone hid in the file as added (ADR-0090). Absent: it held none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<HiddenDetails>,
}

/// What a picture's file held besides the picture when it was added, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenDetails {
    /// What it held, in the order of [`HiddenKind`].
    pub found: Vec<HiddenKind>,
    /// Kept in the file, by the choice of the person who added it; else they were taken out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// SHA-256 of the file as added, before they were taken out (`sha256` is of the file as
    /// kept): whoever holds the original can show the two belong together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CasePictureAddRequest {
    pub id: String,
    pub kind: PictureKind,
    #[serde(default)]
    pub trace: Option<String>,
    #[serde(default)]
    pub view: Option<String>,
    #[serde(default)]
    pub lead: Option<usize>,
    #[serde(default)]
    pub follow: Option<u32>,
    #[serde(default)]
    pub points: Vec<String>,
    #[serde(default)]
    pub shows: String,
    #[serde(default)]
    pub words: String,
    /// When it was taken (a snip kept in the window before its trace was saved keeps its time);
    /// absent: now. Never later than now.
    #[serde(default)]
    pub taken_at: Option<u64>,
    /// The picture's file, base64 (RFC 4648 with padding).
    pub data: String,
    /// Keep the file as it is, with the details a camera or phone hides in it (ADR-0090): only
    /// when the person ticks it. Without it they are taken out.
    #[serde(default)]
    pub keep_details: bool,
}

/// Change a picture's words, whether it is printed, its crop, or its part.
#[derive(Debug, Clone, Deserialize)]
pub struct CasePictureUpdateRequest {
    pub id: String,
    pub picture: String,
    #[serde(default)]
    pub words: Option<String>,
    /// The words the editor started from; refused if the stored ones differ.
    #[serde(default)]
    pub previous_words: Option<String>,
    #[serde(default)]
    pub left_out: Option<bool>,
    #[serde(default)]
    pub crop: Option<PictureCrop>,
    /// Shows the whole picture again (takes the crop away).
    #[serde(default)]
    pub whole: bool,
    #[serde(default)]
    pub own: Option<bool>,
}

/// The investigator's order for the pictures of one part: each listed one takes its place.
#[derive(Debug, Clone, Deserialize)]
pub struct CasePicturesOrderRequest {
    pub id: String,
    pub pictures: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CasePictureIdRequest {
    pub id: String,
    pub picture: String,
}

/// A picture's file, handed out only when its bytes give its fingerprint.
#[derive(Debug, Clone, Serialize)]
pub struct PictureImageView {
    pub picture: String,
    pub format: PictureFormat,
    pub sha256: String,
    /// The file, base64; absent when it could not be read or no longer gives its fingerprint.
    pub data: Option<String>,
    /// Why it is absent, in words.
    pub problem: Option<String>,
}

pub(super) fn check_picture_id(id: &str) -> Result<()> {
    let ok = id.len() >= 2
        && id.len() <= 10
        && id.starts_with('p')
        && id[1..].bytes().all(|b| b.is_ascii_digit())
        && !id[1..].starts_with('0');
    if ok {
        Ok(())
    } else {
        Err(ServiceError::invalid(format!("not a picture id: {id:?}")))
    }
}

/// Decodes standard base64 with padding; anything else is refused.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let b = text.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (i, chunk) in b.chunks(4).enumerate() {
        let last = i == b.len() / 4 - 1;
        let pad = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &chunk[..4 - pad] {
            n = (n << 6) | value(c)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(out)
}

/// The picture's kind and size, read from its own header: a PNG's IHDR, a JPEG's frame header.
pub fn picture_header(bytes: &[u8]) -> Option<(PictureFormat, u32, u32)> {
    const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() >= 24 && bytes[..8] == PNG && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some((PictureFormat::Png, w, h));
    }
    if bytes.len() >= 4 && bytes[0] == 0xff && bytes[1] == 0xd8 {
        let mut i = 2;
        while i + 4 <= bytes.len() {
            if bytes[i] != 0xff {
                return None;
            }
            let marker = bytes[i + 1];
            if marker == 0xff {
                i += 1;
                continue;
            }
            // Markers with no length: restart markers, a lone start of image.
            if (0xd0..=0xd8).contains(&marker) || marker == 0x01 {
                i += 2;
                continue;
            }
            let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
            if len < 2 {
                return None;
            }
            let frame = (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc);
            if frame {
                if i + 9 > bytes.len() {
                    return None;
                }
                let h = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
                let w = u32::from(u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]));
                return Some((PictureFormat::Jpeg, w, h));
            }
            i += 2 + len;
        }
    }
    None
}

/// The file's bytes checked: a PNG or JPEG, not too large; its kind and size from its header.
fn check_file(bytes: &[u8]) -> Result<(PictureFormat, u32, u32)> {
    if bytes.len() > MAX_PICTURE_BYTES {
        return Err(ServiceError::invalid(format!(
            "This picture is too large (at most {} MB).",
            MAX_PICTURE_BYTES / (1024 * 1024)
        )));
    }
    let Some((format, w, h)) = picture_header(bytes) else {
        return Err(ServiceError::invalid(
            "This is not a PNG or JPEG picture (only those can be kept in a case).",
        ));
    };
    if w == 0 || h == 0 || w > MAX_PICTURE_SIDE || h > MAX_PICTURE_SIDE {
        return Err(ServiceError::invalid(format!(
            "This picture is {w} × {h} pixels; a case keeps pictures of at most {MAX_PICTURE_SIDE} pixels a side."
        )));
    }
    Ok((format, w, h))
}

fn check_crop(c: &PictureCrop, w: u32, h: u32) -> Result<PictureCrop> {
    let inside = c.width >= MIN_CROP
        && c.height >= MIN_CROP
        && c.x.checked_add(c.width).is_some_and(|r| r <= w)
        && c.y.checked_add(c.height).is_some_and(|b| b <= h);
    if inside {
        Ok(*c)
    } else {
        Err(ServiceError::invalid(
            "That part is not inside the picture, or is too small to see.",
        ))
    }
}

/// The record's fields checked as the request gives them (not the file).
fn check_record(case: &CaseFile, req: &CasePictureAddRequest) -> Result<CasePicture> {
    let words = check_text(
        "words on the picture",
        req.words.trim(),
        MAX_PICTURE_WORDS,
        true,
    )?;
    let mut p = CasePicture {
        id: String::new(),
        kind: req.kind,
        trace: None,
        view: None,
        lead: None,
        follow: None,
        points: Vec::new(),
        shows: String::new(),
        words,
        taken_at: 0,
        format: PictureFormat::Png,
        width: 0,
        height: 0,
        bytes: 0,
        sha256: String::new(),
        left_out: false,
        crop: None,
        own: false,
        place: None,
        hidden: None,
    };
    match req.kind {
        PictureKind::Supplied => {
            if req.trace.is_some()
                || req.view.is_some()
                || req.lead.is_some()
                || req.follow.is_some()
                || !req.points.is_empty()
                || !req.shows.trim().is_empty()
            {
                return Err(ServiceError::invalid(
                    "A supplied picture has only your words; it is not a snip of a trace.",
                ));
            }
            if p.words.is_empty() {
                return Err(ServiceError::invalid(
                    "Say what the picture shows, in your words.",
                ));
            }
        }
        PictureKind::View => {
            let trace = req
                .trace
                .as_deref()
                .ok_or_else(|| ServiceError::invalid("A snip names the saved trace it is of."))?;
            check_trace_id(trace)?;
            let entry = case.traces.iter().find(|t| t.id == trace).ok_or_else(|| {
                ServiceError::new(
                    ErrorKind::NotFound,
                    format!("The case has no saved trace {trace}."),
                )
            })?;
            let view = req.view.as_deref().unwrap_or("");
            if !VIEWS.contains(&view) {
                return Err(ServiceError::invalid(format!(
                    "not a view of a trace: {view:?}"
                )));
            }
            if let Some(n) = req.follow
                && !(2..=99).contains(&n)
            {
                return Err(ServiceError::invalid(format!(
                    "not a followed trace's number: {n}"
                )));
            }
            if let Some(l) = req.lead
                && req.follow.is_none()
                && l >= entry.leads
            {
                return Err(ServiceError::invalid(format!(
                    "Saved trace {trace} has {} leads; there is no lead {}.",
                    entry.leads,
                    l + 1
                )));
            }
            if req.follow.is_some() && req.lead.is_none() {
                return Err(ServiceError::invalid(
                    "A snip of a followed trace names its lead.",
                ));
            }
            if req.points.len() > MAX_PICTURE_POINTS {
                return Err(ServiceError::invalid(format!(
                    "A snip records at most {MAX_PICTURE_POINTS} points in view."
                )));
            }
            let mut points: Vec<String> = Vec::with_capacity(req.points.len());
            for id in &req.points {
                let ok = !id.is_empty()
                    && id.len() <= MAX_POINT_ID
                    && id.chars().all(|c| c.is_ascii_graphic());
                if !ok {
                    return Err(ServiceError::invalid("not a point's id"));
                }
                if !points.contains(id) {
                    points.push(id.clone());
                }
            }
            let shows = check_text("caption", req.shows.trim(), MAX_SHOWS, false)?;
            if shows.is_empty() {
                return Err(ServiceError::invalid("A snip has the app's caption."));
            }
            p.trace = Some(trace.to_string());
            p.view = Some(view.to_string());
            p.lead = req.lead;
            p.follow = req.follow;
            p.points = points;
            p.shows = shows;
        }
    }
    let t = now();
    p.taken_at = match req.taken_at {
        Some(at) if at > t + 60 => {
            return Err(ServiceError::invalid(
                "A picture cannot be taken in the future.",
            ));
        }
        Some(at) => at,
        None => t,
    };
    Ok(p)
}

fn picture_missing(id: &str) -> ServiceError {
    ServiceError::new(
        ErrorKind::NotFound,
        format!("The case has no picture {id} (it may have been removed in another window)."),
    )
}

pub(super) fn file_name(p: &CasePicture) -> String {
    format!("{}.{}", p.id, p.format.extension())
}

/// What the activity log says a picture is.
fn picture_text(p: &CasePicture) -> String {
    match (&p.kind, &p.trace) {
        (PictureKind::View, Some(t)) => format!("picture {} of saved trace {t}", p.id),
        _ => format!("supplied picture {}", p.id),
    }
}

/// What the hidden details are, in words: "where it was taken, the camera or phone and other
/// details".
pub fn hidden_words(found: &[HiddenKind]) -> String {
    let words: Vec<&str> = found
        .iter()
        .map(|k| match k {
            HiddenKind::Location => "where it was taken",
            HiddenKind::Camera => "the camera or phone",
            HiddenKind::Author => "a name",
            HiddenKind::Other if found.len() == 1 => "details such as the time or the software",
            HiddenKind::Other => "other details",
        })
        .collect();
    match words.as_slice() {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What the activity log adds when a picture held hidden details.
fn hidden_log(h: &Option<HiddenDetails>) -> String {
    match h {
        None => String::new(),
        Some(h) if h.kept => format!(
            "; kept with the details its file hides ({}), as chosen",
            hidden_words(&h.found)
        ),
        Some(h) => format!(
            "; the details its file hid ({}) were taken out{}",
            hidden_words(&h.found),
            h.added_sha256
                .as_ref()
                .map(|s| format!(", the file as added had SHA-256 {s}"))
                .unwrap_or_default()
        ),
    }
}

/// The file to keep and its record of hidden details: taken out unless `keep` (ADR-0090).
/// `added_sha256` is the fingerprint of the file as given.
fn take_out_hidden(
    bytes: Vec<u8>,
    format: PictureFormat,
    keep: bool,
    added_sha256: &str,
) -> (Vec<u8>, Option<HiddenDetails>) {
    match clean::clean(&bytes, format) {
        None => (bytes, None),
        Some(c) if keep => (
            bytes,
            Some(HiddenDetails {
                found: c.found,
                kept: true,
                added_sha256: None,
            }),
        ),
        Some(c) => (
            c.bytes,
            Some(HiddenDetails {
                found: c.found,
                kept: false,
                added_sha256: Some(added_sha256.to_string()),
            }),
        ),
    }
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// An imported picture: its record and file as kept here, and whether its hidden details were
/// taken out on import (the file said nothing of them, or kept them without saying it chose to).
pub(super) struct ImportedPicture {
    pub record: CasePicture,
    pub bytes: Vec<u8>,
    pub cleaned_here: bool,
}

/// The record and file of an imported picture checked as if kept here; `None` when its bytes do
/// not give its fingerprint or size (the import says so). Its hidden details are taken out as
/// when it is added, unless its record says the person who added it chose to keep them.
pub(super) fn import_picture(
    case: &CaseFile,
    p: &CasePicture,
    data: Option<&str>,
) -> Result<Option<ImportedPicture>> {
    check_picture_id(&p.id)?;
    if case.pictures.iter().any(|q| q.id == p.id) {
        return Err(ServiceError::invalid(format!(
            "This case file lists its picture {} twice.",
            p.id
        )));
    }
    let req = CasePictureAddRequest {
        id: String::new(),
        kind: p.kind,
        trace: p.trace.clone(),
        view: p.view.clone(),
        lead: p.lead,
        follow: p.follow,
        points: p.points.clone(),
        shows: p.shows.clone(),
        words: p.words.clone(),
        taken_at: Some(p.taken_at.min(now())),
        data: String::new(),
        keep_details: false,
    };
    let mut q = check_record(case, &req)?;
    let Some(bytes) = data.and_then(from_base64) else {
        return Ok(None);
    };
    let Ok((format, w, h)) = check_file(&bytes) else {
        return Ok(None);
    };
    let sha = ct_providers::requests::sha256_hex(&bytes);
    if sha != p.sha256 || format != p.format || w != p.width || h != p.height {
        return Ok(None);
    }
    let kept_by_choice = p.hidden.as_ref().is_some_and(|h| h.kept);
    let (bytes, hidden) = take_out_hidden(bytes, format, kept_by_choice, &sha);
    let cleaned_here = hidden.as_ref().is_some_and(|h| !h.kept);
    q.hidden = if cleaned_here || kept_by_choice {
        hidden
    } else {
        // Taken out before it was exported: the record says what it held, and the file as added.
        p.hidden.as_ref().map(|h| {
            let mut found = h.found.clone();
            found.sort();
            found.dedup();
            HiddenDetails {
                found,
                kept: false,
                added_sha256: h.added_sha256.clone().filter(|s| is_sha256_hex(s)),
            }
        })
    };
    q.id = p.id.clone();
    q.format = format;
    q.width = w;
    q.height = h;
    q.bytes = bytes.len() as u64;
    q.sha256 = ct_providers::requests::sha256_hex(&bytes);
    q.left_out = p.left_out;
    q.crop = p.crop.map(|c| check_crop(&c, w, h)).transpose()?;
    q.own = p.own && p.kind == PictureKind::View;
    q.place = p.place.filter(|n| (1..=MAX_PICTURES as u32).contains(n));
    Ok(Some(ImportedPicture {
        record: q,
        bytes,
        cleaned_here,
    }))
}

impl CaseStore {
    fn pictures_dir(&self, id: &str) -> Result<std::path::PathBuf> {
        Ok(self.case_dir(id)?.join("pictures"))
    }

    /// Keeps a picture: its file written once, its record in the case with its fingerprint.
    pub fn add_picture(&self, req: CasePictureAddRequest) -> Result<CaseFile> {
        let added = from_base64(req.data.trim())
            .ok_or_else(|| ServiceError::invalid("The picture's data is damaged."))?;
        let (format, width, height) = check_file(&added)?;
        let added_sha256 = ct_providers::requests::sha256_hex(&added);
        let (bytes, hidden) = take_out_hidden(added, format, req.keep_details, &added_sha256);
        // The fingerprint is of the file as kept: the one shown, printed and exported.
        let sha256 = ct_providers::requests::sha256_hex(&bytes);
        let dir = self.pictures_dir(&req.id)?;
        let mut written: Option<std::path::PathBuf> = None;
        let out = self.change(&req.id, |c, log| {
            if c.pictures.len() >= MAX_PICTURES {
                return Err(ServiceError::invalid(format!(
                    "A case holds at most {MAX_PICTURES} pictures."
                )));
            }
            let mut p = check_record(c, &req)?;
            let present = c.pictures.iter().map(|p| p.id.as_str());
            let n = super::take_number(&mut c.next_picture, present, "picture")?;
            p.id = format!("p{n}");
            p.format = format;
            p.width = width;
            p.height = height;
            p.bytes = bytes.len() as u64;
            p.sha256 = sha256.clone();
            p.hidden = hidden.clone();
            ct_store::create_private_dir(&dir)?;
            let path = dir.join(file_name(&p));
            write_atomic_no_backup(&path, &bytes)?;
            written = Some(path);
            log.push(ActivityEntry::new(
                ActivityKind::PictureAdded,
                format!("picture:{}", p.id),
                format!(
                    "{} kept ({width} × {height}, SHA-256 {sha256}){}",
                    capitalised(&picture_text(&p)),
                    hidden_log(&p.hidden)
                ),
            ));
            c.pictures.push(p);
            Ok(())
        });
        if out.is_err()
            && let Some(path) = written
        {
            let _ = std::fs::remove_file(path);
        }
        out
    }

    pub fn update_picture(&self, req: CasePictureUpdateRequest) -> Result<CaseFile> {
        check_picture_id(&req.picture)?;
        self.change(&req.id, |c, log| {
            let at = c
                .pictures
                .iter()
                .position(|p| p.id == req.picture)
                .ok_or_else(|| picture_missing(&req.picture))?;
            let old = c.pictures[at].clone();
            let mut p = old.clone();
            if let Some(w) = &req.words {
                if req.previous_words.as_ref().is_some_and(|x| *x != old.words) {
                    return Err(conflict("words on the picture"));
                }
                p.words = check_text("words on the picture", w.trim(), MAX_PICTURE_WORDS, true)?;
                if p.kind == PictureKind::Supplied && p.words.is_empty() {
                    return Err(ServiceError::invalid(
                        "Say what the picture shows, in your words.",
                    ));
                }
            }
            if let Some(l) = req.left_out {
                p.left_out = l;
            }
            if req.whole {
                p.crop = None;
            } else if let Some(cr) = &req.crop {
                p.crop = Some(check_crop(cr, p.width, p.height)?);
            }
            if let Some(own) = req.own {
                if own && p.kind == PictureKind::Supplied {
                    return Err(ServiceError::invalid(
                        "A supplied picture has its own part of the report.",
                    ));
                }
                if own != p.own {
                    // A picture moved to another part starts at the end of the order there.
                    p.own = own;
                    p.place = None;
                }
            }
            if p == old {
                return Ok(());
            }
            c.pictures[at] = p;
            log.push(
                ActivityEntry::new(
                    ActivityKind::PictureChanged,
                    format!("picture:{}", old.id),
                    format!("{} changed", capitalised(&picture_text(&old))),
                )
                .with_previous(&old),
            );
            Ok(())
        })
    }

    /// The investigator's order for one part's pictures: the first listed takes place 1.
    pub fn order_pictures(&self, req: CasePicturesOrderRequest) -> Result<CaseFile> {
        if req.pictures.len() > MAX_PICTURES {
            return Err(ServiceError::invalid("Too many pictures to order."));
        }
        for p in &req.pictures {
            check_picture_id(p)?;
        }
        self.change(&req.id, |c, log| {
            let mut changed = false;
            for (i, id) in req.pictures.iter().enumerate() {
                if req.pictures[..i].contains(id) {
                    return Err(ServiceError::invalid(format!(
                        "The picture {id} is listed twice."
                    )));
                }
                let p = c
                    .pictures
                    .iter_mut()
                    .find(|p| &p.id == id)
                    .ok_or_else(|| picture_missing(id))?;
                let place = Some(i as u32 + 1);
                if p.place != place {
                    p.place = place;
                    changed = true;
                }
            }
            if changed {
                log.push(ActivityEntry::new(
                    ActivityKind::PictureChanged,
                    "pictures",
                    format!("Pictures put in your order: {}", req.pictures.join(", ")),
                ));
            }
            Ok(())
        })
    }

    pub fn remove_picture(&self, req: CasePictureIdRequest) -> Result<CaseFile> {
        check_picture_id(&req.picture)?;
        let mut gone: Option<CasePicture> = None;
        let out = self.change(&req.id, |c, log| {
            let at = c
                .pictures
                .iter()
                .position(|p| p.id == req.picture)
                .ok_or_else(|| picture_missing(&req.picture))?;
            let p = c.pictures.remove(at);
            log.push(
                ActivityEntry::new(
                    ActivityKind::PictureRemoved,
                    format!("picture:{}", p.id),
                    format!("{} removed", capitalised(&picture_text(&p))),
                )
                .with_previous(&p),
            );
            gone = Some(p);
            Ok(())
        })?;
        // The file goes only once the case no longer lists it.
        if let Some(p) = gone {
            let _ = std::fs::remove_file(self.pictures_dir(&out.id)?.join(file_name(&p)));
        }
        Ok(out)
    }

    /// A picture's file, if its bytes still give its fingerprint.
    pub fn picture_image(&self, req: CasePictureIdRequest) -> Result<PictureImageView> {
        check_picture_id(&req.picture)?;
        let case = self.read(&req.id)?;
        let p = case
            .pictures
            .iter()
            .find(|p| p.id == req.picture)
            .ok_or_else(|| picture_missing(&req.picture))?;
        let (data, problem) = match self.read_picture(&req.id, p) {
            Ok(bytes) => (Some(crate::answers::base64(&bytes)), None),
            Err(e) => (None, Some(e)),
        };
        Ok(PictureImageView {
            picture: p.id.clone(),
            format: p.format,
            sha256: p.sha256.clone(),
            data,
            problem,
        })
    }

    /// The file's bytes when they give the record's fingerprint; otherwise what is wrong.
    pub(super) fn read_picture(
        &self,
        id: &str,
        p: &CasePicture,
    ) -> std::result::Result<Vec<u8>, String> {
        let path = self
            .pictures_dir(id)
            .map_err(|e| e.message)?
            .join(file_name(p));
        read_checked(&path, p)
    }

    /// Removes the files of pictures no longer listed (a trace's, removed with it).
    pub(super) fn remove_picture_files(&self, id: &str, gone: &[CasePicture]) {
        if let Ok(dir) = self.pictures_dir(id) {
            for p in gone {
                let _ = std::fs::remove_file(dir.join(file_name(p)));
            }
        }
    }

    pub(super) fn write_picture_files(&self, id: &str, files: &[ImportedPicture]) -> Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        let dir = self.pictures_dir(id)?;
        ct_store::create_private_dir(&dir)?;
        for f in files {
            write_atomic_no_backup(&dir.join(file_name(&f.record)), &f.bytes)?;
        }
        Ok(())
    }
}

fn read_checked(path: &Path, p: &CasePicture) -> std::result::Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|_| {
        "Its file is missing: it was moved or deleted outside OpenChainTrail.".to_string()
    })?;
    if ct_providers::requests::sha256_hex(&bytes) != p.sha256 {
        return Err(
            "Its file was changed after it was taken (it no longer gives its fingerprint), so it is left out."
                .into(),
        );
    }
    Ok(bytes)
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip() {
        for plain in [
            &b""[..],
            b"f",
            b"fo",
            b"foo",
            b"foob",
            b"fooba",
            b"foobar",
            &[0xff, 0xfe, 0x00],
        ] {
            let coded = crate::answers::base64(plain);
            assert_eq!(from_base64(&coded).as_deref(), Some(plain), "{coded}");
        }
        for bad in ["Zg", "Zg=", "Z===", "Zg==Zg==", "Zm9v!A==", "Zm=v"] {
            assert_eq!(from_base64(bad), None, "{bad}");
        }
    }

    /// A 1 × 1 PNG and the start of a 3 × 2 JPEG, as their headers read.
    #[test]
    fn headers_give_kind_and_size() {
        let png = tiny_png(3, 2);
        assert_eq!(picture_header(&png), Some((PictureFormat::Png, 3, 2)));
        // SOI, an APP0 segment, then SOF0 with height 2, width 3.
        let jpeg = [
            0xff, 0xd8, 0xff, 0xe0, 0x00, 0x04, 0x00, 0x00, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00,
            0x02, 0x00, 0x03, 0x01, 0x01, 0x11, 0x00, 0xff, 0xd9,
        ];
        assert_eq!(picture_header(&jpeg), Some((PictureFormat::Jpeg, 3, 2)));
        assert_eq!(picture_header(b"GIF89a......"), None);
        assert_eq!(picture_header(&png[..20]), None);
    }

    /// A PNG's signature and IHDR chunk (enough for the header check).
    pub(crate) fn tiny_png(w: u32, h: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        v
    }

    #[test]
    fn crops_stay_inside() {
        let ok = PictureCrop {
            x: 2,
            y: 2,
            width: 10,
            height: 10,
        };
        assert!(check_crop(&ok, 12, 12).is_ok());
        assert!(check_crop(&ok, 11, 12).is_err());
        assert!(
            check_crop(
                &PictureCrop {
                    x: 0,
                    y: 0,
                    width: 4,
                    height: 40
                },
                40,
                40
            )
            .is_err()
        );
        assert!(
            check_crop(
                &PictureCrop {
                    x: u32::MAX,
                    y: 0,
                    width: 10,
                    height: 10
                },
                40,
                40
            )
            .is_err()
        );
    }
}

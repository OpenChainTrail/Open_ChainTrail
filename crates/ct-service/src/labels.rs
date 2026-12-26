//! Label loading and editing, shared by the CLI, the desktop app and `chaintrail serve`.

use std::path::{Path, PathBuf};

use ct_core::{Address, Confidence, EntityCategory};
use ct_labels::ofac::{OFAC_SDN_URL, OfacStats, pack_from_sdn_xml};
use ct_labels::{Group, LabelIndex, PackFile, PackMeta, USER_PACK_ID};

use crate::error::{Result, ServiceError};
use crate::label_update::{LabelFile, LabelUpdates};
use crate::views::LabelFileRef;

/// Folder for the user's own packs and downloaded updates.
pub fn user_labels_dir() -> Option<PathBuf> {
    Some(ct_store::app_data_dir()?.join("labels"))
}

/// The labels in use: the index, and the fetched label file it stands on (ADR-0130).
pub struct Labels {
    pub index: LabelIndex,
    /// `None`: the labels built into this version.
    pub file: Option<LabelFileRef>,
}

impl std::ops::Deref for Labels {
    type Target = LabelIndex;

    fn deref(&self) -> &LabelIndex {
        &self.index
    }
}

/// The labels fetched last or, without any, the built-in ones, then the user's folder, then an
/// optional extra folder. A pack that cannot be read is skipped and reported in the returned
/// problems (the app still starts).
pub fn load_index(extra: Option<&Path>) -> Result<(Labels, Vec<String>)> {
    load_index_from(
        LabelUpdates::of_this_user().in_use().as_deref(),
        user_labels_dir().as_deref(),
        extra,
    )
}

/// [`load_index`] with the label file and the user's folder given (`None`: none).
pub(crate) fn load_index_from(
    file: Option<&LabelFile>,
    user: Option<&Path>,
    extra: Option<&Path>,
) -> Result<(Labels, Vec<String>)> {
    let mut index = match file {
        Some(file) => file.index.clone(),
        None => LabelIndex::with_builtin()?,
    };
    let mut problems = Vec::new();
    if let Some(dir) = user {
        problems.extend(index.load_user_dir(dir).1);
    }
    if let Some(dir) = extra {
        problems.extend(index.load_dir_lenient(dir).1);
    }
    let file = file.map(LabelFile::reference);
    Ok((Labels { index, file }, problems))
}

pub use crate::fsutil::write_atomic;
use crate::fsutil::{FileLock, write_atomic_no_backup};

/// Writes the user's own pack whole (atomically, under [`lock_labels`]) and keeps no `.bak`
/// copy of the version before: a label the user removed must not stay on disk beside the
/// pack. A copy an earlier version of ChainTrail left there goes too.
fn write_user_pack(path: &Path, pack: &PackFile) -> Result<()> {
    write_atomic_no_backup(path, pack.to_toml())?;
    match std::fs::remove_file(path.with_extension("toml.bak")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Holds `<path>.lock` while a label file is read, changed and written, so two writers (two
/// windows, the app and the CLI) never lose each other's labels.
fn lock_labels(path: &Path) -> Result<FileLock> {
    FileLock::acquire(
        path.with_extension("toml.lock"),
        "the labels file is busy (another OpenChainTrail window is saving); try again",
    )
}

/// Add a label to the user's own pack in `dir` and return the file written.
#[allow(clippy::too_many_arguments)]
pub fn add_user_label(
    dir: &Path,
    address: &Address,
    entity: &str,
    category: EntityCategory,
    confidence: Confidence,
    note: Option<String>,
    source: Option<String>,
) -> Result<PathBuf> {
    if confidence == Confidence::Certain {
        return Err(ServiceError::invalid(
            "labels are attributions; use low, medium or high confidence",
        ));
    }
    if entity.trim().is_empty() {
        return Err(ServiceError::invalid("entity name is required"));
    }
    // Plain, bounded text: labels are shown and exported to others. Direction-override and
    // invisible (zero-width) characters can make a name read differently from what it is,
    // or two different names look the same. A name and a source are one line; a note may
    // have several (before: a name with line breaks was accepted).
    for (name, text, max, lines) in [
        ("entity name", Some(entity), 200, false),
        ("note", note.as_deref(), 1_000, true),
        ("source", source.as_deref(), 1_000, false),
    ] {
        if let Some(t) = text {
            if t.chars().count() > max {
                return Err(ServiceError::invalid(format!(
                    "the {name} is too long (at most {max} characters)"
                )));
            }
            if !lines && t.contains(['\n', '\r']) {
                return Err(ServiceError::invalid(format!(
                    "the {name} must be one line"
                )));
            }
            if let Some(c) = ct_core::text::hidden_char(t) {
                return Err(ServiceError::invalid(ct_core::text::refusal(
                    &format!("The {name}"),
                    c,
                )));
            }
            if t.chars().any(|c| c.is_control() && c != '\n') {
                return Err(ServiceError::invalid(format!(
                    "the {name} contains control characters"
                )));
            }
        }
    }
    if let Some(s) = source.as_deref()
        && !plain_or_web_source(s)
    {
        return Err(ServiceError::invalid(
            "the source must be a web address (http:// or https://) or a plain reference, such as a case number",
        ));
    }
    ct_store::create_private_dir(dir)?;
    let path = dir.join(format!("{USER_PACK_ID}.toml"));
    let _lock = lock_labels(&path)?;
    let mut pack = match std::fs::read_to_string(&path) {
        Ok(text) => PackFile::parse(&text, &crate::error::file_name(&path))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => PackFile {
            pack: PackMeta {
                id: USER_PACK_ID.into(),
                title: "My labels".into(),
                source: "added by the user".into(),
                publisher: None,
                licence: "user's own data".into(),
                as_of: None,
                via: None,
                description: None,
                category: EntityCategory::UnknownService,
                confidence: Confidence::Medium,
                basis: Some(ct_labels::Basis::User),
                caution: None,
                named_by: None,
            },
            groups: Vec::new(),
            sets: Vec::new(),
            codes: Vec::new(),
            keys: Vec::new(),
            lenders: Vec::new(),
            changes: Vec::new(),
        },
        Err(e) => return Err(e.into()),
    };
    let mut group = Group {
        entity: entity.trim().to_string(),
        category: Some(category),
        confidence: Some(confidence),
        source,
        note,
        ..Default::default()
    };
    group.push(address);
    pack.groups.push(group);
    pack.labels()?; // validate before writing
    write_user_pack(&path, &pack)?;
    Ok(path)
}

/// Remove the user's own labels of `address` named `entity` from their pack in `dir`, and return
/// how many were removed. Only the user's own pack is ever changed: a built-in or downloaded
/// label cannot be removed here (report a wrong one instead). Every other label in the pack is
/// kept as it was.
pub fn remove_user_label(dir: &Path, address: &Address, entity: &str) -> Result<usize> {
    let path = dir.join(format!("{USER_PACK_ID}.toml"));
    let none = || {
        ServiceError::new(
            crate::error::ErrorKind::NotFound,
            "None of your own labels gives that name to this address. Built-in labels cannot be removed; \
             if one is wrong, use “Report this label as wrong”.",
        )
    };
    // No label of one's own yet: neither the file nor, perhaps, the folder its lock needs.
    if !path.exists() {
        return Err(none());
    }
    let _lock = lock_labels(&path)?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(none()),
        Err(e) => return Err(e.into()),
    };
    let mut pack = PackFile::parse(&text, &crate::error::file_name(&path))?;
    let entity = entity.trim();
    let mut removed = 0;
    for g in pack.groups.iter_mut().filter(|g| g.entity.trim() == entity) {
        removed += g.remove(address);
    }
    if removed == 0 {
        return Err(none());
    }
    // A group left without an address says nothing any more.
    pack.groups.retain(|g| g.addresses().next().is_some());
    pack.labels()?; // validate before writing
    write_user_pack(&path, &pack)?;
    Ok(removed)
}

/// A label's source is shown and exported to others, and the app makes a link only of a web
/// address: text that reads as a link of another kind (`javascript:`, `data:`, `file://`, …)
/// is refused, plain references ("Case 1:23-cv-456", "doi:10.1000/1") are kept.
fn plain_or_web_source(s: &str) -> bool {
    let t = s.trim().to_ascii_lowercase();
    if t.starts_with("http://") || t.starts_with("https://") {
        return true;
    }
    let scheme_link = t.split_once("://").is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
    });
    let script = ["javascript:", "vbscript:", "data:", "file:", "blob:"]
        .iter()
        .any(|p| t.starts_with(p));
    !(scheme_link || script)
}

/// Whether text holds a direction-changing or invisible (zero-width) character: such text can
/// read differently from what it is, or two different texts look the same. The one check, shared
/// with label packs and imported case files (`ct_core::text`, ADR-0090).
pub(crate) fn invisible_or_direction(s: &str) -> bool {
    ct_core::text::hidden_char(s).is_some()
}

/// Build the OFAC pack from `xml` and write it to `out`.
pub fn write_ofac_pack(xml: &str, out: &Path) -> Result<(PackFile, OfacStats)> {
    let (pack, stats) = pack_from_sdn_xml(xml)?;
    // A file this version reads no address from (OFAC changed its layout, or sent another
    // file) never replaces the list in use: that would drop every sanctions label at once.
    if stats.addresses == 0 {
        return Err(ServiceError::invalid(
            "OFAC's file held no digital currency addresses this version can read; the list in use was kept",
        ));
    }
    if let Some(parent) = out.parent() {
        ct_store::create_private_dir(parent)?;
    }
    // Under the same lock as label edits: two updates at once never interleave.
    let _lock = lock_labels(out)?;
    write_atomic(out, pack.to_toml())?;
    Ok((pack, stats))
}

/// Download the current OFAC SDN list.
pub async fn download_ofac() -> Result<String> {
    let http = ct_providers::HttpClient::new(ct_providers::HttpConfig {
        timeout: std::time::Duration::from_secs(120),
        ..Default::default()
    })?;
    Ok(http.get_text("OFAC", OFAC_SDN_URL).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::Chain;

    /// An OFAC file with a date and nothing this version reads as an address never replaces
    /// the list in use.
    #[test]
    fn an_ofac_file_without_addresses_keeps_the_list_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("ofac-sdn.toml");
        std::fs::write(&out, "the list in use").unwrap();
        // The layout changed: entries are there, their ids under another name.
        let xml = r#"<?xml version="1.0"?>
<sdnList><publshInformation><Publish_Date>11/23/2026</Publish_Date></publshInformation>
  <sdnEntry><uid>1</uid><lastName>DOE</lastName><sdnType>Individual</sdnType>
    <identifiers><identifier><kind>Digital Currency Address - XBT</kind>
      <value>12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S</value></identifier></identifiers>
  </sdnEntry>
</sdnList>"#;
        let e = write_ofac_pack(xml, &out).unwrap_err();
        assert!(e.to_string().contains("the list in use was kept"), "{e}");
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "the list in use");
        // One with an address is written.
        let good = xml
            .replace("identifiers>", "idList>")
            .replace("identifier>", "id>")
            .replace("kind>", "idType>")
            .replace("value>", "idNumber>");
        let (_, stats) = write_ofac_pack(&good, &out).unwrap();
        assert_eq!(stats.addresses, 1);
        assert!(
            std::fs::read_to_string(&out)
                .unwrap()
                .contains("12cbQLTFMX")
        );
    }

    #[test]
    fn label_text_must_read_as_it_is() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ct-labels-{}-{nanos}", std::process::id()));
        let a = Address::parse(Chain::Bitcoin, "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2").unwrap();
        let add = |entity: &str, note: Option<&str>| {
            add_user_label(
                &dir,
                &a,
                entity,
                EntityCategory::Exchange,
                Confidence::Medium,
                note.map(str::to_string),
                None,
            )
        };
        for bad in [
            "Bin\u{200B}ance",      // zero-width space: looks like "Binance"
            "Exchange\u{202E}gnaS", // right-to-left override
            "Ex\u{FEFF}change",
            "Ex\u{00AD}change",
            "line\u{0007}bell",
        ] {
            assert!(add(bad, None).is_err(), "{bad:?}");
        }
        assert!(add("Fine", Some(&"x".repeat(1_001))).is_err());
        assert!(add(&"y".repeat(201), None).is_err());
        assert!(
            add(
                "Example Exchange (Zürich)",
                Some("from its own reserve list\nchecked")
            )
            .is_ok()
        );
        // A name and a source are one line.
        for bad in ["Two\nlines", "Carriage\rreturn", "Ends with a break\n"] {
            let e = add(bad, None).unwrap_err();
            assert!(e.to_string().contains("one line"), "{bad:?}: {e}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_source_is_a_web_address_or_a_plain_reference() {
        let dir = tempfile::tempdir().unwrap();
        let a = Address::parse(Chain::Bitcoin, "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2").unwrap();
        let add = |source: &str| {
            add_user_label(
                dir.path(),
                &a,
                "Example",
                EntityCategory::Exchange,
                Confidence::Low,
                None,
                Some(source.into()),
            )
        };
        for ok in [
            "https://example.org/notice.pdf",
            "HTTP://example.org",
            "Case 1:23-cv-00456 (S.D.N.Y.)",
            "doi:10.1000/182",
            "my own withdrawal of 2026-12-01",
        ] {
            assert!(add(ok).is_ok(), "{ok}");
        }
        for bad in [
            "javascript:alert(1)",
            " JavaScript:alert(1)",
            "data:text/html,<script>",
            "vbscript:msgbox",
            "file:///etc/passwd",
            "ftp://example.org/x",
            "Source\nhttps://example.org",
        ] {
            assert!(add(bad).is_err(), "{bad:?}");
        }
    }

    /// Only the user's own label is removed: other names at the address and other addresses of
    /// the same group stay, and a label no pack of the user's gives is not found.
    #[test]
    fn a_users_own_label_can_be_removed() {
        let dir = tempfile::tempdir().unwrap();
        let a = Address::parse(Chain::Bitcoin, "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2").unwrap();
        let b = Address::parse(Chain::Bitcoin, "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy").unwrap();
        let add = |address: &Address, entity: &str| {
            add_user_label(
                dir.path(),
                address,
                entity,
                EntityCategory::Exchange,
                Confidence::Medium,
                None,
                None,
            )
            .unwrap()
        };
        // Nothing saved yet: nothing to remove.
        // Nor where even the labels folder is not there yet (a first run).
        let e = remove_user_label(&dir.path().join("none"), &a, "Example").unwrap_err();
        assert_eq!(e.kind, crate::error::ErrorKind::NotFound, "{e}");
        let e = remove_user_label(dir.path(), &a, "Example").unwrap_err();
        assert_eq!(e.kind, crate::error::ErrorKind::NotFound);
        add(&a, "Example");
        add(&a, "Another name");
        let path = add(&b, "Example");
        // A group the user wrote by hand with both addresses in it.
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str(&format!(
            "\n[[group]]\nentity = \"Hand written\"\nbitcoin = [\"{a}\", \"{b}\"]\n"
        ));
        std::fs::write(&path, text).unwrap();

        assert_eq!(remove_user_label(dir.path(), &a, " Example ").unwrap(), 1);
        assert_eq!(
            remove_user_label(dir.path(), &a, "Hand written").unwrap(),
            1
        );
        let left = PackFile::parse(&std::fs::read_to_string(&path).unwrap(), "user")
            .unwrap()
            .labels()
            .unwrap();
        let mut left: Vec<(String, String)> = left
            .iter()
            .map(|l| (l.address.to_string(), l.entity.clone()))
            .collect();
        left.sort();
        let mut want = vec![
            (a.to_string(), "Another name".to_string()),
            (b.to_string(), "Example".to_string()),
            (b.to_string(), "Hand written".to_string()),
        ];
        want.sort();
        assert_eq!(left, want);
        // Removed already, or never given: not found, and the file is unchanged.
        let before = std::fs::read_to_string(&path).unwrap();
        for entity in ["Example", "Binance"] {
            let e = remove_user_label(dir.path(), &a, entity).unwrap_err();
            assert_eq!(e.kind, crate::error::ErrorKind::NotFound, "{entity}");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        // The last label of the pack can go too; the pack still reads.
        remove_user_label(dir.path(), &a, "Another name").unwrap();
        remove_user_label(dir.path(), &b, "Example").unwrap();
        remove_user_label(dir.path(), &b, "Hand written").unwrap();
        let empty = PackFile::parse(&std::fs::read_to_string(&path).unwrap(), "user").unwrap();
        assert!(empty.groups.is_empty());
    }

    /// A removed label is gone from the disk: the user's pack is written without a `.bak` copy
    /// of its earlier version (which held the label), and a copy an earlier version of the app
    /// left beside it is deleted at the next change.
    #[test]
    fn a_removed_label_leaves_no_copy_behind() {
        let dir = tempfile::tempdir().unwrap();
        let a = Address::parse(Chain::Bitcoin, "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2").unwrap();
        let b = Address::parse(Chain::Bitcoin, "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy").unwrap();
        let add = |address: &Address, entity: &str| {
            add_user_label(
                dir.path(),
                address,
                entity,
                EntityCategory::Exchange,
                Confidence::Medium,
                Some("seen in the suspect's chat".into()),
                None,
            )
            .unwrap()
        };
        let files = || {
            let mut names: Vec<String> = std::fs::read_dir(dir.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        // Everything the label wrote, in every file in the folder.
        let anywhere = |text: &str| {
            std::fs::read_dir(dir.path()).unwrap().any(|e| {
                std::fs::read(e.unwrap().path())
                    .is_ok_and(|b| String::from_utf8_lossy(&b).contains(text))
            })
        };
        let path = add(&a, "Under investigation");
        add(&b, "Example");
        assert!(
            !files().iter().any(|f| f.ends_with(".bak")),
            "{:?}",
            files()
        );
        remove_user_label(dir.path(), &a, "Under investigation").unwrap();
        assert!(!anywhere("Under investigation"), "{:?}", files());
        assert!(!anywhere(a.as_str()), "{:?}", files());
        assert!(
            !files().iter().any(|f| f.ends_with(".bak")),
            "{:?}",
            files()
        );

        // A copy an earlier version wrote, holding a label since removed, goes at the next
        // change, an addition as well as a removal.
        let bak = path.with_extension("toml.bak");
        std::fs::write(&bak, "entity = \"Under investigation\"").unwrap();
        add(&a, "Another name");
        assert!(!bak.exists());
        std::fs::write(&bak, "entity = \"Under investigation\"").unwrap();
        remove_user_label(dir.path(), &a, "Another name").unwrap();
        assert!(!bak.exists() && !anywhere("Under investigation"));
        // The labels kept are all there.
        let left = PackFile::parse(&std::fs::read_to_string(&path).unwrap(), "user")
            .unwrap()
            .labels()
            .unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].entity, "Example");
    }
}

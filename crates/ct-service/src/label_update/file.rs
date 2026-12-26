//! The two files of a label file, format 1 (ADR-0130): the signed description, read and checked,
//! and the packs it names.

use std::io::Read;

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use ct_core::time::format_utc;
use ct_labels::UpdatePack;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cases::pictures::from_base64;
use crate::views::CorrectedPacks;

/// The description's own name.
pub(super) const DESCRIPTION: &str = "labels.json";
/// The most bytes of a description that are read: a real one has about 700.
pub(super) const MAX_DESCRIPTION: usize = 64 << 10;
/// The most bytes of a packed label file: a real one has about 5 million.
pub(super) const MAX_FILE: usize = 64 << 20;
/// The most bytes it may unpack to: a real one has about 15 million.
const MAX_UNPACKED: u64 = 512 << 20;
/// The format this version reads.
const FORMAT: u32 = 1;
/// What a signature must have been made for: the key signs nothing else.
const SIGNED_FOR: &str = "chaintrail-labels";

/// An Ed25519 public key.
pub type PublicKey = [u8; 32];

/// `labels.json` as it is.
#[derive(Deserialize)]
struct Envelope {
    signed: String,
    signatures: Vec<String>,
}

/// What every format of a description says in the same way.
#[derive(Deserialize)]
struct Head {
    #[serde(rename = "for")]
    signed_for: String,
    format: u32,
    #[serde(default)]
    app: Value,
}

/// A label file as its signed description names it (the fields: ADR-0130).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct Description {
    pub edition: u64,
    pub labels_of: u64,
    pub commit: String,
    #[serde(default)]
    pub corrected: Option<CorrectedPacks>,
    pub file: String,
    pub bytes: usize,
    pub sha256: String,
    pub packs: usize,
}

/// The newest published version of ChainTrail, as a description names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct NewestVersion {
    pub version: String,
    /// The day it was published (`YYYY-MM-DD`).
    pub published: Option<String>,
}

/// What a description that passed its checks says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Described {
    pub newest_version: Option<NewestVersion>,
    /// The label file; `None`: in a format only a later version of ChainTrail reads.
    pub file: Option<Description>,
}

/// Reads a description: signed by one of `keys`, for this use, and sound in itself.
pub(super) fn describe(bytes: &[u8], keys: &[PublicKey]) -> Result<Described, String> {
    let unreadable = |_| "its description cannot be read".to_string();
    let envelope: Envelope = serde_json::from_slice(bytes).map_err(unreadable)?;
    if !signed_by_one(&envelope, keys) {
        return Err(
            "it does not carry the signature this version of OpenChainTrail asks for".to_string(),
        );
    }
    let head: Head = serde_json::from_str(&envelope.signed).map_err(unreadable)?;
    if head.signed_for != SIGNED_FOR {
        return Err("what was signed is not a label file".to_string());
    }
    let newest_version = NewestVersion::read(&head.app);
    if head.format > FORMAT {
        return Ok(Described {
            newest_version,
            file: None,
        });
    }
    let file: Description = serde_json::from_str(&envelope.signed).map_err(unreadable)?;
    file.check()?;
    Ok(Described {
        newest_version,
        file: Some(file),
    })
}

/// Whether one of the signatures is one of the keys' over the text exactly as it stands.
fn signed_by_one(envelope: &Envelope, keys: &[PublicKey]) -> bool {
    envelope
        .signatures
        .iter()
        // Two are enough while a key is changed.
        .take(8)
        .filter_map(|s| from_base64(s))
        .any(|signature| {
            keys.iter().any(|key| {
                UnparsedPublicKey::new(&ED25519, key)
                    .verify(envelope.signed.as_bytes(), &signature)
                    .is_ok()
            })
        })
}

impl NewestVersion {
    /// The version named, where it is one: anything else is not said, never an error.
    fn read(app: &Value) -> Option<Self> {
        let version = app.get("version")?.as_str()?;
        crate::update::numbers(version)?;
        if version.len() > 40 {
            return None;
        }
        let published = app
            .get("published")
            .and_then(Value::as_str)
            .filter(|d| {
                d.len() == 10
                    && d.bytes().enumerate().all(|(i, b)| match i {
                        4 | 7 => b == b'-',
                        _ => b.is_ascii_digit(),
                    })
            })
            .map(str::to_string);
        Some(NewestVersion {
            version: version.strip_prefix('v').unwrap_or(version).to_string(),
            published,
        })
    }
}

impl Description {
    fn check(&self) -> Result<(), String> {
        let sound = is_commit(&self.commit)
            && self
                .corrected
                .as_ref()
                .is_none_or(|c| is_commit(&c.commit) && c.packs.iter().all(|p| is_pack_id(p)))
            && self.file == file_name(self.edition)
            && (1..=MAX_FILE).contains(&self.bytes);
        if sound {
            Ok(())
        } else {
            Err("its description does not hang together".to_string())
        }
    }

    /// The packs of `data`, the label file as downloaded: the very file the description names.
    pub fn packs(&self, data: &[u8]) -> Result<Vec<UpdatePack>, String> {
        if data.len() != self.bytes || ct_providers::sha256_hex(data) != self.sha256 {
            return Err("it is not the file its description names".to_string());
        }
        let mut text = Vec::new();
        flate2::read::GzDecoder::new(data)
            .take(MAX_UNPACKED + 1)
            .read_to_end(&mut text)
            .map_err(|_| "it cannot be unpacked".to_string())?;
        if text.len() as u64 > MAX_UNPACKED {
            return Err("it unpacks to more than a label file holds".to_string());
        }
        #[derive(Deserialize)]
        struct Packs {
            format: u32,
            packs: Vec<UpdatePack>,
        }
        let read: Packs =
            serde_json::from_slice(&text).map_err(|_| "it cannot be read".to_string())?;
        if read.format != FORMAT || read.packs.len() != self.packs {
            return Err("it does not hold the packs its description names".to_string());
        }
        Ok(read.packs)
    }
}

/// The name of the label file made at `edition`: its time in UTC, so no two share one and no
/// name can lead out of the folder it is kept in.
pub(super) fn file_name(edition: u64) -> String {
    let digits: String = format_utc(edition)
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let (day, time) = digits.split_at(digits.len() - 6);
    format!("labels-{day}-{time}.json.gz")
}

fn is_commit(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_pack_id(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 100
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// Label files made and signed for tests.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
    use std::io::Write;

    pub(crate) fn key(seed: u8) -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
    }

    pub(crate) fn public(pair: &Ed25519KeyPair) -> PublicKey {
        pair.public_key().as_ref().try_into().unwrap()
    }

    /// `signed` as `labels.json` holds it, signed with each of `pairs`.
    pub(crate) fn envelope(signed: &str, pairs: &[&Ed25519KeyPair]) -> Vec<u8> {
        let signatures: Vec<String> = pairs
            .iter()
            .map(|p| crate::answers::base64(p.sign(signed.as_bytes()).as_ref()))
            .collect();
        serde_json::to_vec(&serde_json::json!({"signed": signed, "signatures": signatures}))
            .unwrap()
    }

    pub(crate) fn packed(packs: &[UpdatePack]) -> Vec<u8> {
        let text = serde_json::to_vec(&serde_json::json!({"format": 1, "packs": packs})).unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&text).unwrap();
        gz.finish().unwrap()
    }

    /// The description of `data`, a label file of `packs` packs, as the publishing job writes it.
    pub(crate) fn description(edition: u64, labels_of: u64, packs: usize, data: &[u8]) -> Value {
        serde_json::json!({
            "for": SIGNED_FOR,
            "format": 1,
            "edition": edition,
            "labels_of": labels_of,
            "commit": "0123456789abcdef0123456789abcdef01234567",
            "corrected": null,
            "file": file_name(edition),
            "bytes": data.len(),
            "sha256": ct_providers::sha256_hex(data),
            "packs": packs,
            "labels": 1,
            "app": null,
        })
    }

    /// A whole label file: `labels.json` and the file it names, with that file's name.
    pub(crate) fn label_file(
        packs: &[UpdatePack],
        edition: u64,
        labels_of: u64,
        pair: &Ed25519KeyPair,
    ) -> (Vec<u8>, String, Vec<u8>) {
        let data = packed(packs);
        let d = description(edition, labels_of, packs.len(), &data);
        (envelope(&d.to_string(), &[pair]), file_name(edition), data)
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    /// 2026-12-27 00:00:00 UTC.
    const EDITION: u64 = 1_798_329_600;

    fn one_pack() -> Vec<UpdatePack> {
        vec![UpdatePack {
            file: "a.toml".into(),
            text: "text of a".into(),
        }]
    }

    #[test]
    fn a_signed_description_and_its_file_are_read() {
        let (pair, data) = (key(1), packed(&one_pack()));
        let mut d = description(EDITION, 5, 1, &data);
        d["app"] = serde_json::json!({"version": "v0.2.0", "published": "2027-01-10"});
        d["corrected"] = serde_json::json!({
            "commit": "89abcdef0123456789abcdef0123456789abcdef", "packs": ["court-seizures"],
        });
        // A field added later that this version can go on without.
        d["later"] = serde_json::json!([1, 2]);
        let read = describe(&envelope(&d.to_string(), &[&pair]), &[public(&pair)]).unwrap();
        assert_eq!(
            read.newest_version,
            Some(NewestVersion {
                version: "0.2.0".into(),
                published: Some("2027-01-10".into())
            })
        );
        let file = read.file.unwrap();
        assert_eq!(file.file, "labels-20261227-000000.json.gz");
        assert_eq!((file.edition, file.labels_of), (EDITION, 5));
        assert_eq!(file.corrected.as_ref().unwrap().packs, ["court-seizures"]);
        assert_eq!(file.packs(&data).unwrap(), one_pack());
    }

    /// Only one of this build's keys counts, over the text exactly as it stands. A key is changed
    /// by signing with the old and the new one for a while: a build that knows either reads it.
    #[test]
    fn a_description_nobody_trusted_signed_is_refused() {
        let (old, new, other) = (key(1), key(2), key(3));
        let data = packed(&one_pack());
        let text = description(EDITION, 5, 1, &data).to_string();
        let refused = |bytes: &[u8], keys: &[PublicKey]| {
            let e = describe(bytes, keys).unwrap_err();
            assert!(e.contains("signature"), "{e}");
        };
        let both = envelope(&text, &[&old, &new]);
        for k in [&old, &new] {
            assert!(describe(&both, &[public(k)]).unwrap().file.is_some());
        }
        refused(&both, &[public(&other)]);
        refused(&both, &[]);
        refused(&envelope(&text, &[]), &[public(&old)]);
        // One character of the text changed after it was signed.
        let signed = envelope(&text, &[&old]);
        let changed =
            String::from_utf8(signed)
                .unwrap()
                .replacen("\\\"packs\\\":1", "\\\"packs\\\":2", 1);
        assert!(changed.contains("\\\"packs\\\":2"));
        refused(changed.as_bytes(), &[public(&old)]);
        // Signatures that are none.
        for s in ["", "AAAA", "not base64!"] {
            let bytes = serde_json::json!({"signed": text, "signatures": [s]}).to_string();
            refused(bytes.as_bytes(), &[public(&old)]);
        }
        assert!(describe(b"<html>", &[public(&old)]).is_err());
    }

    /// The key signs label files only: anything else it ever signed is not one.
    #[test]
    fn a_text_signed_for_another_use_is_refused() {
        let pair = key(1);
        let mut d = description(EDITION, 5, 1, &packed(&one_pack()));
        d["for"] = "something-else".into();
        let e = describe(&envelope(&d.to_string(), &[&pair]), &[public(&pair)]).unwrap_err();
        assert!(e.contains("not a label file"), "{e}");
    }

    /// A later format is not an error: it says that a newer version is needed, and still which
    /// one is out. Its other fields may be anything.
    #[test]
    fn a_later_format_says_so_and_names_the_newest_version() {
        let pair = key(1);
        let text = r#"{"for":"chaintrail-labels","format":2,"edition":"another shape",
                       "app":{"version":"0.3.0"}}"#;
        let read = describe(&envelope(text, &[&pair]), &[public(&pair)]).unwrap();
        assert_eq!(read.file, None);
        assert_eq!(
            read.newest_version,
            Some(NewestVersion {
                version: "0.3.0".into(),
                published: None
            })
        );
    }

    /// What does not hang together is refused, though it is signed: above all a file name that is
    /// not the edition's own, which could lead anywhere.
    #[test]
    fn a_description_that_does_not_hang_together_is_refused() {
        let pair = key(1);
        let good = description(EDITION, 5, 1, &packed(&one_pack()));
        for (field, value) in [
            ("file", serde_json::json!("../../settings.json")),
            ("file", serde_json::json!("labels-20261227-000001.json.gz")),
            ("bytes", serde_json::json!(0)),
            ("bytes", serde_json::json!(MAX_FILE + 1)),
            ("commit", serde_json::json!("main")),
            (
                "commit",
                serde_json::json!("0123456789ABCDEF0123456789abcdef01234567"),
            ),
            (
                "corrected",
                serde_json::json!({"commit": "0123456789abcdef0123456789abcdef01234567", "packs": ["../x"]}),
            ),
            ("corrected", serde_json::json!({"commit": "x", "packs": []})),
        ] {
            let mut d = good.clone();
            d[field] = value;
            let e = describe(&envelope(&d.to_string(), &[&pair]), &[public(&pair)]).unwrap_err();
            assert!(e.contains("hang together"), "{field}: {e}");
        }
        let mut d = good;
        d.as_object_mut().unwrap().remove("labels_of");
        assert!(describe(&envelope(&d.to_string(), &[&pair]), &[public(&pair)]).is_err());
    }

    #[test]
    fn a_version_that_is_none_is_not_named() {
        for app in [
            serde_json::json!(null),
            serde_json::json!({}),
            serde_json::json!({"version": 3}),
            serde_json::json!({"version": "newest"}),
            serde_json::json!({"version": format!("0.2.0-{}", "x".repeat(60))}),
        ] {
            assert_eq!(NewestVersion::read(&app), None, "{app}");
        }
        let odd = serde_json::json!({"version": "0.2.0", "published": "10 January"});
        assert_eq!(NewestVersion::read(&odd).unwrap().published, None);
    }

    /// The file must be the very one described, and unpack to what it says.
    #[test]
    fn another_file_than_the_one_described_is_refused() {
        let pair = key(1);
        let read = |d: &Value| {
            describe(&envelope(&d.to_string(), &[&pair]), &[public(&pair)])
                .unwrap()
                .file
                .unwrap()
        };
        let data = packed(&one_pack());
        let d = read(&description(EDITION, 5, 1, &data));
        let mut changed = data.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(d.packs(&changed).unwrap_err().contains("not the file"));
        assert!(d.packs(&data[1..]).unwrap_err().contains("not the file"));
        // Described as it is, but no label file.
        for (what, why) in [
            (b"plain text".to_vec(), "unpacked"),
            (gzip(b"[]"), "read"),
            (gzip(br#"{"format":2,"packs":[]}"#), "packs"),
        ] {
            let d = read(&description(EDITION, 5, 1, &what));
            let e = d.packs(&what).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        // One pack fewer than described.
        let d = read(&description(EDITION, 5, 2, &data));
        assert!(d.packs(&data).is_err());
    }

    fn gzip(text: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(text).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn a_file_is_named_by_its_time() {
        assert_eq!(file_name(0), "labels-19700101-000000.json.gz");
        assert_eq!(file_name(EDITION + 3_661), "labels-20261227-010101.json.gz");
        // A time past the year 9999 is odd, never a fault.
        assert!(file_name(u64::MAX).starts_with("labels-"));
    }
}

//! The packs of a fetched label file, in place of the built-in ones (ADR-0130).
//!
//! A label file holds every pack of `data/labels` as text. Each takes the place of the built-in
//! pack of its name; one this version cannot use as it stands (a field or category it does not
//! know, an address set other than the built-in one) leaves the built-in version where it is, and
//! says so. A pack the label file no longer has is gone: it was taken out on purpose.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::LabelError;
use crate::index::{BUILT_IN, FROM_LABEL_FILE, LabelIndex};
use crate::pack::PackFile;

/// One pack of a label file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePack {
    /// Its file name in `data/labels`.
    pub file: String,
    /// The file, byte for byte.
    pub text: String,
}

/// A pack of a label file this version could not use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    pub file: String,
    /// The version built into the program is used in its place; `false`: the program has none.
    pub built_in_kept: bool,
    /// Its address sets are not the ones installed with this version, and nothing else is wrong
    /// with it: as expected where a set changed between two versions.
    pub other_sets: bool,
    pub why: String,
}

impl LabelIndex {
    /// The index of a label file's packs. A pack that is exactly the built-in one counts as built
    /// in. An error only where the built-in data itself cannot be read, or two packs of the file
    /// claim one id (which of them is meant is not known).
    pub fn with_label_file(packs: &[UpdatePack]) -> Result<(Self, Vec<PassedOver>), LabelError> {
        // As for the built-in list, the file of address sets is checked meanwhile.
        let check = std::thread::spawn(|| crate::builtin_sets().map(|_| ()));
        let built_in: HashMap<&str, &str> = crate::builtin_packs().iter().copied().collect();
        let mut index = Self::new();
        let mut passed_over = Vec::new();
        let mut ids = HashSet::new();
        for p in packs {
            let own = built_in.get(p.file.as_str()).copied();
            let mut other_sets = false;
            let read = PackFile::parse(&p.text, &p.file).and_then(|pack| {
                if own != Some(p.text.as_str()) {
                    same_sets(&pack, &p.file, own).inspect_err(|_| other_sets = true)?;
                }
                Ok(pack)
            });
            let added = read.and_then(|pack| {
                let id = pack.pack.id.clone();
                let origin = if own == Some(p.text.as_str()) {
                    BUILT_IN
                } else {
                    FROM_LABEL_FILE
                };
                if ids.contains(&id) {
                    return Ok(Err(id));
                }
                index.add_parsed(pack, &p.text, &p.file, origin)?;
                ids.insert(id);
                Ok(Ok(()))
            });
            match added {
                Ok(Ok(())) => {}
                Ok(Err(id)) => {
                    return Err(LabelError::Invalid {
                        pack: id,
                        detail: format!("the label file holds it twice, once in {}", p.file),
                    });
                }
                Err(e) => {
                    if let Some(text) = own {
                        let pack = PackFile::parse(text, &p.file)?;
                        // Unless another file of the label file has taken its id over.
                        if !ids.contains(&pack.pack.id) {
                            index.add_parsed(pack, text, &p.file, BUILT_IN)?;
                        }
                    }
                    passed_over.push(PassedOver {
                        file: p.file.clone(),
                        built_in_kept: own.is_some(),
                        other_sets,
                        why: e.to_string(),
                    });
                }
            }
        }
        let _ = check.join();
        Ok((index, passed_over))
    }
}

/// An address set is a file of its own, installed with the program and not part of a label file:
/// a pack that names one is usable where the program's pack of that name has the same addresses.
fn same_sets(pack: &PackFile, file: &str, own: Option<&str>) -> Result<(), LabelError> {
    if pack.sets.is_empty() {
        return Ok(());
    }
    let own = match own {
        Some(text) => PackFile::parse(text, file)?.sets,
        None => Vec::new(),
    };
    for set in &pack.sets {
        if !own.iter().any(|o| o.same_addresses(set)) {
            return Err(LabelError::Invalid {
                pack: pack.pack.id.clone(),
                detail: format!(
                    "its address set {:?} is not the one installed with this version",
                    set.file
                ),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ofac::OFAC_PACK_ID;
    use ct_core::{Address, Chain, LabelLookup};

    fn built_in() -> Vec<UpdatePack> {
        crate::builtin_packs()
            .iter()
            .map(|(file, text)| UpdatePack {
                file: file.to_string(),
                text: text.to_string(),
            })
            .collect()
    }

    /// A built-in pack that is a short list of addresses: `(file, text, id)`.
    fn listed() -> (&'static str, &'static str, String) {
        with_id(crate::builtin::small_pack())
    }

    /// A built-in pack that names an address set: `(file, text, id)`.
    fn with_set() -> (&'static str, &'static str, String) {
        with_id(crate::builtin::pack_with("\n[[set]]\n"))
    }

    fn with_id((file, text): (&'static str, &'static str)) -> (&'static str, &'static str, String) {
        (file, text, PackFile::parse(text, file).unwrap().pack.id)
    }

    fn pack(id: &str, entity: &str) -> UpdatePack {
        UpdatePack {
            file: format!("{id}.toml"),
            text: format!(
                "[pack]\nid = \"{id}\"\ntitle = \"t\"\nsource = \"https://example.org\"\nlicence = \"CC0\"\n\
                 category = \"exchange\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"{entity}\"\n\
                 bitcoin = [\"1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2\"]\n"
            ),
        }
    }

    fn address() -> Address {
        Address::parse(Chain::Bitcoin, "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2").unwrap()
    }

    /// A label file with the very packs built in gives the very same index.
    #[test]
    fn the_built_in_packs_as_a_label_file_change_nothing() {
        let (index, passed) = LabelIndex::with_label_file(&built_in()).unwrap();
        assert!(passed.is_empty(), "{passed:?}");
        assert_eq!(index, LabelIndex::with_builtin().unwrap());
    }

    /// A changed pack takes the place of the built-in one, a new one is added, one that is not in
    /// the file is gone, and the rest is as built in.
    #[test]
    fn packs_are_changed_added_and_taken_away() {
        let whole = LabelIndex::with_builtin().unwrap();
        let (small, _, small_id) = listed();
        let (_, _, set_id) = with_set();
        let mut packs = built_in();
        let ofac = format!("id = \"{OFAC_PACK_ID}\"");
        let gone = packs.iter().position(|p| p.text.contains(&ofac)).unwrap();
        packs.remove(gone);
        let changed = packs.iter_mut().find(|p| p.file == small).unwrap();
        changed.text = pack(&small_id, "Changed").text;
        packs.push(pack("brand-new", "Example Exchange"));
        let (index, passed) = LabelIndex::with_label_file(&packs).unwrap();
        assert!(passed.is_empty(), "{passed:?}");
        assert_eq!(index.packs().len(), whole.packs().len());
        let origin = |id: &str| {
            index
                .packs()
                .iter()
                .find(|p| p.meta.id == id)
                .map(|p| p.origin.as_str())
        };
        assert_eq!(origin(OFAC_PACK_ID), None);
        assert_eq!(origin(&small_id), Some(FROM_LABEL_FILE));
        assert_eq!(origin("brand-new"), Some(FROM_LABEL_FILE));
        assert_eq!(origin(&set_id), Some(BUILT_IN));
        assert!(index.lookup(&address()).is_some());
        let sanctioned = whole
            .packs()
            .iter()
            .find(|p| p.meta.id == OFAC_PACK_ID)
            .unwrap();
        assert!(sanctioned.labels > 0);
        assert_ne!(index.digest(), whole.digest());
        assert_eq!(
            index.packs().last().unwrap().file.as_deref(),
            Some("brand-new.toml")
        );
    }

    /// What this version does not understand stays as it was built in, and is named: a field or a
    /// category of a later version, a damaged file, an address set the program does not hold.
    #[test]
    fn a_pack_this_version_cannot_read_stays_as_built_in() {
        let whole = LabelIndex::with_builtin().unwrap();
        let (set_file, okx, _) = with_set();
        let count = okx
            .lines()
            .find(|l| l.starts_with("count = "))
            .unwrap()
            .to_string();
        let (small, circle, _) = listed();
        for (file, text) in [
            (
                small,
                circle.replacen("[pack]\n", "[pack]\nlater_field = true\n", 1),
            ),
            (
                small,
                circle.replacen("[[group]]\n", "[[group]]\ncategory = \"a later one\"\n", 1),
            ),
            (small, circle[..circle.len() / 2].to_string()),
            (set_file, okx.replacen(&count, "count = 12", 1)),
            (
                set_file,
                okx.replacen("sha3_256 = \"", "sha3_256 = \"00", 1),
            ),
        ] {
            let mut packs = built_in();
            let at = packs.iter().position(|p| p.file == file).unwrap();
            assert_ne!(packs[at].text, text, "{file}");
            packs[at].text = text;
            let (index, passed) = LabelIndex::with_label_file(&packs).unwrap();
            assert_eq!(passed.len(), 1, "{passed:?}");
            assert_eq!(
                (passed[0].file.as_str(), passed[0].built_in_kept),
                (file, true)
            );
            assert!(!passed[0].why.is_empty());
            assert_eq!(passed[0].other_sets, file == set_file);
            assert_eq!(index, whole, "{file}: {}", passed[0].why);
        }
        // One the program has no version of is left out.
        let mut packs = built_in();
        let mut unknown = pack("brand-new", "Example Exchange");
        unknown.text = unknown.text.replace("licence", "license");
        packs.push(unknown);
        let (index, passed) = LabelIndex::with_label_file(&packs).unwrap();
        assert_eq!((passed.len(), passed[0].built_in_kept), (1, false));
        assert_eq!(index, whole);
    }

    /// A pack that names an address set the program holds may say something else about it.
    #[test]
    fn a_set_keeps_its_addresses_and_takes_new_words() {
        let (set_file, _, set_id) = with_set();
        let mut packs = built_in();
        let okx = packs.iter_mut().find(|p| p.file == set_file).unwrap();
        okx.text = okx
            .text
            .replacen("[pack]\n", "[pack]\nnamed_by = \"Example\"\n", 1);
        let (index, passed) = LabelIndex::with_label_file(&packs).unwrap();
        assert!(passed.is_empty(), "{passed:?}");
        let summary = |i: &LabelIndex| {
            let p = i.packs().iter().find(|p| p.meta.id == set_id).unwrap();
            (p.labels, p.origin.clone(), p.meta.named_by.clone())
        };
        let (labels, origin, _) = summary(&LabelIndex::with_builtin().unwrap());
        assert_eq!(origin, BUILT_IN);
        assert_eq!(
            summary(&index),
            (
                labels,
                FROM_LABEL_FILE.to_string(),
                Some("Example".to_string())
            )
        );
    }

    /// Two packs of one id: which is meant is not known, so the whole file is refused. A pack
    /// that moved to another file is not that: the file it left is simply not there.
    #[test]
    fn one_id_twice_refuses_the_file() {
        let (small, _, small_id) = listed();
        let mut packs = built_in();
        packs.push(UpdatePack {
            file: "zz-second.toml".into(),
            ..pack(&small_id, "Second")
        });
        let e = LabelIndex::with_label_file(&packs).unwrap_err();
        assert!(e.to_string().contains("holds it twice"), "{e}");
        packs.retain(|p| p.file != small);
        let (index, passed) = LabelIndex::with_label_file(&packs).unwrap();
        assert!(passed.is_empty());
        assert_eq!(
            index
                .packs()
                .iter()
                .find(|p| p.meta.id == small_id)
                .unwrap()
                .file
                .as_deref(),
            Some("zz-second.toml")
        );
        // The file it left holds something this version cannot read: the built-in version of it
        // does not come back beside the moved one.
        packs.insert(
            0,
            UpdatePack {
                file: small.into(),
                text: "not a pack".into(),
            },
        );
        let (index, passed) = LabelIndex::with_label_file(&packs).unwrap();
        assert_eq!(passed.len(), 1);
        let own: Vec<_> = index
            .packs()
            .iter()
            .filter(|p| p.meta.id == small_id)
            .collect();
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].file.as_deref(), Some("zz-second.toml"));
    }
}

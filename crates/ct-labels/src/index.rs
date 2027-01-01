//! In-memory label index.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use ct_core::entity::{CHANGE_COMES_BACK, LISTED_PERSONS_DEPOSIT};
use ct_core::{
    Address, Chain, Claim, CodeFamily, Confidence, EntityCategory, KeyFamily, Label, LabelLookup,
};

use crate::USER_PACK_ID;
use crate::compact::CompactSet;
use crate::error::LabelError;
use crate::pack::{AddressSet, Basis, PackFile, PackMeta};

/// A label with the pack it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelRecord {
    pub address: Address,
    pub entity: String,
    pub category: EntityCategory,
    pub confidence: Confidence,
    /// URL or reference where the label can be checked.
    pub source: String,
    pub note: Option<String>,
    pub pack_id: String,
    pub as_of: Option<String>,
    /// Who stands behind the label (ADR-0044); `None` for packs that do not say.
    pub basis: Option<Basis>,
    /// What the source calls the address, e.g. "reserve wallet".
    pub role: Option<String>,
    /// First and last date the source listed the address; `listed_to` is set once the source
    /// lists it no more.
    pub listed_from: Option<String>,
    pub listed_to: Option<String>,
    /// What the label does not establish, in the source's terms; shown beside it.
    pub caution: Option<String>,
    /// The third party whose grouping of addresses gave the name; `None` for every other label.
    pub named_by: Option<String>,
}

impl LabelRecord {
    /// "Nexo's account at Kraken", where the role says the wallet is one (ADR-0196).
    fn account_elsewhere(&self) -> Option<&str> {
        ct_core::entity::account_elsewhere(&self.entity, self.role.as_deref()?)
    }

    /// The name to show, as [`Label::shown`] gives it.
    pub fn shown(&self) -> &str {
        self.account_elsewhere().unwrap_or(&self.entity)
    }

    /// The note a trace carries: the pack's own note, else the role with the listing dates
    /// ("reserve wallet; listed 2026-10-31 to 2026-12-01").
    pub fn trace_note(&self) -> Option<String> {
        if let Some(caution) = &self.caution {
            // A trace's label carries one note: the warning goes first, so that every view and
            // report that prints the note prints the warning.
            let said = match &self.note {
                Some(note) => format!("{caution} {note}"),
                None => caution.clone(),
            };
            return Some(match self.account_elsewhere() {
                Some(account) => format!("{}; {account}", said.trim_end_matches('.')),
                None => said,
            });
        }
        if self.note.is_some() {
            return self.note.clone();
        }
        let listed = match (&self.listed_from, &self.listed_to) {
            (Some(from), Some(to)) => Some(format!("listed {from} to {to}")),
            (None, Some(to)) => Some(format!("listed until {to}")),
            (Some(from), None) => Some(format!("listed since {from}")),
            (None, None) => None,
        };
        match (&self.role, listed) {
            (Some(role), Some(listed)) => Some(format!("{role}; {listed}")),
            (Some(role), None) => Some(role.clone()),
            (None, listed) => listed,
        }
    }

    pub fn to_label(&self) -> Label {
        Label {
            address: self.address.clone(),
            entity: self.entity.clone(),
            category: self.category,
            claim: Claim::Attribution {
                source: self.pack_id.clone(),
                confidence: self.confidence,
                as_of: self.as_of.clone(),
                url: Some(self.source.clone()),
            },
            note: self.trace_note(),
        }
    }
}

/// [`PackSummary::origin`] of a pack compiled into the program.
pub const BUILT_IN: &str = "built-in";
/// [`PackSummary::origin`] of a pack taken from a fetched label file (ADR-0130).
pub const FROM_LABEL_FILE: &str = "label file";

#[derive(Debug, Clone, PartialEq)]
pub struct PackSummary {
    pub meta: PackMeta,
    pub labels: usize,
    /// Contract codes the pack lists (ADR-0127): each names every contract that holds it, none
    /// of them counted among `labels`.
    pub codes: usize,
    /// Keys the pack lists (ADR-0132): each names every shared-signature address that has it,
    /// none of them counted among `labels`.
    pub keys: usize,
    /// Wallets the pack lists as paying a company's deposit addresses' fees (ADR-0150), none of
    /// them counted among `labels`.
    pub lenders: usize,
    /// Addresses the pack says a wallet's change comes back to (ADR-0149): it names none of
    /// them, and they are not counted among `labels`.
    pub changes: usize,
    /// Where it was loaded from: [`BUILT_IN`], [`FROM_LABEL_FILE`] or a file path.
    pub origin: String,
    /// The pack's file name, never its folder (built-in packs: their file in `data/labels`);
    /// `None` for a pack added without a file ([`LabelIndex::add_pack`]).
    pub file: Option<String>,
    /// SHA3-256 of the pack file (lowercase hex): which version of the pack was used. Anyone
    /// can check it against the file (`openssl dgst -sha3-256 <file>`). A pack added without
    /// its file ([`LabelIndex::add_pack`]) is hashed as [`PackFile::to_toml`] writes it.
    pub digest: String,
}

/// SHA3-256 of `bytes`, lowercase hex.
pub fn sha3_hex(bytes: &[u8]) -> String {
    use sha3::{Digest, Sha3_256};
    Sha3_256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// All loaded labels, indexed by address.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LabelIndex {
    packs: Vec<PackSummary>,
    /// Each address with the labels of the groups that list it. A group's label is kept once
    /// and shared by all of its addresses (its `address` is a placeholder, filled in at
    /// lookup): an address costs itself and a pointer, not a copy of the group's words.
    by_address: HashMap<Address, Vec<Arc<LabelRecord>>>,
    /// Large address lists of built-in packs, searched in place (ADR-0062).
    sets: Vec<IndexedSet>,
    /// Contracts known by their code (ADR-0127), by chain and code hash. A pack loaded later
    /// answers first, as with everything it repeats.
    codes: HashMap<(Chain, String), Vec<CodeFamily>>,
    /// Shared-signature addresses known by their keys (ADR-0132), by each key.
    keys: HashMap<String, Vec<KeyFamily>>,
    /// Wallets that pay the fees of one company's deposit addresses only (ADR-0150).
    lenders: HashMap<Address, Vec<FeeLender>>,
    /// Addresses a wallet's change comes back to (ADR-0149), each with the pack that says so.
    changes: HashMap<Address, Vec<String>>,
    /// Addresses nothing is said of ([`LabelIndex::without`]); empty in the app.
    hidden: HashSet<Address>,
}

/// A wallet a pack lists as paying the fees of one company's deposit addresses only (ADR-0150):
/// when it was seen doing so. Whose it is, is what its own label says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeeLender {
    /// First and last day it was seen so, as Unix seconds (0:00 UTC).
    pub first: u64,
    pub last: u64,
    /// In how many of the periods read, and the addresses it lent to over all of them.
    pub periods: u32,
    pub addresses: u64,
    /// The pack that lists it, and its date.
    pub source: String,
    pub as_of: Option<String>,
}

/// One address set of a pack: what its addresses are, and the sorted records.
#[derive(Debug, Clone, PartialEq)]
struct IndexedSet {
    chain: ct_core::Chain,
    /// The one Bitcoin address form the set holds; `None` on the account chains.
    form: Option<ct_core::BitcoinAddressKind>,
    /// Bytes of one record: all of an address's, or the first `key_bytes` of them.
    record: usize,
    /// Bytes of a whole address of the set's form.
    full: usize,
    /// Addresses of a `key_bytes` set in full, for tests (its records cannot be read back).
    #[cfg_attr(not(test), allow(dead_code))]
    sample: Vec<String>,
    /// The label of every address in the set; its `address` is a placeholder.
    label: LabelRecord,
    /// The records, in their compact form (ADR-0087), searched where they lie.
    records: CompactSet,
}

/// An address as the sets compare it, computed once per lookup: its chain, its Bitcoin form,
/// and the bytes it stands for (an account address's 20, a Bitcoin address's program).
struct SetKey {
    chain: ct_core::Chain,
    form: Option<ct_core::BitcoinAddressKind>,
    bytes: Vec<u8>,
}

impl SetKey {
    fn of(address: &Address) -> Option<Self> {
        let chain = address.chain();
        if chain == ct_core::Chain::Bitcoin {
            let (kind, program) = address.bitcoin_program()?;
            return Some(Self {
                chain,
                form: Some(kind),
                bytes: program,
            });
        }
        let hex = address.account_hex()?;
        let bytes = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        Some(Self {
            chain,
            form: None,
            bytes,
        })
    }
}

impl IndexedSet {
    fn count(&self) -> usize {
        self.records.len()
    }

    /// Whether the set holds `address` (tests; lookups compute the key once, `holds_key`).
    #[cfg(test)]
    fn holds(&self, address: &Address) -> bool {
        SetKey::of(address).is_some_and(|k| self.holds_key(&k))
    }

    /// Whether the set holds the address `key` stands for: a search of its compact records.
    fn holds_key(&self, key: &SetKey) -> bool {
        self.key_of(key).is_some_and(|k| self.records.contains(k))
    }

    /// An address's key as this set's record: an account address's 20 bytes, or the bytes a
    /// Bitcoin address of the set's form stands for; for a set that keeps the first bytes of
    /// each address (`key_bytes`), those. `None` for an address the set cannot hold.
    fn key_of<'k>(&self, key: &'k SetKey) -> Option<&'k [u8]> {
        (key.chain == self.chain && key.form == self.form && key.bytes.len() == self.full)
            .then(|| &key.bytes[..self.record])
    }

    #[cfg(test)]
    fn key(&self, address: &Address) -> Option<Vec<u8>> {
        SetKey::of(address).and_then(|k| self.key_of(&k).map(<[u8]>::to_vec))
    }

    /// Whether one of `records` (the set's, decoded) equals `address`'s key, by a binary search
    /// of them (tests only).
    #[cfg(test)]
    fn listed_in(&self, records: &[u8], address: &Address) -> bool {
        let Some(key) = self.key(address) else {
            return false;
        };
        crate::compact::binary_search(records, self.record, &key)
    }

    /// The address a whole record stands for (tests only).
    #[cfg(test)]
    fn address(&self, record: &[u8]) -> Address {
        let hex: String = record.iter().map(|b| format!("{b:02x}")).collect();
        match (self.form, self.chain) {
            (Some(form), _) => Address::bitcoin_from_program(form, record).unwrap(),
            (None, ct_core::Chain::Tron) => Address::tron_from_hex(&format!("41{hex}")).unwrap(),
            (None, chain) => Address::parse(chain, &format!("0x{hex}")).unwrap(),
        }
    }
}

impl LabelIndex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Addresses the built-in packs list ([`Self::listed`]), counted without keeping their index.
    pub fn builtin_listed() -> Result<usize, LabelError> {
        Ok(Self::parse_builtin()?.listed())
    }

    /// Index of the packs compiled into the binary. Parsed once per process and cloned after
    /// that (the user's packs are loaded over a fresh copy each time labels are reloaded).
    pub fn with_builtin() -> Result<Self, LabelError> {
        static BUILTIN: std::sync::OnceLock<LabelIndex> = std::sync::OnceLock::new();
        if let Some(index) = BUILTIN.get() {
            return Ok(index.clone());
        }
        let index = Self::parse_builtin()?;
        Ok(BUILTIN.get_or_init(|| index).clone())
    }

    /// Parses every built-in pack. The file of address sets is checked meanwhile, on other
    /// threads (ADR-0092): its digests take about as long as the packs' text.
    fn parse_builtin() -> Result<Self, LabelError> {
        let check = std::thread::spawn(|| crate::builtin_sets().map(|_| ()));
        let packs = crate::builtin_packs()
            .iter()
            .map(|(name, text)| Ok((*name, *text, PackFile::parse(text, name)?)))
            .collect::<Result<Vec<_>, LabelError>>();
        // Its answer is kept: the sets' first reader below gets it, an error included.
        let _ = check.join();
        let mut index = Self::new();
        for (name, text, pack) in packs? {
            index.add_parsed(pack, text, name, BUILT_IN)?;
        }
        Ok(index)
    }

    /// Add a pack. A pack with the same id as an existing one replaces it (so a freshly
    /// downloaded OFAC list replaces the built-in snapshot).
    pub fn add_pack(&mut self, pack: PackFile, origin: &str) -> Result<usize, LabelError> {
        let digest = sha3_hex(pack.to_toml().as_bytes());
        self.insert(pack, origin, digest, None)
    }

    /// Parse a pack file's text and add it ([`Self::add_pack`]), recording the file's digest.
    pub fn add_pack_text(
        &mut self,
        text: &str,
        name_for_errors: &str,
        origin: &str,
    ) -> Result<usize, LabelError> {
        let pack = PackFile::parse(text, name_for_errors)?;
        self.add_parsed(pack, text, name_for_errors, origin)
    }

    /// Adds a pack parsed from `text`, recording the file's digest. An error leaves the index
    /// as it was.
    pub(crate) fn add_parsed(
        &mut self,
        pack: PackFile,
        text: &str,
        name_for_errors: &str,
        origin: &str,
    ) -> Result<usize, LabelError> {
        let file = Path::new(name_for_errors)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        self.insert(pack, origin, sha3_hex(text.as_bytes()), file)
    }

    fn insert(
        &mut self,
        pack: PackFile,
        origin: &str,
        digest: String,
        file: Option<String>,
    ) -> Result<usize, LabelError> {
        // Everything that can fail comes before the pack of the same id is taken out: a pack
        // that is refused never costs the one it would have replaced.
        let groups = pack.group_addresses()?;
        let sets = self.read_sets(&pack, origin)?;
        let codes: Vec<((Chain, String), CodeFamily)> = pack
            .code_rows()?
            .into_iter()
            .map(|(row, pays)| {
                let family = CodeFamily {
                    pays,
                    contracts: row.contracts,
                    paying: row.paying,
                    source: pack.pack.id.clone(),
                    as_of: pack.pack.as_of.clone(),
                };
                ((row.chain, row.keccak256.clone()), family)
            })
            .collect();
        let keys: Vec<KeyFamily> = pack
            .key_rows()?
            .into_iter()
            .map(|(row, named_by)| KeyFamily {
                keys: row.keys.clone(),
                needs: row.needs,
                of: row.of,
                named_by,
                addresses: row.addresses,
                named: row.named,
                source: pack.pack.id.clone(),
                as_of: pack.pack.as_of.clone(),
            })
            .collect();
        let lenders: Vec<(Address, FeeLender)> = pack
            .lender_rows()?
            .into_iter()
            .map(|(row, address, first, last)| {
                let lender = FeeLender {
                    first,
                    last,
                    periods: row.periods,
                    addresses: row.addresses,
                    source: pack.pack.id.clone(),
                    as_of: pack.pack.as_of.clone(),
                };
                (address, lender)
            })
            .collect();
        let changes: Vec<Address> = pack.change_rows()?.into_iter().map(|(_, a)| a).collect();
        let id = pack.pack.id.clone();
        if self.packs.iter().any(|p| p.meta.id == id) {
            self.packs.retain(|p| p.meta.id != id);
            for list in self.by_address.values_mut() {
                list.retain(|r| r.pack_id != id);
            }
            self.by_address.retain(|_, list| !list.is_empty());
            self.sets.retain(|s| s.label.pack_id != id);
            for list in self.codes.values_mut() {
                list.retain(|f| f.source != id);
            }
            self.codes.retain(|_, list| !list.is_empty());
            for list in self.keys.values_mut() {
                list.retain(|f| f.source != id);
            }
            self.keys.retain(|_, list| !list.is_empty());
            for list in self.lenders.values_mut() {
                list.retain(|l| l.source != id);
            }
            self.lenders.retain(|_, list| !list.is_empty());
            for list in self.changes.values_mut() {
                list.retain(|pack| *pack != id);
            }
            self.changes.retain(|_, list| !list.is_empty());
        }
        let mut count = sets.iter().map(IndexedSet::count).sum::<usize>();
        self.sets.extend(sets);
        for (group, addresses) in groups {
            let record = Arc::new(group_label(&pack, group));
            count += addresses.len();
            for address in addresses {
                let list = self.by_address.entry(address).or_default();
                if !list.iter().any(|r| **r == *record) {
                    list.push(Arc::clone(&record));
                }
            }
        }
        let code_count = codes.len();
        for (key, family) in codes {
            self.codes.entry(key).or_default().push(family);
        }
        let key_count = keys.iter().map(|f| f.keys.len()).sum();
        for family in keys {
            for key in &family.keys {
                let list = self.keys.entry(key.clone()).or_default();
                list.push(family.clone());
            }
        }
        let lender_count = lenders.len();
        for (address, lender) in lenders {
            self.lenders.entry(address).or_default().push(lender);
        }
        let change_count = changes.len();
        for address in changes {
            self.changes.entry(address).or_default().push(id.clone());
        }
        self.packs.push(PackSummary {
            meta: pack.pack,
            labels: count,
            codes: code_count,
            keys: key_count,
            lenders: lender_count,
            changes: change_count,
            origin: origin.to_string(),
            file,
            digest,
        });
        Ok(count)
    }

    /// A pack's address sets, each with its built-in file. Only built-in packs have them, and a
    /// label file's packs that name the same ones (`update.rs`): a pack of the user's names a
    /// file this program does not hold.
    fn read_sets(&self, pack: &PackFile, origin: &str) -> Result<Vec<IndexedSet>, LabelError> {
        let invalid = |detail: String| LabelError::Invalid {
            pack: pack.pack.id.clone(),
            detail,
        };
        let mut out = Vec::new();
        for set in &pack.sets {
            if origin != BUILT_IN && origin != FROM_LABEL_FILE {
                return Err(invalid(
                    "address sets ([[set]]) are for built-in packs only: list the addresses in a [[group]]".into(),
                ));
            }
            let bytes = crate::builtin_sets()?
                .iter()
                .find(|(name, _)| *name == set.file)
                .map(|(_, bytes)| *bytes)
                .ok_or_else(|| {
                    invalid(format!("address set file {:?} is not built in", set.file))
                })?;
            let records = CompactSet::parse(bytes)
                .map_err(|e| invalid(format!("address set {:?}: {e}", set.file)))?;
            let record = set.record();
            if records.len() != set.count || records.record() != record {
                return Err(invalid(format!(
                    "address set {:?} holds {} records of {}, not {} records of {record}",
                    set.file,
                    records.len(),
                    records.record(),
                    set.count
                )));
            }
            out.push(IndexedSet {
                chain: set.chain,
                form: set.form,
                record,
                full: set.full_record(),
                sample: set.sample.clone(),
                label: set_label(pack, set),
                records,
            });
        }
        Ok(out)
    }

    /// Load every `*.toml` pack in `dir` (sorted by file name). A missing folder is fine.
    /// As [`Self::load_dir`], but a pack that cannot be read or parsed is skipped and
    /// reported (one damaged file must not stop the app); returns labels added and problems.
    pub fn load_dir_lenient(&mut self, dir: &Path) -> (usize, Vec<String>) {
        self.load_dir_unless(dir, |_, _| false)
    }

    /// [`Self::load_dir_lenient`] for the folder of the user's own packs. OFAC's list downloaded
    /// there counts only while it is newer than the one in the index: it used to stand in for
    /// the built-in one for good, also after a newer one came with the program (ADR-0130).
    pub fn load_user_dir(&mut self, dir: &Path) -> (usize, Vec<String>) {
        self.load_dir_unless(dir, |index, pack| {
            pack.pack.id == crate::ofac::OFAC_PACK_ID
                && index
                    .packs
                    .iter()
                    .any(|p| p.meta.id == pack.pack.id && p.meta.as_of >= pack.pack.as_of)
        })
    }

    /// [`Self::load_dir_lenient`] without the packs `passed_over` names.
    fn load_dir_unless(
        &mut self,
        dir: &Path,
        passed_over: impl Fn(&Self, &PackFile) -> bool,
    ) -> (usize, Vec<String>) {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (0, Vec::new()),
            Err(e) => return (0, vec![format!("{}: {e}", dir.display())]),
        };
        let mut paths: Vec<_> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        paths.sort();
        let mut total = 0;
        let mut problems = Vec::new();
        for p in paths {
            let name = p.display().to_string();
            let loaded = std::fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    let pack = PackFile::parse(&text, &name).map_err(|e| e.to_string())?;
                    if passed_over(self, &pack) {
                        return Ok(0);
                    }
                    self.add_parsed(pack, &text, &name, &name)
                        .map_err(|e| e.to_string())
                });
            match loaded {
                Ok(n) => total += n,
                Err(e) => problems.push(format!("label pack {name} was skipped: {e}")),
            }
        }
        (total, problems)
    }

    pub fn load_dir(&mut self, dir: &Path) -> Result<usize, LabelError> {
        let io = |e| LabelError::Io {
            path: dir.display().to_string(),
            source: e,
        };
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(io(e)),
        };
        let mut paths: Vec<_> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        paths.sort();
        let mut total = 0;
        for p in paths {
            let text = std::fs::read_to_string(&p).map_err(|e| LabelError::Io {
                path: p.display().to_string(),
                source: e,
            })?;
            let name = p.display().to_string();
            total += self.add_pack_text(&text, &name, &name)?;
        }
        Ok(total)
    }

    /// This index without every label `out` picks, and with nothing known of the `hidden`
    /// addresses, whichever pack lists them: for measuring what the app says of an address whose
    /// own label is not to be used (ADR-0154). Which packs it stands on is not changed.
    pub fn without(
        mut self,
        hidden: impl IntoIterator<Item = Address>,
        out: impl Fn(&LabelRecord) -> bool,
    ) -> Self {
        self.hidden.extend(hidden);
        for list in self.by_address.values_mut() {
            list.retain(|r| !out(r));
        }
        let hidden = &self.hidden;
        self.by_address
            .retain(|a, list| !list.is_empty() && !hidden.contains(a));
        self.sets.retain(|s| !out(&s.label));
        self.lenders.retain(|a, _| !hidden.contains(a));
        self.changes.retain(|a, _| !hidden.contains(a));
        self
    }

    /// Every label for `address`, best first.
    pub fn all(&self, address: &Address) -> Vec<Cow<'_, LabelRecord>> {
        if self.hidden.contains(address) {
            return Vec::new();
        }
        let mut v: Vec<Cow<'_, LabelRecord>> = self
            .by_address
            .get(address)
            .map(|l| {
                l.iter()
                    .map(|r| {
                        Cow::Owned(LabelRecord {
                            address: address.clone(),
                            ..LabelRecord::clone(r)
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The address's key is worked out once, not once per set: there are hundreds of sets.
        if let Some(key) = (!self.sets.is_empty())
            .then(|| SetKey::of(address))
            .flatten()
        {
            for set in self.sets.iter().filter(|s| s.holds_key(&key)) {
                v.push(Cow::Owned(LabelRecord {
                    address: address.clone(),
                    ..set.label.clone()
                }));
            }
        }
        v.sort_by_key(|r| rank(r));
        v
    }

    /// A person's entry on a sanctions list and the service the same address is a deposit address
    /// at, where the packs hold both (ADR-0165). `None` where the service's label is a weak one.
    pub fn listed_customer(&self, address: &Address) -> Option<(LabelRecord, LabelRecord)> {
        let all = self.all(address);
        let person = all.first().filter(|r| listed_person(r))?;
        let service = all.iter().find(|r| customer_deposit(r))?;
        Some((LabelRecord::clone(person), LabelRecord::clone(service)))
    }

    pub fn packs(&self) -> &[PackSummary] {
        &self.packs
    }

    /// One digest for all the label data in use: SHA3-256 over each pack's id and digest,
    /// sorted by id (`id digest` lines). Two indexes with the same packs give the same value.
    pub fn digest(&self) -> String {
        let mut lines: Vec<String> = self
            .packs
            .iter()
            .map(|p| format!("{} {}\n", p.meta.id, p.digest))
            .collect();
        lines.sort();
        sha3_hex(lines.concat().as_bytes())
    }

    /// Number of labelled addresses (an address in a set and in a group counts twice; a test
    /// keeps those of the built-in packs to a handful).
    pub fn len(&self) -> usize {
        self.by_address.len() + self.set_addresses()
    }

    /// Addresses the packs list themselves, each once; those in address sets not counted.
    pub fn listed(&self) -> usize {
        self.by_address.len()
    }

    /// Addresses held in address sets.
    fn set_addresses(&self) -> usize {
        self.sets.iter().map(IndexedSet::count).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.by_address.is_empty() && self.sets.is_empty()
    }
}

/// The label every address of a group carries (its address is filled in at lookup).
fn group_label(pack: &PackFile, g: &crate::pack::Group) -> LabelRecord {
    LabelRecord {
        // A placeholder, replaced by the address asked about.
        address: Address::bitcoin_p2pkh([0; 20]),
        entity: g.entity.clone(),
        category: g.category.unwrap_or(pack.pack.category),
        confidence: g.confidence.unwrap_or(pack.pack.confidence),
        source: g.source.clone().unwrap_or_else(|| pack.pack.source.clone()),
        note: g.note.clone(),
        pack_id: pack.pack.id.clone(),
        as_of: pack.pack.as_of.clone(),
        basis: g.basis.or(pack.pack.basis),
        role: g.role.clone(),
        listed_from: g.listed_from.clone(),
        listed_to: g.listed_to.clone(),
        caution: g.caution.clone().or_else(|| pack.pack.caution.clone()),
        named_by: pack.pack.named_by.clone(),
    }
}

/// The label every address of a set carries (its address is filled in at lookup).
fn set_label(pack: &PackFile, set: &AddressSet) -> LabelRecord {
    LabelRecord {
        // A placeholder, replaced by the address asked about.
        address: Address::bitcoin_p2pkh([0; 20]),
        entity: set.entity.clone(),
        category: set.category.unwrap_or(pack.pack.category),
        confidence: set.confidence.unwrap_or(pack.pack.confidence),
        source: set
            .source
            .clone()
            .unwrap_or_else(|| pack.pack.source.clone()),
        note: set.note.clone(),
        pack_id: pack.pack.id.clone(),
        as_of: pack.pack.as_of.clone(),
        basis: set.basis.or(pack.pack.basis),
        role: set.role.clone(),
        listed_from: set.listed_from.clone(),
        listed_to: set.listed_to.clone(),
        caution: set.caution.clone().or_else(|| pack.pack.caution.clone()),
        named_by: pack.pack.named_by.clone(),
    }
}

/// A sanctions list's entry for a person, as its note says it ("SDN uid …; Individual; …").
fn listed_person(r: &LabelRecord) -> bool {
    r.category == EntityCategory::Sanctioned
        && r.note
            .as_deref()
            .is_some_and(|n| n.split(';').any(|p| p.trim() == "Individual"))
}

/// A label that says, as more than a weak one, that a service gave the address to a customer to
/// pay into: what is paid out of it is the service's own.
fn customer_deposit(r: &LabelRecord) -> bool {
    r.category != EntityCategory::Sanctioned
        && r.category.is_endpoint()
        && r.confidence > Confidence::Low
        && r.role.as_deref().is_some_and(|role| {
            role.starts_with("deposit address") || role.starts_with("customer deposit address")
        })
}

/// Sort key: strongest confidence, then sanctions (most important to surface), then the
/// user's own labels, then a listed organisation before a listed person (it stops a trace, whichever
/// list was loaded last), then what the entity itself publishes (ADR-0044), then the label that says the
/// wallet is the company's account at another one (ADR-0196), then load order.
fn rank(r: &LabelRecord) -> (std::cmp::Reverse<Confidence>, bool, bool, bool, bool, bool) {
    (
        std::cmp::Reverse(r.confidence),
        r.category != EntityCategory::Sanctioned,
        r.pack_id != USER_PACK_ID,
        listed_person(r),
        r.basis != Some(Basis::EntityPublished),
        r.account_elsewhere().is_none(),
    )
}

impl LabelIndex {
    /// The wallet as a payer of one company's deposit addresses' fees, where a pack lists it so
    /// (the pack loaded last).
    pub fn fee_lender(&self, address: &Address) -> Option<&FeeLender> {
        self.lenders.get(address).and_then(|list| list.last())
    }
}

impl LabelLookup for LabelIndex {
    /// The strongest label. A listed person's address that is a deposit address at a service goes
    /// by the service's label: the money paid in is the service's to move, so nothing after it is
    /// the person's (ADR-0165). The listing is said beside it, `Self::listed_customer`.
    fn lookup(&self, address: &Address) -> Option<Label> {
        let all = self.all(address);
        let first = all.first()?;
        let deposit = match listed_person(first) {
            true => all.iter().find(|r| customer_deposit(r)),
            false => None,
        };
        let mut label = deposit.unwrap_or(first).to_label();
        // Said in the note, as a pack that knows it from the service itself says it: what a
        // trace was told is then whole in the labels it keeps.
        let mut say = |words: &str| {
            let note = label.note.take();
            label.note = Some(match note {
                Some(n) => format!("{}; {words}", n.trim_end_matches('.')),
                None => words.to_string(),
            });
        };
        if deposit.is_some() {
            say(LISTED_PERSONS_DEPOSIT);
        }
        if self.changes.contains_key(address) {
            say(CHANGE_COMES_BACK);
        }
        Some(label)
    }

    fn listed(&self, address: &Address) -> Option<Label> {
        self.listed_customer(address).map(|(p, _)| p.to_label())
    }

    fn by_code(&self, chain: Chain, code_hash: &str) -> Option<CodeFamily> {
        self.codes
            .get(&(chain, code_hash.to_ascii_lowercase()))
            .and_then(|list| list.last())
            .cloned()
    }

    fn by_key(&self, x: &str) -> Option<KeyFamily> {
        self.keys.get(x).and_then(|list| list.last()).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::Chain;

    /// ADR-0196: a company's account at another company is shown as one, a caution or not.
    #[test]
    fn a_companys_account_at_another_is_shown_as_one() {
        const A: &str = "17UVSMegvrzfobKC82dHXpZLtLcqzW9stF";
        let a = Address::parse(Chain::Bitcoin, A).unwrap();
        for caution in ["", "caution = \"Worked out.\"\n"] {
            let text = format!(
                "[pack]\nid = \"t\"\ntitle = \"T\"\nsource = \"https://example.org\"\nlicence = \"CC0-1.0\"\n\
                 category = \"wallet_service\"\nconfidence = \"medium\"\n{caution}\n[[group]]\nentity = \"Nexo\"\n\
                 role = \"Nexo's account at Kraken; it collects customers' deposits\"\nbitcoin = [\"{A}\"]\n"
            );
            let mut index = LabelIndex::new();
            index.add_pack_text(&text, "t", BUILT_IN).unwrap();
            let label = index.lookup(&a).unwrap();
            assert_eq!(label.entity, "Nexo");
            assert_eq!(label.shown(), "Nexo's account at Kraken");
            assert_eq!(index.all(&a)[0].shown(), label.shown());
            assert_eq!(index.shown_name(&a).unwrap(), label.shown());
            assert_eq!(
                caution.is_empty(),
                !label.note.unwrap().contains("Worked out")
            );
        }
    }

    /// ADR-0165: a listed person's address goes by the service it is a deposit address at.
    #[test]
    fn a_listed_persons_deposit_address_goes_by_the_service() {
        const A: &str = "17UVSMegvrzfobKC82dHXpZLtLcqzW9stF";
        let a = Address::parse(Chain::Bitcoin, A).unwrap();
        let index = |kind: &str, role: &str, confidence: &str| {
            let mut index = LabelIndex::new();
            for (id, rest) in [
                (
                    "test-sdn",
                    format!(
                        "category = \"sanctioned\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"A PERSON\"\n\
                         note = \"SDN uid 1; {kind}; programs: CYBER2\"\nlisted_from = \"2020-03-02\"\n"
                    ),
                ),
                (
                    "test-wallets",
                    format!(
                        "category = \"exchange\"\nconfidence = \"{confidence}\"\n\n[[group]]\nentity = \"An Exchange\"\n\
                         role = \"{role}\"\n"
                    ),
                ),
            ] {
                let text = format!(
                    "[pack]\nid = \"{id}\"\ntitle = \"T\"\nsource = \"https://example.org\"\nlicence = \"CC0-1.0\"\n{rest}bitcoin = [\"{A}\"]\n"
                );
                index.add_pack_text(&text, id, BUILT_IN).unwrap();
            }
            index
        };
        const DEPOSIT: &str = "deposit address of one customer at the exchange";
        let both = index("Individual", DEPOSIT, "medium");
        let label = both.lookup(&a).unwrap();
        assert_eq!(label.entity, "An Exchange");
        assert_eq!(
            label.note.unwrap(),
            format!("{DEPOSIT}; {LISTED_PERSONS_DEPOSIT}")
        );
        assert_eq!(
            both.shown_name(&a).unwrap(),
            "On a sanctions list (A PERSON): An Exchange"
        );
        let (person, service) = both.listed_customer(&a).unwrap();
        assert_eq!(
            (person.entity.as_str(), service.entity.as_str()),
            ("A PERSON", "An Exchange")
        );
        // The address's own page still says the listing first.
        assert_eq!(both.all(&a)[0].entity, "A PERSON");
        // A listed company, a weak label and a label that says something else change nothing.
        for (kind, role, confidence) in [
            ("Entity", DEPOSIT, "medium"),
            ("Individual", DEPOSIT, "low"),
            (
                "Individual",
                "wallet that collects customers' deposits",
                "medium",
            ),
        ] {
            let index = index(kind, role, confidence);
            assert_eq!(index.lookup(&a).unwrap().entity, "A PERSON");
            assert!(index.listed_customer(&a).is_none());
        }
    }

    /// An address two sanctions lists give, one for an organisation and one for a person, goes by the
    /// organisation whichever list was loaded last: a trace stops there also after a list was fetched again.
    #[test]
    fn a_listed_organisation_comes_before_a_listed_person_in_any_order() {
        const A: &str = "17UVSMegvrzfobKC82dHXpZLtLcqzW9stF";
        let a = Address::parse(Chain::Bitcoin, A).unwrap();
        let mut index = LabelIndex::new();
        let mut add = |id: &str, entity: &str, note: &str| {
            let text = format!(
                "[pack]\nid = \"{id}\"\ntitle = \"T\"\nsource = \"https://example.org\"\nlicence = \"CC0-1.0\"\n\
                 category = \"sanctioned\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"{entity}\"\n{note}bitcoin = [\"{A}\"]\n"
            );
            index.add_pack_text(&text, id, BUILT_IN).unwrap();
            index.lookup(&a).unwrap().entity
        };
        let person = "note = \"On this list; Individual\"\n";
        assert_eq!(add("list-b", "A PERSON", person), "A PERSON");
        assert_eq!(add("list-a", "AN ORGANISATION", ""), "AN ORGANISATION");
        assert_eq!(add("list-b", "A PERSON", person), "AN ORGANISATION");
        assert_eq!(add("list-a", "AN ORGANISATION", ""), "AN ORGANISATION");
    }

    /// The built-in packs hold such addresses, on all three chains.
    #[test]
    fn built_in_listed_persons_addresses_at_services() {
        let index = LabelIndex::with_builtin().unwrap();
        for (chain, a, service) in [
            (
                Chain::Bitcoin,
                "17UVSMegvrzfobKC82dHXpZLtLcqzW9stF",
                "Huobi (HTX)",
            ),
            (
                Chain::Ethereum,
                "0xd882cfc20f52f2599d84b8e8d58c7fb62cfe344b",
                "Bitfinex",
            ),
            (Chain::Tron, "TFksjBcHPYqgAax2USheQuaT1ydRKyZRdg", "Bybit"),
        ] {
            let a = Address::parse(chain, a).unwrap();
            assert_eq!(index.lookup(&a).unwrap().entity, service);
            assert_eq!(
                index.listed_customer(&a).unwrap().0.category,
                EntityCategory::Sanctioned
            );
        }
    }

    #[test]
    fn an_index_without_some_labels_says_nothing_of_them_and_of_hidden_addresses() {
        let text = |id: &str, entity: &str, addresses: &str| {
            format!(
                "[pack]\nid = \"{id}\"\ntitle = \"t\"\nsource = \"https://example.org\"\nlicence = \"CC0\"\ncategory = \"exchange\"\nconfidence = \"medium\"\n\n[[group]]\nentity = \"{entity}\"\nbitcoin = [{addresses}]\n"
            )
        };
        let (a, b) = (
            "1BoatSLRHtKNngkdXEeobR76b53LETtpyT",
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        );
        let mut index = LabelIndex::new();
        index
            .add_pack_text(
                &text("one", "One", &format!("\"{a}\", \"{b}\"")),
                "one",
                "x",
            )
            .unwrap();
        index
            .add_pack_text(&text("two", "Two", &format!("\"{b}\"")), "two", "x")
            .unwrap();
        let (a, b) = (
            Address::parse(Chain::Bitcoin, a).unwrap(),
            Address::parse(Chain::Bitcoin, b).unwrap(),
        );
        let left = index.clone().without([], |r| r.pack_id == "one");
        assert!(left.lookup(&a).is_none());
        assert_eq!(left.lookup(&b).unwrap().entity, "Two");
        let hidden = index.without([b.clone()], |_| false);
        assert_eq!(hidden.lookup(&a).unwrap().entity, "One");
        assert!(hidden.lookup(&b).is_none());
        // Address sets, the large lists: a hidden address is not found there either.
        let index = LabelIndex::with_builtin().unwrap();
        let set = index.sets.iter().find(|s| !s.sample.is_empty()).unwrap();
        let held = Address::parse(set.chain, &set.sample[0]).unwrap();
        let pack = set.label.pack_id.clone();
        assert!(index.lookup(&held).is_some());
        let gone = index.clone().without([], |r| r.pack_id == pack);
        assert!(gone.all(&held).iter().all(|r| r.pack_id != pack));
        assert!(
            index
                .without([held.clone()], |_| false)
                .lookup(&held)
                .is_none()
        );
    }

    /// "About 39.4 million" or "about 545,000" as a number.
    fn about(text: &str) -> Option<f64> {
        let mut words = text.split_whitespace();
        let n: f64 = words.next()?.replace(',', "").parse().ok()?;
        Some(match words.next() {
            Some("million") => n * 1e6,
            _ => n,
        })
    }

    /// The README's count of the labelled addresses that ship with the app, and the size of
    /// the largest list, are what the built-in index holds, to within 2% (the README says "about").
    #[test]
    fn the_readme_states_the_number_of_built_in_labels() {
        let readme = include_str!("../../../README.md");
        let start = readme
            .find("labelled addresses ship with the app")
            .expect("README.md states how many labelled addresses ship");
        let sentence_start = readme[..start].rfind("About ").expect("About N") + "About ".len();
        let end = start + readme[start..].find(". ").expect("the sentence ends");
        let figures: Vec<f64> = std::iter::once(&readme[sentence_start..start])
            .chain(readme[start..end].split("about ").skip(1))
            .map(|t| about(t).unwrap_or_else(|| panic!("a number in {t:?}")))
            .collect();
        let index = LabelIndex::with_builtin().unwrap();
        let near = |stated: f64, n: f64| (stated - n).abs() <= n * 0.02;
        let all = index.len() as f64;
        assert!(near(figures[0], all), "{figures:?}: the index has {all}");
        // The sets it names, by their sizes: each is one pack's.
        assert_eq!(figures.len(), 2, "{figures:?}");
        for stated in &figures[1..] {
            let one = |p: &&PackSummary| near(*stated, p.labels as f64);
            assert_eq!(
                index.packs().iter().filter(one).count(),
                1,
                "README.md says about {stated} for a set: no one pack holds that many"
            );
        }
    }

    /// The built-in address sets (ADR-0062): each, decoded from the compact form it ships in
    /// (ADR-0087), is what its pack states (count and SHA3-256 of the source file, so the
    /// decoded records are that file byte for byte), its records ascend without a repeat, and
    /// every address in one is found with the set's label, on its own chain only.
    #[test]
    fn built_in_address_sets_are_sound_and_found() {
        let index = LabelIndex::with_builtin().unwrap();
        assert!(
            !index.sets.is_empty(),
            "the OKX deposit addresses are built in"
        );
        // Every file is named by a set: none is shipped unused.
        for (file, _) in crate::builtin_sets().unwrap() {
            assert!(
                index.sets.iter().any(|s| crate::builtin_sets()
                    .unwrap()
                    .iter()
                    .any(|(n, b)| n == file && std::ptr::eq(*b, s.records.bytes()))),
                "{file} belongs to a pack"
            );
        }
        let stated: HashMap<String, AddressSet> = crate::builtin_packs()
            .iter()
            .flat_map(|(name, text)| PackFile::parse(text, name).unwrap().sets)
            .map(|set| (set.file.clone(), set))
            .collect();
        for set in &index.sets {
            let (file, _) = crate::builtin_sets()
                .unwrap()
                .iter()
                .find(|(_, b)| std::ptr::eq(*b, set.records.bytes()))
                .unwrap();
            let pack_set = &stated[*file];
            let records = set.records.decode();
            let record = pack_set.record();
            assert_eq!(record, set.record, "{file}");
            assert_eq!(records.len(), pack_set.count * record, "{file}");
            assert_eq!(sha3_hex(&records), pack_set.sha3_256, "{file}");
            let ascending = records
                .chunks_exact(record)
                .zip(records.chunks_exact(record).skip(1))
                .all(|(a, b)| a < b);
            assert!(ascending, "{file}: sorted, each address once");
            if set.record < set.full {
                set_of_key_bytes_is_found(&index, set, &records);
            } else {
                whole_set_is_found(&index, set, &records);
            }
        }
        // An address in a set and in a pack's own list too has one name in both: the weekly refresh
        // adds what an exchange newly lists and leaves the sets as they are (ADR-0062, addendum).
        let mut twice = 0;
        for (address, labels) in &index.by_address {
            let Some(key) = SetKey::of(address) else {
                continue;
            };
            for set in index.sets.iter().filter(|s| s.holds_key(&key)) {
                twice += 1;
                assert!(
                    labels
                        .iter()
                        .any(|l| one_name(&l.entity, &set.label.entity)),
                    "{address} is {:?} in an address set and not in a pack's list: \
                     take it out of the set",
                    set.label.entity
                );
            }
        }
        // The count of labelled addresses has them twice: far too few to change what it says.
        assert!(
            twice * 10_000 < index.len(),
            "{twice}: take it out of the set"
        );
        assert_eq!(index.len(), index.by_address.len() + index.set_addresses());
    }

    /// The caution a pack states for a set, or for all of itself, is on the label of every address
    /// the set holds: a lookup of one gives it word for word. The packs whose sets carry none are
    /// the exchanges' own lists.
    #[test]
    fn the_caution_of_a_set_is_on_its_addresses() {
        let index = LabelIndex::with_builtin().unwrap();
        let mut without = Vec::new();
        for (name, text) in crate::builtin_packs() {
            let pack = PackFile::parse(text, name).unwrap();
            for stated in &pack.sets {
                let wanted = stated.caution.as_ref().or(pack.pack.caution.as_ref());
                let (_, bytes) = crate::builtin_sets()
                    .unwrap()
                    .iter()
                    .find(|(file, _)| *file == stated.file)
                    .unwrap();
                let set = index
                    .sets
                    .iter()
                    .find(|s| std::ptr::eq(*bytes, s.records.bytes()))
                    .unwrap();
                let address = match set.sample.first() {
                    Some(text) => Address::parse(set.chain, text).unwrap(),
                    None => set.address(&set.records.decode()[..set.record]),
                };
                let found = index.all(&address);
                let own = found.iter().find(|r| r.pack_id == pack.pack.id).unwrap();
                assert_eq!(own.caution.as_ref(), wanted, "{}: {address}", stated.file);
                if wanted.is_none() && !without.contains(&stated.entity) {
                    without.push(stated.entity.clone());
                }
            }
        }
        without.sort();
        assert_eq!(without, ["BitMEX", "OKX"]);
    }

    /// Whether two labels may mean one holder, as the project's own records have it:
    /// a name's first word stands in the other ("Binance" and "Binance 14").
    fn one_name(a: &str, b: &str) -> bool {
        let words = |name: &str| -> Vec<String> {
            name.to_lowercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(String::from)
                .collect()
        };
        let (a, b) = (words(a), words(b));
        a.first().is_some_and(|w| b.contains(w)) || b.first().is_some_and(|w| a.contains(w))
    }

    /// A set that keeps the first bytes of each address: its sample is found, as itself, and an
    /// address that differs from one in those bytes is not.
    fn set_of_key_bytes_is_found(index: &LabelIndex, set: &IndexedSet, records: &[u8]) {
        assert!(
            !set.sample.is_empty(),
            "{} lists a sample",
            set.label.pack_id
        );
        for text in &set.sample {
            let address = Address::parse(set.chain, text).unwrap();
            assert!(set.holds(&address), "{address} is in its set");
            let own: Vec<_> = index
                .all(&address)
                .into_iter()
                .filter(|r| r.pack_id == set.label.pack_id)
                .collect();
            assert_eq!(own.len(), 1, "{address}");
            assert_eq!(own[0].address, address);
            let whole = SetKey::of(&address).unwrap().bytes;
            let mut near = whole.clone();
            near[set.record - 1] ^= 1;
            let near = set.address(&near);
            let listed = set.listed_in(records, &near);
            assert_eq!(set.holds(&near), listed);
            // Past the bytes kept, a difference is not seen: the odds of that are what
            // `key_bytes` states (pack.rs).
            let mut past = whole;
            past[set.record] ^= 1;
            assert!(set.holds(&set.address(&past)));
        }
    }

    /// A set of whole addresses: the first, the last and some between are found, as
    /// themselves, on their own chain and form only, and an address beside one is not.
    fn whole_set_is_found(index: &LabelIndex, set: &IndexedSet, records: &[u8]) {
        let n = set.count();
        let at = |i: usize| &records[i * set.record..(i + 1) * set.record];
        // A set may hold one address only.
        for i in [0, 1, n / 3, n / 2, n.saturating_sub(2), n - 1] {
            if i >= n {
                continue;
            }
            let address = set.address(at(i));
            let found = index.all(&address);
            let own: Vec<_> = found
                .iter()
                .filter(|r| r.pack_id == set.label.pack_id)
                .collect();
            assert_eq!(own.len(), 1, "{address}");
            assert_eq!(own[0].address, address);
            assert_eq!(own[0].entity, set.label.entity);
            assert_eq!(index.lookup(&address).unwrap().address, address);
            // The same 20 bytes on another chain are another address.
            if let Some(other) = address.on(Chain::Base).filter(|_| set.chain != Chain::Base) {
                assert!(
                    index
                        .all(&other)
                        .iter()
                        .all(|r| r.pack_id != set.label.pack_id)
                );
            }
        }
        // The same bytes as another form of address are another address: no set of that
        // form holds them unless it lists them itself.
        if set.form == Some(ct_core::BitcoinAddressKind::P2sh) {
            let as_p2pkh =
                Address::bitcoin_from_program(ct_core::BitcoinAddressKind::P2pkh, at(0)).unwrap();
            assert!(!set.holds(&as_p2pkh));
        }
        // An address beside one of the set's is not in it.
        let mut near = at(0).to_vec();
        near[set.record - 1] ^= 1;
        let listed = (0..3.min(n)).any(|i| at(i) == near);
        assert_eq!(set.holds(&set.address(&near)), listed);
    }

    /// An address set is a built-in pack's: a pack of the user's that names one is refused,
    /// and replacing a pack by id takes its sets with it.
    #[test]
    fn address_sets_are_for_built_in_packs() {
        let (held_file, held_text) = crate::builtin::pack_with("\nchain = \"tron\"\n");
        let held_pack = PackFile::parse(held_text, held_file).unwrap();
        let held_id = held_pack.pack.id.as_str();
        let tron = held_pack.sets.iter().find(|s| s.chain == Chain::Tron);
        let text = &r#"
[pack]
id = "mine"
title = "t"
source = "https://example.org"
licence = "CC0"
category = "exchange"
confidence = "high"

[[set]]
entity = "X"
chain = "tron"
file = "FILE"
count = 1
sha3_256 = ""
"#
        .replace("FILE", &tron.unwrap().file);
        let mut index = LabelIndex::new();
        let e = index.add_pack_text(text, "mine.toml", "/somewhere/mine.toml");
        assert!(e.unwrap_err().to_string().contains("built-in packs only"));
        // Refused under a built-in pack's id, it leaves that pack as it was.
        let mut whole = LabelIndex::with_builtin().unwrap();
        let same_id = text.replace("id = \"mine\"", &format!("id = \"{held_id}\""));
        assert!(
            whole
                .add_pack_text(&same_id, "mine.toml", "/somewhere/mine.toml")
                .is_err()
        );
        assert_eq!(whole, LabelIndex::with_builtin().unwrap());
        // Built in, the count must be the file's.
        let e = index.add_pack_text(text, "mine.toml", "built-in");
        assert!(e.unwrap_err().to_string().contains("records"));
        // A Bitcoin set states its one form; another chain's states none.
        let bitcoin = text.replace("chain = \"tron\"", "chain = \"bitcoin\"");
        assert!(PackFile::parse(&bitcoin, "mine.toml").is_err());
        let formed = bitcoin.replace("count = 1", "form = \"p2wsh\"\ncount = 1");
        assert_eq!(
            PackFile::parse(&formed, "mine.toml").unwrap().sets[0].record(),
            32
        );
        let tron_formed = text.replace("count = 1", "form = \"p2sh\"\ncount = 1");
        assert!(PackFile::parse(&tron_formed, "mine.toml").is_err());
        // A set may keep the first 8 or more bytes of each address, and then lists a sample.
        let p2pkh = bitcoin.replace("count = 1", "form = \"p2pkh\"\ncount = 1");
        let short = |extra: &str| p2pkh.replace("count = 1", &format!("{extra}\ncount = 1"));
        let kept = short("key_bytes = 8\nsample = [\"1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa\"]");
        assert_eq!(
            PackFile::parse(&kept, "mine.toml").unwrap().sets[0].record(),
            8
        );
        assert!(PackFile::parse(&short("key_bytes = 8"), "mine.toml").is_err());
        assert!(PackFile::parse(&short("key_bytes = 7\nsample = [\"x\"]"), "mine.toml").is_err());
        assert!(PackFile::parse(&short("key_bytes = 20\nsample = [\"x\"]"), "mine.toml").is_err());
        assert!(PackFile::parse(&short("sample = [\"x\"]"), "mine.toml").is_err());

        let mut index = LabelIndex::with_builtin().unwrap();
        let before = index.len();
        let held: usize = index
            .sets
            .iter()
            .filter(|s| s.label.pack_id == held_id)
            .map(IndexedSet::count)
            .sum();
        let sets = index.set_addresses();
        let replacement = text.replace("id = \"mine\"", &format!("id = \"{held_id}\""));
        let replacement = replacement.split("[[set]]").next().unwrap().to_string();
        index
            .add_pack_text(&replacement, held_file, "built-in")
            .unwrap();
        assert!(held > 0);
        assert_eq!(index.set_addresses(), sets - held);
        assert_eq!(index.len(), before - held);
    }

    fn pack(id: &str, entity: &str, category: &str, confidence: &str) -> PackFile {
        PackFile::parse(
            &format!(
                r#"
[pack]
id = "{id}"
title = "t"
source = "https://example.org/{id}"
licence = "CC0"
category = "{category}"
confidence = "{confidence}"
[[group]]
entity = "{entity}"
bitcoin = ["1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"]
"#
            ),
            id,
        )
        .unwrap()
    }

    fn genesis() -> Address {
        Address::parse(Chain::Bitcoin, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").unwrap()
    }

    /// ADR-0196: of two equally sure labels the one that says "account at another company" says more.
    #[test]
    fn an_account_elsewhere_leads_its_equals_in_any_load_order() {
        let plain = || pack("a", "SimpleSwap", "swap_service", "medium");
        let account = || {
            let mut p = pack("b", "SimpleSwap", "swap_service", "medium");
            p.groups[0].role = Some("SimpleSwap's account at Binance".into());
            p
        };
        for order in [[plain(), account()], [account(), plain()]] {
            let mut i = LabelIndex::new();
            for p in order {
                i.add_pack(p, "test").unwrap();
            }
            let best = i.lookup(&genesis()).unwrap();
            assert_eq!(best.shown(), "SimpleSwap's account at Binance");
        }
    }

    #[test]
    fn best_label_wins() {
        let mut i = LabelIndex::new();
        i.add_pack(pack("a", "Low One", "exchange", "low"), "test")
            .unwrap();
        i.add_pack(pack("b", "Sanctioned One", "sanctioned", "high"), "test")
            .unwrap();
        i.add_pack(pack("c", "Exchange One", "exchange", "high"), "test")
            .unwrap();
        let best = i.lookup(&genesis()).unwrap();
        assert_eq!(best.entity, "Sanctioned One");
        assert!(matches!(best.claim, Claim::Attribution { ref source, .. } if source == "b"));
        assert_eq!(i.all(&genesis()).len(), 3);
        assert_eq!(i.len(), 1);
    }

    /// Among labels of one confidence a sanctions list's comes first, whatever order the packs
    /// load in and whoever else speaks: the user's own label or the entity's own list.
    #[test]
    fn a_sanctions_label_leads_its_equals_in_any_load_order() {
        let packs = || {
            let mut published = pack("c", "Exchange One", "exchange", "high");
            published.pack.basis = Some(Basis::EntityPublished);
            vec![
                pack("b", "Sanctioned One", "sanctioned", "high"),
                pack(USER_PACK_ID, "My Own", "exchange", "high"),
                published,
            ]
        };
        for first in 0..3 {
            for flip in [false, true] {
                let mut order = packs();
                order.rotate_left(first);
                if flip {
                    order.reverse();
                }
                let mut i = LabelIndex::new();
                for p in order {
                    i.add_pack(p, "test").unwrap();
                }
                let all = i.all(&genesis());
                let names: Vec<&str> = all.iter().map(|r| r.entity.as_str()).collect();
                assert_eq!(names, ["Sanctioned One", "My Own", "Exchange One"]);
            }
        }
    }

    /// The built-in index is parsed once and cloned: a copy equals a fresh parse, and a pack
    /// added over a copy (one with a built-in id replacing it) leaves the next copy untouched.
    #[test]
    fn a_groups_label_is_kept_once_for_all_its_addresses() {
        // Memory: the words of a group are not copied per address.
        let index = LabelIndex::parse_builtin().unwrap();
        let shared = index
            .by_address
            .values()
            .flatten()
            .filter(|r| Arc::strong_count(r) > 1)
            .count();
        let records = index.by_address.values().map(Vec::len).sum::<usize>();
        assert!(shared * 2 > records, "{shared} of {records} records shared");
        // Each lookup still gives the address asked about, with its group's words.
        let mut text =
            String::from("[pack]\nid = \"two\"\ntitle = \"t\"\nsource = \"https://example.org\"\n");
        text += "licence = \"CC0\"\ncategory = \"exchange\"\nconfidence = \"high\"\n\n";
        text += "[[group]]\nentity = \"X\"\nnote = \"n\"\nbitcoin = [\"1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa\", \"1ETWkyQUY9nRpVMyGwha4vRhwKgMbomMQe\"]\n";
        let mut small = LabelIndex::new();
        assert_eq!(small.add_pack_text(&text, "two.toml", "user").unwrap(), 2);
        for raw in [
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
            "1ETWkyQUY9nRpVMyGwha4vRhwKgMbomMQe",
        ] {
            let address = Address::parse(Chain::Bitcoin, raw).unwrap();
            let found = small.all(&address);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].address, address);
            assert_eq!(
                (found[0].entity.as_str(), found[0].note.as_deref()),
                ("X", Some("n"))
            );
        }
        let list = small.by_address.values().next().unwrap();
        assert_eq!(Arc::strong_count(&list[0]), 2);
    }

    #[test]
    fn built_in_index_is_parsed_once_and_cloned_unchanged() {
        let fresh = LabelIndex::parse_builtin().unwrap();
        let first = LabelIndex::with_builtin().unwrap();
        assert_eq!(first, fresh);
        assert!(!fresh.packs().is_empty());
        let builtin_id = fresh.packs()[0].meta.id.clone();
        let mut changed = LabelIndex::with_builtin().unwrap();
        changed
            .add_pack(pack(&builtin_id, "Replaced", "exchange", "high"), "user")
            .unwrap();
        assert_eq!(
            changed
                .packs()
                .iter()
                .filter(|p| p.meta.id == builtin_id)
                .count(),
            1
        );
        assert!(
            changed
                .all(&genesis())
                .iter()
                .any(|r| r.entity == "Replaced")
        );
        assert_ne!(changed, fresh);
        let again = LabelIndex::with_builtin().unwrap();
        assert_eq!(again, fresh);
        assert_eq!(again.digest(), fresh.digest());
    }

    #[test]
    fn user_labels_win_ties() {
        let mut i = LabelIndex::new();
        i.add_pack(pack("c", "Exchange One", "exchange", "high"), "test")
            .unwrap();
        i.add_pack(pack(USER_PACK_ID, "My Label", "exchange", "high"), "test")
            .unwrap();
        assert_eq!(i.lookup(&genesis()).unwrap().entity, "My Label");
    }

    #[test]
    fn digests_identify_pack_versions() {
        let text = "[pack]\nid = \"a\"\ntitle = \"t\"\nsource = \"https://example.org\"\nlicence = \"CC0\"\ncategory = \"exchange\"\nconfidence = \"high\"\n[[group]]\nentity = \"E\"\nbitcoin = [\"1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa\"]\n";
        let mut i = LabelIndex::new();
        i.add_pack_text(text, "a.toml", "test").unwrap();
        // The file's own digest, as `openssl dgst -sha3-256` prints it.
        assert_eq!(i.packs()[0].digest, sha3_hex(text.as_bytes()));
        assert_eq!(
            sha3_hex(b""),
            "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a"
        );
        let first = i.digest();
        let mut same = LabelIndex::new();
        same.add_pack_text(text, "copy.toml", "elsewhere").unwrap();
        assert_eq!(same.digest(), first, "same packs, same digest");
        // A changed pack (one more address) changes both digests.
        let mut changed = LabelIndex::new();
        changed
            .add_pack_text(
                &text.replace("\"]", "\", \"1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2\"]"),
                "a.toml",
                "test",
            )
            .unwrap();
        assert_ne!(changed.packs()[0].digest, i.packs()[0].digest);
        assert_ne!(changed.digest(), first);
        // Built-in packs are hashed as the files in data/labels.
        let builtin = LabelIndex::with_builtin().unwrap();
        let (name, text) = crate::builtin_packs()[0];
        let id = PackFile::parse(text, name).unwrap().pack.id;
        let p = builtin.packs().iter().find(|p| p.meta.id == id).unwrap();
        assert_eq!(p.digest, sha3_hex(text.as_bytes()));
    }

    #[test]
    fn same_id_replaces() {
        let mut i = LabelIndex::new();
        i.add_pack(pack("ofac-sdn", "Old", "sanctioned", "high"), "built-in")
            .unwrap();
        i.add_pack(pack("ofac-sdn", "New", "sanctioned", "high"), "download")
            .unwrap();
        assert_eq!(i.all(&genesis()).len(), 1);
        assert_eq!(i.lookup(&genesis()).unwrap().entity, "New");
        assert_eq!(i.packs().len(), 1);
        assert_eq!(i.packs()[0].origin, "download");
    }

    /// The user's downloaded OFAC list stands in for the one in the index only while it is newer.
    #[test]
    fn the_newer_of_two_ofac_lists_counts() {
        let dated = |entity: &str, as_of: Option<&str>| {
            let mut p = pack("ofac-sdn", entity, "sanctioned", "high");
            p.pack.as_of = as_of.map(str::to_string);
            p
        };
        for (theirs, ours, counts) in [
            (Some("2026-12-24"), Some("2026-12-23"), "Downloaded"),
            (Some("2026-12-23"), Some("2026-12-23"), "Ours"),
            (Some("2026-12-22"), Some("2026-12-23"), "Ours"),
            (None, Some("2026-12-23"), "Ours"),
            (Some("2026-12-22"), None, "Downloaded"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(
                dir.path().join("ofac-sdn.toml"),
                dated("Downloaded", theirs).to_toml(),
            )
            .unwrap();
            let mut i = LabelIndex::new();
            i.add_pack(dated("Ours", ours), "built-in").unwrap();
            assert!(i.load_user_dir(dir.path()).1.is_empty());
            assert_eq!(i.packs().len(), 1);
            assert_eq!(
                i.lookup(&genesis()).unwrap().entity,
                counts,
                "{theirs:?} beside {ours:?}"
            );
        }
        // Any other pack of the user's replaces the one of its id, whatever its date.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("mine.toml"),
            pack("x", "Mine", "mixer", "medium").to_toml(),
        )
        .unwrap();
        let mut i = LabelIndex::new();
        let mut later = pack("x", "Ours", "mixer", "medium");
        later.pack.as_of = Some("2030-01-01".into());
        i.add_pack(later, "built-in").unwrap();
        i.load_user_dir(dir.path());
        assert_eq!(i.lookup(&genesis()).unwrap().entity, "Mine");
    }

    #[test]
    fn loads_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("x.toml"),
            pack("x", "X", "mixer", "medium").to_toml(),
        )
        .unwrap();
        std::fs::write(dir.path().join("ignore.txt"), "not a pack").unwrap();
        let mut i = LabelIndex::new();
        assert_eq!(i.load_dir(dir.path()).unwrap(), 1);
        assert_eq!(
            i.lookup(&genesis()).unwrap().category,
            EntityCategory::Mixer
        );
        assert_eq!(i.load_dir(&dir.path().join("missing")).unwrap(), 0);
    }
}

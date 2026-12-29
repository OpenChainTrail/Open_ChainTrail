//! The label pack file format.
//!
//! ```toml
//! [pack]
//! id = "ofac-sdn"
//! title = "OFAC SDN list: digital currency addresses"
//! source = "https://sanctionslistservice.ofac.treas.gov/..."
//! publisher = "US Treasury, Office of Foreign Assets Control"
//! licence = "Public domain (US government work)"
//! as_of = "2026-11-23"
//! category = "sanctioned"      # default for groups
//! confidence = "high"          # default for groups
//! basis = "entity_published"   # optional: who says so (ADR-0044), see [`Basis`]
//! caution = "An allegation…"   # optional: a warning shown beside every label (a group may set its own)
//!
//! [[group]]
//! entity = "Example Entity"
//! note = "SDN uid 123; program CYBER2"   # optional
//! category = "exchange"                  # optional override
//! confidence = "medium"                  # optional override
//! source = "https://…"                   # optional per-group source
//! role = "reserve wallet"                # optional: what the source calls the address
//! listed_from = "2026-10-31"             # optional: first date the source listed it
//! listed_to = "2026-12-01"               # optional: last date; the source lists it no more
//! basis = "derived"                      # optional: the group's own basis (the project's match)
//! bitcoin = ["1…", "bc1…"]
//! ethereum = ["0x…"]
//! tron = ["T…"]
//! arbitrum = ["0x…"]                     # also optimism = […], base = […] (ADR-0026)
//!
//! [[lender]]                             # wallets that pay a company's deposit addresses' fees, see [`LenderRow`]
//! [[key]]                                # shared-signature addresses known by their keys, see [`KeyRow`]
//! [[change]]                             # addresses a wallet's change comes back to, see [`ChangeRow`]
//! [[code]]                               # contracts known by their code alone, see [`CodeRow`]
//! keccak256 = "0x…"
//! pays = "0x…"
//! contracts = 952460
//! paying = 465
//! ```

use ct_core::{Address, BitcoinAddressKind, Chain, Confidence, EntityCategory};
use serde::{Deserialize, Serialize};

use crate::error::LabelError;

/// Who stands behind a pack's labels (ADR-0044). It says how to word a label ("OKX lists this
/// address as its own"), not how much to trust it: that is the confidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// The entity lists the address as its own (a proof-of-reserves file, its documentation).
    EntityPublished,
    /// A government or a court names the address (a sanctions list, a seizure order).
    OfficialAct,
    /// Read from the ledger without judgement (a contract's owner, an issuer's freeze).
    Ledger,
    /// A published study or dataset attributes it.
    Research,
    /// An analyst, a company or a community attributes it.
    ThirdParty,
    /// The user's own label.
    User,
    /// This project's own match: a document names the entity, and the address was found by
    /// reading the document's transactions on the ledger (who sent a withdrawal it names, matched
    /// by hash, amount or date). An inference, never the document's own statement.
    Derived,
}

impl Basis {
    /// The words that go before a label's entity: "<phrase> <entity>".
    pub fn phrase(self) -> &'static str {
        match self {
            Basis::EntityPublished => "listed as its own by",
            Basis::OfficialAct => "named in an official act as",
            Basis::Ledger => "on the ledger as",
            Basis::Research => "attributed by research to",
            Basis::ThirdParty => "attributed by a third party to",
            Basis::User => "labelled by you as",
            Basis::Derived => "matched by OpenChainTrail to",
        }
    }
}

/// A field this version does not know refuses the whole pack (here and in the types below): a
/// misspelled `caution` would be dropped without a word, and a pack of a newer version could be
/// read as something it does not say (ADR-0130 point 10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackFile {
    pub pack: PackMeta,
    #[serde(default, rename = "group", skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// Large address lists kept as binary files (built-in packs only).
    #[serde(default, rename = "set", skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<AddressSet>,
    /// Contracts known by their code (ADR-0127).
    #[serde(default, rename = "code", skip_serializing_if = "Vec::is_empty")]
    pub codes: Vec<CodeRow>,
    /// Shared-signature addresses known by their keys (ADR-0132).
    #[serde(default, rename = "key", skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyRow>,
    /// Wallets that pay the fees of one company's deposit addresses only (ADR-0150).
    #[serde(default, rename = "lender", skip_serializing_if = "Vec::is_empty")]
    pub lenders: Vec<LenderRow>,
    /// Addresses a wallet's change comes back to, as the ledger shows (ADR-0149).
    #[serde(default, rename = "change", skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<ChangeRow>,
}

/// A Tron wallet that lends energy to the deposit addresses of one company and to nobody else's
/// (ADR-0150). The row holds when it was seen doing so and no name, as a [`CodeRow`]: the company
/// is the one the wallet's own label names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LenderRow {
    pub address: String,
    /// First and last day it was seen lending to that company's addresses only (YYYY-MM-DD).
    pub first: String,
    pub last: String,
    /// In how many of the periods read.
    pub periods: u32,
    /// How many addresses it lent to that pay USDT, over all of them.
    pub addresses: u64,
}

impl LenderRow {
    /// The wallet, and its first and last day as Unix seconds (both at 0:00 UTC).
    fn check(&self) -> Result<(Address, u64, u64), String> {
        let a = Address::parse(Chain::Tron, &self.address)
            .map_err(|e| format!("lender {}: {e}", self.address))?;
        let day = |d: &str| {
            ct_core::time::parse_day(d)
                .ok_or_else(|| format!("lender {}: {d:?} is not a date (YYYY-MM-DD)", self.address))
        };
        let (first, last) = (day(&self.first)?, day(&self.last)?);
        if first > last || self.periods == 0 || self.addresses == 0 {
            return Err(format!(
                "lender {}: seen from {} to {} in {} periods with {} addresses",
                self.address, self.first, self.last, self.periods, self.addresses
            ));
        }
        Ok((a, first, last))
    }
}

/// A Bitcoin address that a wallet's change comes back to, known by how it was paid (ADR-0149).
/// The row holds what was counted on the ledger and no name, as a [`CodeRow`]: whose wallet it
/// is, the address's own label says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeRow {
    pub address: String,
    /// Payments counted that spend coins of two addresses or more, none of this one's, and pay
    /// it and one other address.
    pub paid: u64,
    /// How many of them pay it less than each coin they spend: it got what was left over.
    pub left_over: u64,
    /// Payments of the same form that do spend a coin of it and pay it back.
    pub paid_back: u64,
    /// How many of those left over come from addresses that a label gives the address's own name.
    pub named: u64,
}

impl ChangeRow {
    fn check(&self) -> Result<Address, String> {
        if self.named == 0
            || self.named > self.left_over
            || self.left_over > self.paid
            || self.paid_back == 0
        {
            return Err(format!(
                "{}: {} of {} payments left over, {} of them from its own wallet, {} paid back",
                self.address, self.left_over, self.paid, self.named, self.paid_back
            ));
        }
        Address::parse(Chain::Bitcoin, &self.address).map_err(|e| format!("{}: {e}", self.address))
    }
}

/// Shared-signature addresses on Bitcoin that all have some keys in common (ADR-0132): how a
/// company makes its customers' addresses. The row holds what was counted on the ledger and no
/// name, as a [`CodeRow`]: such an address is named by the label of `named_by`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyRow {
    /// The x coordinates of the keys all these addresses have, 64 lowercase hex digits each.
    pub keys: Vec<String>,
    /// How many of an address's keys must sign.
    pub needs: usize,
    /// How many keys an address has.
    pub of: usize,
    /// The address whose label is the company's name: one with the same keys, or the wallet
    /// these addresses are emptied into.
    pub named_by: String,
    /// Addresses seen with these keys when they were counted.
    pub addresses: u64,
    /// How many of those had a name already, all the same one.
    pub named: u64,
    /// One of them, for a reader who wants to look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

/// Whether `text` is `n` lowercase hex digits.
fn is_hex(text: &str, n: usize) -> bool {
    text.len() == n
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl KeyRow {
    /// The address that names the row, checked, its example, and its keys and counts in form.
    fn check(&self) -> Result<Address, String> {
        if let Some(k) = self.keys.iter().find(|k| !is_hex(k, 64)) {
            return Err(format!(
                "{k:?} is not the x coordinate of a key: 64 lowercase hex digits"
            ));
        }
        if self.keys.is_empty()
            || self.keys.len() > self.of
            || self.needs == 0
            || self.needs > self.of
            || self.of > 16
            || self.named == 0
            || self.named > self.addresses
        {
            return Err(format!(
                "a row of {} keys, {} of {} to sign, {} of {} addresses with a name",
                self.keys.len(),
                self.needs,
                self.of,
                self.named,
                self.addresses
            ));
        }
        let parse = |a: &str| Address::parse(Chain::Bitcoin, a).map_err(|e| format!("{a}: {e}"));
        if let Some(e) = &self.example {
            parse(e)?;
        }
        parse(&self.named_by)
    }
}

/// Contracts that all hold one code and pay one wallet (ADR-0127): how a service makes its
/// customers' deposit addresses. The row holds what was counted on the ledger and no name: a
/// contract with this code is named by the label of the wallet the others pay, so the name
/// changes with that label and is never surer than it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeRow {
    /// Ethereum: the only chain it was measured on.
    #[serde(default = "ethereum", skip_serializing_if = "is_ethereum")]
    pub chain: Chain,
    /// Keccak-256 of the contract's code as the node gives it, `0x` and 64 lowercase digits.
    pub keccak256: String,
    /// The wallet most of them paid.
    pub pays: String,
    /// Contracts with this code when they were counted.
    pub contracts: u64,
    /// How many of them were seen paying anyone.
    pub paying: u64,
    /// One of the contracts, for a reader who wants to look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

fn ethereum() -> Chain {
    Chain::Ethereum
}

fn is_ethereum(c: &Chain) -> bool {
    *c == Chain::Ethereum
}

impl CodeRow {
    /// The row's wallet and example, checked, and its counts and hash in form.
    fn check(&self) -> Result<Address, String> {
        if self.chain != Chain::Ethereum {
            return Err(format!(
                "contracts are known by their code on Ethereum only, not on {}",
                self.chain.display_name()
            ));
        }
        let hex = self.keccak256.strip_prefix("0x").unwrap_or_default();
        if !is_hex(hex, 64) {
            return Err(format!(
                "{:?} is not a code hash: 0x and 64 lowercase hex digits",
                self.keccak256
            ));
        }
        if self.paying == 0 || self.paying > self.contracts {
            return Err(format!(
                "code {}: {} of {} contracts seen paying",
                self.keccak256, self.paying, self.contracts
            ));
        }
        if let Some(e) = &self.example {
            Address::parse(self.chain, e).map_err(|x| format!("{e}: {x}"))?;
        }
        Address::parse(self.chain, &self.pays).map_err(|e| format!("{}: {e}", self.pays))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackMeta {
    /// Short stable identifier; a pack loaded later with the same id replaces this one.
    pub id: String,
    pub title: String,
    /// Where the labels can be checked.
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    /// Licence or terms of the data.
    pub licence: String,
    /// Date of the source data (ISO), if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<String>,
    /// Intermediate collection the data was taken from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub category: EntityCategory,
    pub confidence: Confidence,
    /// Who stands behind the labels; absent in packs written before ADR-0044.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    /// A warning shown beside every label of the pack, in the source's terms: what the label
    /// does not establish ("an allegation in a court filing, not a judgment"). A group's own
    /// `caution` replaces it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caution: Option<String>,
    /// Set where the names are of whole groups of addresses, given by neither the service nor a
    /// document: every answer that gives such a name says that a group can take in another
    /// owner's address. Never on a pack whose addresses were named one by one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_by: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub entity: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<EntityCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<Confidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What the source calls the address, e.g. "reserve wallet".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// First date (ISO) the source listed the addresses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed_from: Option<String>,
    /// Last date (ISO) the source listed them: it lists them no more. The label is kept,
    /// because transfers made while it was listed still went to that entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed_to: Option<String>,
    /// A warning shown beside the labels of this group; replaces the pack's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caution: Option<String>,
    /// Who stands behind this group's labels, where it differs from the pack's: a pack of
    /// addresses a document names may hold groups the project matched itself (`derived`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bitcoin: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ethereum: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tron: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arbitrum: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optimism: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base: Vec<String>,
}

/// A large list of addresses under one description, kept outside the pack file as a file of
/// fixed-width binary records (ADR-0062): the pack says what the addresses are, the file holds
/// them sorted, and a lookup is a binary search, so half a million addresses cost neither
/// start-up time nor memory beyond their bytes.
///
/// ```toml
/// [[set]]
/// entity = "OKX"
/// role = "customer deposit address"
/// chain = "tron"
/// file = "list-114-001.bin"   # in data/labels/sets
/// count = 528113
/// sha3_256 = "…"                    # of the file
/// ```
///
/// The records of an Ethereum, rollup or Tron set are the 20 bytes of each address (a Tron
/// address's after its `41` prefix), ascending, each once. A Bitcoin set holds addresses of
/// one `form`, each as the bytes it stands for: 20 for `p2pkh`, `p2sh` and `p2wpkh`, 32 for
/// `p2wsh` and `p2tr`.
///
/// A very large set may keep only the first `key_bytes` bytes of each (8 or more): those bytes
/// are a hash and so evenly spread, and an address outside the set matches one of `count`
/// records with odds of about `count / 2^(8 * key_bytes)`: below one in 900,000 million for 20
/// million records of 8 bytes. Such a set lists a few of its addresses in full in `sample`,
/// so that a test can find them (its records cannot be turned back into addresses).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressSet {
    pub entity: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<EntityCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<Confidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caution: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    pub chain: Chain,
    /// Bitcoin only, and required there: the one address form the set holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<BitcoinAddressKind>,
    /// The file's name in the built-in sets folder.
    pub file: String,
    /// Addresses in the file.
    pub count: usize,
    /// SHA3-256 of the file, lowercase hex: the pack's own digest then covers the addresses.
    pub sha3_256: String,
    /// Bytes kept of each address, when fewer than all (see above).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_bytes: Option<usize>,
    /// A few addresses of a `key_bytes` set, in full, for its tests.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sample: Vec<String>,
}

/// The fewest bytes a set may keep of each address (`key_bytes`).
pub const SET_KEY_MIN: usize = 8;

/// Bytes of one record of an account-chain address set.
pub const SET_RECORD: usize = 20;

impl AddressSet {
    /// Bytes of one record: `key_bytes` where given, else 32 for the Bitcoin forms that are a
    /// 32-byte program and 20 for the rest.
    pub fn record(&self) -> usize {
        self.key_bytes.unwrap_or_else(|| self.full_record())
    }

    /// Whether `other` names the same addresses: the same file with the same contents, read the
    /// same way. What the two say about them (entity, note, dates) may differ.
    pub fn same_addresses(&self, other: &AddressSet) -> bool {
        let key = |s: &AddressSet| (s.chain, s.form, s.count, s.key_bytes);
        self.file == other.file && self.sha3_256 == other.sha3_256 && key(self) == key(other)
    }

    /// Bytes of a whole address of the set's form.
    pub fn full_record(&self) -> usize {
        match self.form {
            Some(BitcoinAddressKind::P2wsh | BitcoinAddressKind::P2tr) => 32,
            _ => SET_RECORD,
        }
    }
}

impl Group {
    pub fn addresses(&self) -> impl Iterator<Item = (Chain, &str)> {
        self.bitcoin
            .iter()
            .map(|a| (Chain::Bitcoin, a.as_str()))
            .chain(self.ethereum.iter().map(|a| (Chain::Ethereum, a.as_str())))
            .chain(self.tron.iter().map(|a| (Chain::Tron, a.as_str())))
            .chain(self.arbitrum.iter().map(|a| (Chain::Arbitrum, a.as_str())))
            .chain(self.optimism.iter().map(|a| (Chain::Optimism, a.as_str())))
            .chain(self.base.iter().map(|a| (Chain::Base, a.as_str())))
    }

    /// Add an address to the list for its chain.
    pub fn push(&mut self, address: &Address) {
        let list = match address.chain() {
            Chain::Bitcoin => &mut self.bitcoin,
            Chain::Ethereum => &mut self.ethereum,
            Chain::Tron => &mut self.tron,
            Chain::Arbitrum => &mut self.arbitrum,
            Chain::Optimism => &mut self.optimism,
            Chain::Base => &mut self.base,
        };
        if !list.iter().any(|a| a == address.as_str()) {
            list.push(address.as_str().to_string());
        }
    }

    /// Take an address out of the list for its chain (however its letters are written there)
    /// and return how many entries named it.
    pub fn remove(&mut self, address: &Address) -> usize {
        let chain = address.chain();
        let list = match chain {
            Chain::Bitcoin => &mut self.bitcoin,
            Chain::Ethereum => &mut self.ethereum,
            Chain::Tron => &mut self.tron,
            Chain::Arbitrum => &mut self.arbitrum,
            Chain::Optimism => &mut self.optimism,
            Chain::Base => &mut self.base,
        };
        let before = list.len();
        list.retain(|a| {
            a != address.as_str() && Address::parse(chain, a).ok().as_ref() != Some(address)
        });
        before - list.len()
    }
}

/// One validated label, flattened from a pack.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedLabel {
    pub address: Address,
    pub entity: String,
    pub category: EntityCategory,
    pub confidence: Confidence,
    pub source: String,
    pub note: Option<String>,
    pub role: Option<String>,
    pub listed_from: Option<String>,
    pub listed_to: Option<String>,
    pub caution: Option<String>,
    /// The group's basis, else the pack's.
    pub basis: Option<Basis>,
}

/// `YYYY-MM-DD` with a plausible month and day.
fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&s[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&s[8..10].parse::<u8>().unwrap_or(0))
}

impl PackFile {
    pub fn parse(text: &str, name_for_errors: &str) -> Result<PackFile, LabelError> {
        let pack: PackFile = toml::from_str(text).map_err(|e| LabelError::Toml {
            pack: name_for_errors.to_string(),
            detail: e.to_string(),
        })?;
        pack.check_meta()?;
        Ok(pack)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("pack types always serialise")
    }

    fn invalid(&self, detail: impl Into<String>) -> LabelError {
        LabelError::Invalid {
            pack: self.pack.id.clone(),
            detail: detail.into(),
        }
    }

    fn check_meta(&self) -> Result<(), LabelError> {
        let id_ok = !self.pack.id.is_empty()
            && self
                .pack
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !id_ok {
            return Err(self.invalid("id must be lowercase letters, digits and dashes"));
        }
        if self.pack.source.trim().is_empty() || self.pack.licence.trim().is_empty() {
            return Err(self.invalid("source and licence are required"));
        }
        self.check_text()?;
        if self.pack.confidence == Confidence::Certain
            || self
                .groups
                .iter()
                .any(|g| g.confidence == Some(Confidence::Certain))
        {
            return Err(self.invalid("labels are attributions and cannot be 'certain'"));
        }
        for set in &self.sets {
            if set.entity.trim().is_empty() {
                return Err(self.invalid("address set with empty entity"));
            }
            if set.confidence == Some(Confidence::Certain) {
                return Err(self.invalid("labels are attributions and cannot be 'certain'"));
            }
            let form_ok = match (set.chain, set.form) {
                (Chain::Bitcoin, Some(BitcoinAddressKind::OtherSegwit))
                | (Chain::Bitcoin, None) => false,
                (Chain::Bitcoin, Some(_)) => true,
                (_, form) => form.is_none(),
            };
            if !form_ok {
                return Err(self.invalid(format!(
                    "address set {:?}: a Bitcoin set states its form (p2pkh, p2sh, p2wpkh, p2wsh or p2tr), another chain's states none",
                    set.file
                )));
            }
            for date in [&set.listed_from, &set.listed_to].into_iter().flatten() {
                if !is_iso_date(date) {
                    return Err(self.invalid(format!(
                        "address set {:?}: {date:?} is not a date (YYYY-MM-DD)",
                        set.file
                    )));
                }
            }
            match set.key_bytes {
                Some(k) if !(SET_KEY_MIN..set.full_record()).contains(&k) => {
                    return Err(self.invalid(format!(
                        "address set {:?}: key_bytes is {k}; keep from {SET_KEY_MIN} to {} bytes, or leave it out to keep them all",
                        set.file,
                        set.full_record() - 1
                    )));
                }
                Some(_) if set.sample.is_empty() => {
                    return Err(self.invalid(format!(
                        "address set {:?}: a set with key_bytes lists a few of its addresses in `sample`",
                        set.file
                    )));
                }
                None if !set.sample.is_empty() => {
                    return Err(self.invalid(format!(
                        "address set {:?}: `sample` is for sets with key_bytes",
                        set.file
                    )));
                }
                _ => {}
            }
        }
        for g in &self.groups {
            for date in [&g.listed_from, &g.listed_to].into_iter().flatten() {
                if !is_iso_date(date) {
                    return Err(self.invalid(format!(
                        "entity {:?}: {date:?} is not a date (YYYY-MM-DD)",
                        g.entity
                    )));
                }
            }
            if let (Some(from), Some(to)) = (&g.listed_from, &g.listed_to)
                && from > to
            {
                return Err(self.invalid(format!(
                    "entity {:?}: listed_from {from} is after listed_to {to}",
                    g.entity
                )));
            }
        }
        Ok(())
    }

    /// Every text of the pack is plain (ADR-0090): no character that reorders the text around it
    /// or shows nothing, which could make a label read as another name ("Coinbase" from other
    /// letters). A pack the user adds is checked as the built-in ones are; one that fails is
    /// skipped with the reason, never shown.
    fn check_text(&self) -> Result<(), LabelError> {
        use ct_core::text::{hidden_char, refusal, visible};
        let m = &self.pack;
        let meta = [
            ("title", Some(&m.title)),
            ("source", Some(&m.source)),
            ("publisher", m.publisher.as_ref()),
            ("licence", Some(&m.licence)),
            ("as_of", m.as_of.as_ref()),
            ("via", m.via.as_ref()),
            ("description", m.description.as_ref()),
            ("caution", m.caution.as_ref()),
            ("named_by", m.named_by.as_ref()),
        ];
        for (field, text) in meta {
            if let Some(c) = text.and_then(|t| hidden_char(t)) {
                return Err(self.invalid(refusal(&format!("Its {field}"), c)));
            }
        }
        // Addresses are checked by their chain's own form (`group_addresses`), which takes none.
        let fields = |entity: &str, list: [(&'static str, Option<&String>); 4]| {
            let named = format!("entity \"{}\"", visible(entity));
            if let Some(c) = hidden_char(entity) {
                return Err(self.invalid(refusal(&format!("The name of {named}"), c)));
            }
            for (field, text) in list {
                if let Some(c) = text.and_then(|t| hidden_char(t)) {
                    return Err(self.invalid(refusal(&format!("The {field} of {named}"), c)));
                }
            }
            Ok(())
        };
        for g in &self.groups {
            fields(
                &g.entity,
                [
                    ("source", g.source.as_ref()),
                    ("note", g.note.as_ref()),
                    ("role", g.role.as_ref()),
                    ("caution", g.caution.as_ref()),
                ],
            )?;
        }
        for s in &self.sets {
            fields(
                &s.entity,
                [
                    ("source", s.source.as_ref()),
                    ("note", s.note.as_ref()),
                    ("role", s.role.as_ref()),
                    ("caution", s.caution.as_ref()),
                ],
            )?;
        }
        Ok(())
    }

    /// Validate every address and flatten into labels. Any invalid address fails the whole
    /// pack, so bad data is caught by the tests instead of silently ignored.
    /// Each group with its addresses, parsed: the addresses a group lists, each checked.
    pub fn group_addresses(&self) -> Result<Vec<(&Group, Vec<Address>)>, LabelError> {
        let mut out = Vec::with_capacity(self.groups.len());
        for g in &self.groups {
            if g.entity.trim().is_empty() {
                return Err(self.invalid("group with empty entity"));
            }
            let addresses = g
                .addresses()
                .map(|(chain, raw)| {
                    Address::parse(chain, raw)
                        .map_err(|e| self.invalid(format!("entity {:?}: {raw}: {e}", g.entity)))
                })
                .collect::<Result<Vec<_>, _>>()?;
            out.push((g, addresses));
        }
        Ok(out)
    }

    /// The pack's code rows, each with the wallet its contracts pay; any that is not in form
    /// fails the whole pack, as an address does.
    pub fn code_rows(&self) -> Result<Vec<(&CodeRow, Address)>, LabelError> {
        let mut out: Vec<(&CodeRow, Address)> = Vec::with_capacity(self.codes.len());
        for row in &self.codes {
            let pays = row.check().map_err(|e| self.invalid(e))?;
            if out.iter().any(|(r, _)| r.keccak256 == row.keccak256) {
                return Err(self.invalid(format!("code {} is listed twice", row.keccak256)));
            }
            out.push((row, pays));
        }
        Ok(out)
    }

    /// The pack's key rows, each with the address that names it; any that is not in form, or
    /// that repeats a key, fails the whole pack.
    pub fn key_rows(&self) -> Result<Vec<(&KeyRow, Address)>, LabelError> {
        let mut out: Vec<(&KeyRow, Address)> = Vec::with_capacity(self.keys.len());
        let mut seen = std::collections::HashSet::new();
        for row in &self.keys {
            let named_by = row.check().map_err(|e| self.invalid(e))?;
            if let Some(k) = row.keys.iter().find(|k| !seen.insert(k.as_str())) {
                return Err(self.invalid(format!("key {k} is listed twice")));
            }
            out.push((row, named_by));
        }
        Ok(out)
    }

    /// The pack's lenders, each with its first and last day in Unix seconds; any that is not in
    /// form, or listed twice, fails the whole pack.
    pub fn lender_rows(&self) -> Result<Vec<(&LenderRow, Address, u64, u64)>, LabelError> {
        let mut out: Vec<(&LenderRow, Address, u64, u64)> = Vec::with_capacity(self.lenders.len());
        for row in &self.lenders {
            let (address, first, last) = row.check().map_err(|e| self.invalid(e))?;
            if out.iter().any(|(_, a, ..)| *a == address) {
                return Err(self.invalid(format!("lender {address} is listed twice")));
            }
            out.push((row, address, first, last));
        }
        Ok(out)
    }

    /// The pack's change rows, each with its address; any that is not in form, or that repeats
    /// an address, fails the whole pack.
    pub fn change_rows(&self) -> Result<Vec<(&ChangeRow, Address)>, LabelError> {
        let mut out: Vec<(&ChangeRow, Address)> = Vec::with_capacity(self.changes.len());
        let mut seen = std::collections::HashSet::new();
        for row in &self.changes {
            let address = row.check().map_err(|e| self.invalid(e))?;
            if !seen.insert(address.clone()) {
                return Err(self.invalid(format!("{} is listed twice", row.address)));
            }
            out.push((row, address));
        }
        Ok(out)
    }

    pub fn labels(&self) -> Result<Vec<ParsedLabel>, LabelError> {
        let mut out = Vec::new();
        for (g, addresses) in self.group_addresses()? {
            for address in addresses {
                out.push(ParsedLabel {
                    address,
                    entity: g.entity.clone(),
                    category: g.category.unwrap_or(self.pack.category),
                    confidence: g.confidence.unwrap_or(self.pack.confidence),
                    source: g.source.clone().unwrap_or_else(|| self.pack.source.clone()),
                    note: g.note.clone(),
                    role: g.role.clone(),
                    listed_from: g.listed_from.clone(),
                    listed_to: g.listed_to.clone(),
                    caution: g.caution.clone().or_else(|| self.pack.caution.clone()),
                    basis: g.basis.or(self.pack.basis),
                });
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
[pack]
id = "sample"
title = "Sample"
source = "https://example.org/list"
licence = "CC0"
category = "exchange"
confidence = "high"

[[group]]
entity = "Example Exchange"
bitcoin = ["1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"]
ethereum = ["0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"]

[[group]]
entity = "Example Mixer"
category = "mixer"
confidence = "medium"
source = "https://example.org/mixer"
tron = ["TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"]
"#;

    /// A pack's text may hold no character that reorders text or shows nothing (ADR-0090):
    /// "Coin" + RLO + "esab" would show as "Coinbase". The pack is refused with the reason.
    #[test]
    fn refuses_text_that_reads_as_another() {
        for (from, to) in [
            (
                "entity = \"Example Exchange\"",
                "entity = \"Coin\u{202E}esab\u{202C}\"",
            ),
            ("entity = \"Example Mixer\"", "entity = \"Bin\u{200B}ance\""),
            (
                "source = \"https://example.org/mixer\"",
                "source = \"https://example.org/\u{2066}x\"",
            ),
            ("title = \"Sample\"", "title = \"Sam\u{FEFF}ple\""),
            (
                "confidence = \"medium\"",
                "confidence = \"medium\"\nnote = \"a\u{200F}b\"",
            ),
            (
                "confidence = \"medium\"",
                "confidence = \"medium\"\ncaution = \"x\u{202B}\"",
            ),
        ] {
            let text = SAMPLE.replacen(from, to, 1);
            assert_ne!(text, SAMPLE, "{to}");
            let e = PackFile::parse(&text, "mine.toml").unwrap_err().to_string();
            assert!(
                e.contains("text-direction character") || e.contains("invisible character"),
                "{to}: {e}"
            );
            assert!(e.contains("OpenChainTrail does not take it"), "{e}");
            // The message names the character by its code, never reordered by it.
            assert!(!e.contains(['\u{202E}', '\u{200B}', '\u{2066}']), "{e}");
        }
        // Letters of any script are plain text.
        let other = SAMPLE.replace("Example Mixer", "Нобитекс نوبیتکس");
        assert!(PackFile::parse(&other, "mine.toml").is_ok());
    }

    #[test]
    fn parses_and_flattens() {
        let p = PackFile::parse(SAMPLE, "sample").unwrap();
        let labels = p.labels().unwrap();
        assert_eq!(labels.len(), 3);
        assert_eq!(labels[0].category, EntityCategory::Exchange);
        assert_eq!(labels[0].source, "https://example.org/list");
        // Ethereum addresses are normalised to lowercase.
        assert_eq!(
            labels[1].address.as_str(),
            "0xd8da6bf26964af9d7eed9e03e53415d37aa96045"
        );
        assert_eq!(labels[2].category, EntityCategory::Mixer);
        assert_eq!(labels[2].confidence, Confidence::Medium);
        assert_eq!(labels[2].source, "https://example.org/mixer");
    }

    #[test]
    fn basis_role_and_listing_dates() {
        let text = SAMPLE
            .replace(
                "confidence = \"high\"\n",
                "confidence = \"high\"\nbasis = \"entity_published\"\n",
            )
            .replace(
                "entity = \"Example Exchange\"\n",
                "entity = \"Example Exchange\"\nrole = \"reserve wallet\"\nlisted_from = \"2026-10-31\"\nlisted_to = \"2026-12-01\"\n",
            );
        let p = PackFile::parse(&text, "sample").unwrap();
        assert_eq!(p.pack.basis, Some(Basis::EntityPublished));
        let labels = p.labels().unwrap();
        assert_eq!(labels[0].role.as_deref(), Some("reserve wallet"));
        assert_eq!(labels[0].listed_from.as_deref(), Some("2026-10-31"));
        assert_eq!(labels[0].listed_to.as_deref(), Some("2026-12-01"));
        assert_eq!(labels[2].role, None);
        assert_eq!(PackFile::parse(&p.to_toml(), "sample").unwrap(), p);

        // A group's own basis replaces the pack's for its labels only.
        let mixed = text.replace(
            "entity = \"Example Mixer\"\n",
            "entity = \"Example Mixer\"\nbasis = \"derived\"\n",
        );
        let p = PackFile::parse(&mixed, "sample").unwrap();
        let labels = p.labels().unwrap();
        assert_eq!(labels[0].basis, Some(Basis::EntityPublished));
        assert_eq!(labels[2].basis, Some(Basis::Derived));
        assert_eq!(PackFile::parse(&p.to_toml(), "sample").unwrap(), p);

        // A pack without them (every pack before ADR-0044) still loads.
        assert_eq!(PackFile::parse(SAMPLE, "sample").unwrap().pack.basis, None);

        let bad_date = text.replace("2026-12-01", "1 Dec 2026");
        assert!(PackFile::parse(&bad_date, "x").is_err());
        let backwards = text.replace("2026-12-01", "2026-01-01");
        assert!(PackFile::parse(&backwards, "x").is_err());
        let bad_basis = text.replace("entity_published", "hearsay");
        assert!(PackFile::parse(&bad_basis, "x").is_err());
    }

    /// A field this version does not know refuses the pack: dropped in silence, a misspelled
    /// warning would be missing and a newer version's pack could be read as another thing.
    #[test]
    fn a_field_this_version_does_not_know_refuses_the_pack() {
        for (from, to) in [
            (
                "licence = \"CC0\"\n",
                "licence = \"CC0\"\ncautoin = \"An allegation.\"\n",
            ),
            (
                "entity = \"Example Mixer\"\n",
                "entity = \"Example Mixer\"\nwithdrawn = true\n",
            ),
            ("[pack]\n", "later = 1\n[pack]\n"),
        ] {
            let text = SAMPLE.replacen(from, to, 1);
            assert_ne!(text, SAMPLE, "{to}");
            let e = PackFile::parse(&text, "mine.toml").unwrap_err().to_string();
            assert!(e.contains("unknown field"), "{to}: {e}");
        }
        let set = format!(
            "{SAMPLE}\n[[set]]\nentity = \"X\"\nchain = \"tron\"\nfile = \"x.bin\"\ncount = 1\nsha3_256 = \"\"\n"
        );
        assert!(PackFile::parse(&set, "mine.toml").is_ok());
        assert!(PackFile::parse(&format!("{set}prefix = 4\n"), "mine.toml").is_err());
        // Rows that hold counts and no name, as they are in the built-in packs.
        let key =
            format!("keys = []\nneeds = 1\nof = 2\nnamed_by = \"x\"\naddresses = 1\nnamed = 1\n");
        for (table, row) in [
            (
                "lender",
                "address = \"x\"\nfirst = \"2026-01-01\"\nlast = \"2026-01-02\"\nperiods = 1\naddresses = 1\n",
            ),
            (
                "change",
                "address = \"x\"\npaid = 1\nleft_over = 1\npaid_back = 1\nnamed = 1\n",
            ),
            ("key", key.as_str()),
        ] {
            let text = format!("{SAMPLE}\n[[{table}]]\n{row}withdrawn = true\n");
            let e = PackFile::parse(&text, "mine.toml").unwrap_err().to_string();
            assert!(e.contains("unknown field `withdrawn`"), "{table}: {e}");
        }
    }

    #[test]
    fn round_trips() {
        let p = PackFile::parse(SAMPLE, "sample").unwrap();
        let again = PackFile::parse(&p.to_toml(), "sample").unwrap();
        assert_eq!(p, again);
    }

    #[test]
    fn rejects_bad_data() {
        let bad_addr = SAMPLE.replace(
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb",
        );
        let err = PackFile::parse(&bad_addr, "x")
            .unwrap()
            .labels()
            .unwrap_err();
        assert!(err.to_string().contains("Example Exchange"), "{err}");

        let certain = SAMPLE.replace("confidence = \"high\"", "confidence = \"certain\"");
        assert!(PackFile::parse(&certain, "x").is_err());

        let bad_id = SAMPLE.replace("id = \"sample\"", "id = \"Bad Id\"");
        assert!(PackFile::parse(&bad_id, "x").is_err());

        assert!(PackFile::parse("not toml [", "x").is_err());
    }
}

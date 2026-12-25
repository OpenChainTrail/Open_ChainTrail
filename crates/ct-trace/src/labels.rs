//! Address label lookup. The real label dataset arrives in Phase 2; the engine only needs
//! this trait.

use std::collections::HashMap;

pub use ct_core::LabelLookup;
use ct_core::{Address, Chain, CodeFamily, KeyFamily, Label};

/// No labels: endpoints are found by behaviour only.
pub struct NoLabels;

impl LabelLookup for NoLabels {
    fn lookup(&self, _address: &Address) -> Option<Label> {
        None
    }
}

/// Labels held in memory (tests, user-supplied lists).
#[derive(Default)]
pub struct MemoryLabels {
    labels: HashMap<Address, Label>,
    codes: HashMap<(Chain, String), CodeFamily>,
    keys: HashMap<String, KeyFamily>,
}

impl MemoryLabels {
    pub fn new(labels: impl IntoIterator<Item = Label>) -> Self {
        MemoryLabels {
            labels: labels.into_iter().map(|l| (l.address.clone(), l)).collect(),
            codes: HashMap::new(),
            keys: HashMap::new(),
        }
    }

    /// The contracts with the code `code_hash` on `chain` are `family` (ADR-0127).
    pub fn with_code(mut self, chain: Chain, code_hash: &str, family: CodeFamily) -> Self {
        self.codes.insert((chain, code_hash.to_string()), family);
        self
    }

    /// The shared-signature addresses with the family's keys are its own (ADR-0132).
    pub fn with_keys(mut self, family: KeyFamily) -> Self {
        for k in &family.keys {
            self.keys.insert(k.clone(), family.clone());
        }
        self
    }
}

impl LabelLookup for MemoryLabels {
    fn lookup(&self, address: &Address) -> Option<Label> {
        self.labels.get(address).cloned()
    }

    fn by_code(&self, chain: Chain, code_hash: &str) -> Option<CodeFamily> {
        self.codes.get(&(chain, code_hash.to_string())).cloned()
    }

    fn by_key(&self, x: &str) -> Option<KeyFamily> {
        self.keys.get(x).cloned()
    }
}

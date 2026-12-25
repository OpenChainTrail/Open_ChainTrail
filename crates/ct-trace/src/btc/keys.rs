//! What the public keys a spend shows say of the address it empties (`docs/TRACING.md` §3.6, §3.7).
//! An address without a label of its own, or with a weak one, can still be named by its keys.
//! Nothing is read for it: the keys stand in the transactions the trace has read anyway.

use std::collections::HashMap;
use std::sync::OnceLock;

use ct_core::{Address, Claim, Confidence, Label, LabelLookup, ShownKeys, TxInput, UtxoTx};
use ct_heuristics::btc::company_key::{company_key_confidence, is_of, shared_addresses, x_of};

use super::{label_evidence, sanctioned_individual};
use crate::rules::n;
use crate::same_key::{bitcoin_twins, same_key_label};

/// The addresses whose keys the trace has seen, and what those keys say of each.
#[derive(Default)]
pub(super) struct KeyNames {
    seen: HashMap<Address, Seen>,
}

struct Seen {
    /// The transaction whose input showed them.
    txid: String,
    keys: ShownKeys,
    /// Worked out when it is first asked for.
    name: OnceLock<Option<Label>>,
}

impl KeyNames {
    /// Keep the keys `tx` shows of the addresses it empties.
    pub(super) fn note(&mut self, tx: &UtxoTx) {
        for i in &tx.inputs {
            let Some(a) = i.address.as_ref().filter(|a| !self.seen.contains_key(*a)) else {
                continue;
            };
            if let Some(keys) = i.shown_keys() {
                self.seen.insert(
                    a.clone(),
                    Seen {
                        txid: tx.txid.clone(),
                        keys,
                        name: OnceLock::new(),
                    },
                );
            }
        }
    }

    /// The label of `address`: its own, or the one its keys give it where it has none or only
    /// a weak one of a service.
    pub(super) fn label_of(&self, labels: &dyn LabelLookup, address: &Address) -> Option<Label> {
        let own = labels.lookup(address);
        if own
            .as_ref()
            .is_some_and(|l| l.claim.confidence() > Confidence::Low || !l.category.is_endpoint())
        {
            return own;
        }
        let by_key = self.seen.get(address).and_then(|s| {
            s.name
                .get_or_init(|| name_by_keys(labels, address, &s.keys, &s.txid))
                .clone()
        });
        match (own, by_key) {
            (Some(own), Some(k)) if k.claim.confidence() <= own.claim.confidence() => Some(own),
            (own, by_key) => by_key.or(own),
        }
    }
}

/// The name the keys shown in `txs` give `address`, where one of them pays out of it: for the
/// address's own page. Its own labels are not asked.
pub fn key_label_in(labels: &dyn LabelLookup, address: &Address, txs: &[UtxoTx]) -> Option<Label> {
    let mut paid_out = txs.iter().flat_map(|t| {
        let own = |i: &&TxInput| i.address.as_ref() == Some(address);
        let shown = t.inputs.iter().filter(own).find_map(TxInput::shown_keys);
        shown.map(|keys| (keys, &t.txid))
    });
    let (shown, txid) = paid_out.next()?;
    name_by_keys(labels, address, &shown, txid)
}

/// The other addresses of the one key a payment out of `address` among `txs` shows
/// (ADR-0133). None where they show none, or a key everybody knows.
pub fn key_twins_in(address: &Address, txs: &[UtxoTx]) -> Vec<Address> {
    let shown = txs.iter().flat_map(|t| &t.inputs).find_map(|i| {
        let own = i.address.as_ref() == Some(address);
        own.then(|| i.shown_keys()).flatten()
    });
    shown.map_or_else(Vec::new, |s| bitcoin_twins(address, &s))
}

/// What the keys a payment out of `address` showed say of it, by either rule. A script with
/// several keys can hold a company's (§3.6); one key can run other addresses with a label (§3.7).
fn name_by_keys(
    labels: &dyn LabelLookup,
    address: &Address,
    shown: &ShownKeys,
    txid: &str,
) -> Option<Label> {
    key_label(labels, address, shown, txid).or_else(|| same_key_label(labels, address, shown, txid))
}

/// What the keys a payment out of `address` showed (in `txid`) say of it: the company whose
/// keys stand in its script (ADR-0132). An inference, never surer than the label it rests on.
pub fn key_label(
    labels: &dyn LabelLookup,
    address: &Address,
    shown: &ShownKeys,
    txid: &str,
) -> Option<Label> {
    let family = shown
        .keys
        .iter()
        .filter_map(|k| labels.by_key(&x_of(k)?))
        .find(|f| is_of(f, shown))?;
    if !shared_addresses(shown).contains(address) {
        return None;
    }
    let company = labels
        .lookup(&family.named_by)
        .filter(|l| l.category.is_endpoint() && !sanctioned_individual(l))?;
    let sure = company_key_confidence(&family);
    let counted = family
        .as_of
        .as_deref()
        .map(|d| format!(", counted {d}"))
        .unwrap_or_default();
    let (keys, have) = match family.keys.len() {
        1 => ("one of its keys is".to_string(), "it"),
        k => (format!("{k} of its keys are"), "them"),
    };
    let mut evidence = vec![format!(
        "the payment out of it in transaction {txid} shows its script ({} of {} keys must sign): {keys} the same in all of {} addresses seen with {have} (list {}{counted}), and the {} of those that had a name already were all one company's",
        family.needs,
        family.of,
        n(family.addresses),
        family.source,
        n(family.named),
    )];
    evidence.push(if sure == Confidence::Low {
        "the other keys are enough to sign without the company's, so anybody could have put its key there to look like it".to_string()
    } else {
        "nobody can pay out of it unless the company signs too".to_string()
    });
    evidence.push(if family.named_by == *address {
        label_evidence(&company)
    } else {
        format!(
            "the name is that of {}: {}",
            company.address,
            label_evidence(&company)
        )
    });
    Some(Label {
        address: address.clone(),
        entity: company.entity,
        category: company.category,
        claim: Claim::Inference {
            heuristic: "label.company_key".into(),
            confidence: sure.min(company.claim.confidence()),
            evidence,
        },
        note: None,
    })
}

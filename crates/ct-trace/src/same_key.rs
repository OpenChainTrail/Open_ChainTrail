//! One key, one holder, on every chain (`docs/TRACING.md` §3.7, ADR-0133). The same private key
//! runs one address on Ethereum and each of its rollups, one on Tron and several on Bitcoin. Where
//! an address is shown to be run by a key, a label on another address of that key names it too.

use ct_core::{Address, Chain, Claim, Confidence, Label, LabelLookup, ShownKeys};
use ct_heuristics::one_key::{Key, is_known_account};

use crate::btc::{label_evidence, sanctioned_individual};

/// The rule's id.
pub(crate) const SAME_KEY: &str = "label.same_key";

/// Whether a name was given by this rule.
pub(crate) fn by_same_key(label: &Label) -> bool {
    matches!(&label.claim, Claim::Inference { heuristic, .. } if heuristic == SAME_KEY)
}

/// The surest name on Tron counts for no more than this on another chain: a Tron account can be
/// handed to another key, and whether this one was is not looked at.
const FROM_TRON_MAX: Confidence = Confidence::Medium;

/// The same 20 bytes on the other account chains: where a key runs the account `address`, the
/// same key runs these. Ethereum first, then Tron, then the rollups. None for Bitcoin.
pub fn account_twins(address: &Address) -> Vec<Address> {
    let Some(hex) = address.account_hex() else {
        return Vec::new();
    };
    let ethereum = Address::parse(Chain::Ethereum, &format!("0x{hex}")).ok();
    let tron = Address::tron_from_hex(&hex).ok();
    let rollups = Chain::ROLLUPS
        .iter()
        .filter_map(|&c| ethereum.as_ref()?.on(c));
    ethereum
        .iter()
        .cloned()
        .chain(tron)
        .chain(rollups)
        .filter(|a| a != address)
        .collect()
}

/// The other addresses of the one key a payment out of the Bitcoin address `address` showed:
/// its accounts, then its other Bitcoin addresses. None where the script needs more keys than
/// one, the key does not make this very address, or everybody knows its private half.
pub fn bitcoin_twins(address: &Address, shown: &ShownKeys) -> Vec<Address> {
    twins_of(address, shown)
        .filter(|(key, _)| !key.is_no_secret())
        .map_or_else(Vec::new, |(_, twins)| twins)
}

fn twins_of(address: &Address, shown: &ShownKeys) -> Option<(Key, Vec<Address>)> {
    let ([key], 1) = (shown.keys.as_slice(), shown.needs) else {
        return None;
    };
    let key = Key::parse(key)?;
    let own = key.bitcoin();
    if !own.contains(address) {
        return None;
    }
    let ethereum = key.ethereum();
    let mut twins = vec![ethereum.clone()];
    twins.extend(account_twins(&ethereum));
    twins.extend(own.into_iter().filter(|a| a != address));
    Some((key, twins))
}

/// The surest label of a service on one of `twins`, and how sure it is on another chain.
fn surest(labels: &dyn LabelLookup, twins: &[Address]) -> Option<(Label, Confidence)> {
    let mut best: Option<(Label, Confidence)> = None;
    for l in twins.iter().filter_map(|a| labels.of_twin(a)) {
        if !l.category.is_endpoint() || sanctioned_individual(&l) {
            continue;
        }
        let mut sure = l.claim.confidence();
        if l.address.chain() == Chain::Tron {
            sure = sure.min(FROM_TRON_MAX);
        }
        if best.as_ref().is_none_or(|(_, b)| sure > *b) {
            best = Some((l, sure));
        }
    }
    best
}

/// `found` as the name of `address`, whose key `shown` says how it is known.
fn named(address: &Address, (found, sure): (Label, Confidence), shown: String) -> Label {
    let there = &found.address;
    let mut evidence = vec![
        shown,
        format!(
            "the same key runs {there} on {}: whoever can pay out of the one can pay out of the other",
            there.chain().display_name()
        ),
        format!("the name is that of {there}: {}", label_evidence(&found)),
    ];
    if sure < found.claim.confidence() {
        evidence.push(
            "a Tron account can be handed to another key, and whether this one was is not looked at"
                .into(),
        );
    }
    Label {
        address: address.clone(),
        entity: found.entity,
        category: found.category,
        claim: Claim::Inference {
            heuristic: SAME_KEY.into(),
            confidence: sure,
            evidence,
        },
        note: None,
    }
}

/// The name of the Bitcoin address `address` by the one key a payment out of it (`txid`)
/// showed, where another address of that key carries a service's label. Nothing is read: the
/// address itself proves the key.
pub fn same_key_label(
    labels: &dyn LabelLookup,
    address: &Address,
    shown: &ShownKeys,
    txid: &str,
) -> Option<Label> {
    let (key, twins) = twins_of(address, shown)?;
    let found = surest(labels, &twins)?;
    // Asked last: it takes longer than the rest together.
    if key.is_no_secret() {
        return None;
    }
    let proof = format!("the payment out of it in transaction {txid} shows its public key");
    Some(named(address, found, proof))
}

/// What another account chain says of the account `address`: the name it would have, if the
/// account is run by its own key. That is still to be shown ([`AccountTwin::proved`]).
pub struct AccountTwin {
    address: Address,
    found: (Label, Confidence),
}

impl AccountTwin {
    /// How sure the name would be.
    pub fn confidence(&self) -> Confidence {
        self.found.1
    }

    /// The name, given a transaction of the account signed with its own key. Where the same
    /// digits are a contract on one chain, no key runs them there and none ever will: a
    /// signature on any chain shows that these are no contract's.
    pub fn proved(self, tx_hash: &str) -> Label {
        let proof = format!("its own key signed its transaction {tx_hash}");
        named(&self.address, self.found, proof)
    }
}

/// Whether an account with the same digits on another chain carries a service's label.
pub fn account_twin(labels: &dyn LabelLookup, address: &Address) -> Option<AccountTwin> {
    let found = surest(labels, &account_twins(address))?;
    (!is_known_account(address)).then(|| AccountTwin {
        address: address.clone(),
        found,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::MemoryLabels;
    use ct_core::EntityCategory;

    /// A key of the linking study's vectors (its private key was made for the test).
    const KEY: &str = "02d714a52f5e70b65f8f5a7d787f0f733c8c47ff3b4676393fa49c724e79dca694";
    const TX: &str = "aa11";

    fn key() -> Key {
        Key::parse(KEY).unwrap()
    }

    fn label(address: Address, entity: &str, confidence: Confidence) -> Label {
        Label {
            address,
            entity: entity.into(),
            category: EntityCategory::Exchange,
            claim: Claim::Attribution {
                source: "test-pack".into(),
                confidence,
                as_of: None,
                url: None,
            },
            note: None,
        }
    }

    fn name(labels: impl IntoIterator<Item = Label>, address: &Address) -> Option<Label> {
        same_key_label(
            &MemoryLabels::new(labels),
            address,
            &ShownKeys::one(KEY.into()),
            TX,
        )
    }

    #[test]
    fn an_account_has_the_same_digits_on_every_account_chain() {
        let twins = account_twins(&key().tron());
        let chains: Vec<Chain> = twins.iter().map(Address::chain).collect();
        assert_eq!(
            chains,
            [
                Chain::Ethereum,
                Chain::Arbitrum,
                Chain::Optimism,
                Chain::Base
            ]
        );
        assert_eq!(twins[0], key().ethereum());
        assert_eq!(account_twins(&twins[1])[1], key().tron());
        assert!(account_twins(&key().bitcoin()[0]).is_empty());
    }

    #[test]
    fn a_bitcoin_address_takes_the_name_of_its_keys_account() {
        for address in key().bitcoin() {
            let l = name(
                [label(key().ethereum(), "Gate", Confidence::High)],
                &address,
            )
            .expect("named");
            assert_eq!((l.entity.as_str(), &l.address), ("Gate", &address));
            assert_eq!(l.claim.confidence(), Confidence::High);
            assert!(by_same_key(&l));
            let Claim::Inference { evidence, .. } = &l.claim else {
                panic!("not inferred")
            };
            assert!(evidence[0].contains(TX) && evidence[1].contains("on Ethereum"));
            assert!(evidence[2].contains("labelled Gate by test-pack"));
        }
    }

    #[test]
    fn the_surest_name_counts_and_a_name_from_tron_at_most_medium() {
        let address = &key().bitcoin()[3];
        let tron = label(key().tron(), "Gate", Confidence::High);
        let l = name([tron.clone()], address).unwrap();
        assert_eq!(l.claim.confidence(), Confidence::Medium);
        assert!(format!("{:?}", l.claim).contains("handed to another key"));
        let other = label(key().bitcoin()[0].clone(), "Gate US", Confidence::High);
        let l = name([tron, other], address).unwrap();
        assert_eq!(
            (&*l.entity, l.claim.confidence()),
            ("Gate US", Confidence::High)
        );
    }

    #[test]
    fn no_name_without_the_proof_or_from_what_is_no_service() {
        let gate = || label(key().ethereum(), "Gate", Confidence::High);
        // The key makes another address than this one.
        assert!(name([gate()], &crate::testing::addr(7)).is_none());
        let l = MemoryLabels::new([gate()]);
        let mut shown = ShownKeys::one(KEY.into());
        shown.keys.push(KEY.into());
        assert!(same_key_label(&l, &key().bitcoin()[0], &shown, TX).is_none());
        let mut thief = gate();
        thief.category = EntityCategory::Scam;
        assert!(name([thief], &key().bitcoin()[0]).is_none());
    }

    /// The private key 1 is everybody's, on every chain.
    #[test]
    fn a_key_everybody_knows_carries_no_name() {
        const ONE: &str = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        let one = Key::parse(ONE).unwrap();
        let l = MemoryLabels::new([label(one.ethereum(), "Gate", Confidence::High)]);
        let shown = ShownKeys::one(ONE.into());
        assert!(same_key_label(&l, &one.bitcoin()[0], &shown, TX).is_none());
        assert!(account_twin(&l, &one.tron()).is_none());
    }
}

//! Shared-signature addresses that all hold the same company's keys (TRACING.md §3.6,
//! ADR-0132). A payment out of such an address shows its script, and with it every key that
//! may sign. A company that gives each customer an address of this kind puts its own keys into
//! all of them, so one more address with those keys is one more of the company's.

use ct_core::{Address, BitcoinAddressKind, Confidence, KeyFamily, ShownKeys};
use sha2::{Digest, Sha256};

use crate::one_key::{bitcoin, hash160};

/// The script that asks for `needs` of these keys.
fn script(shown: &ShownKeys) -> Option<Vec<u8>> {
    let number = |n: usize| {
        (1..=16)
            .contains(&n)
            .then(|| 0x50 + u8::try_from(n).expect("16 or less"))
    };
    let mut out = vec![number(shown.needs)?];
    for key in &shown.keys {
        let key = hex::decode(key).ok()?;
        out.push(u8::try_from(key.len()).ok().filter(|n| *n <= 75)?);
        out.extend_from_slice(&key);
    }
    out.push(number(shown.keys.len())?);
    out.push(0xae);
    Some(out)
}

/// The addresses these keys share on Bitcoin, one for each way of wrapping their script. What
/// a transaction shows in its witness is not covered by its id, so keys count for an address
/// only when they make that address.
pub fn shared_addresses(shown: &ShownKeys) -> Vec<Address> {
    let Some(script) = script(shown) else {
        return Vec::new();
    };
    let hash = Sha256::digest(&script);
    let mut wrapped = vec![0x00, 0x20];
    wrapped.extend_from_slice(&hash);
    vec![
        bitcoin(BitcoinAddressKind::P2sh, &hash160(&script)),
        bitcoin(BitcoinAddressKind::P2sh, &hash160(&wrapped)),
        bitcoin(BitcoinAddressKind::P2wsh, &hash),
    ]
}

/// The x coordinate of a key in hex, the same in its shorter and its older form.
pub fn x_of(key: &str) -> Option<String> {
    matches!(key.len(), 66 | 130).then(|| key[2..66].to_ascii_lowercase())
}

/// Whether an address with these keys is of `family`: as many keys, as many needed, and every
/// one of the family's among them.
pub fn is_of(family: &KeyFamily, shown: &ShownKeys) -> bool {
    let have: Vec<String> = shown.keys.iter().filter_map(|k| x_of(k)).collect();
    shown.needs == family.needs
        && shown.keys.len() == family.of
        && family.keys.iter().all(|k| have.contains(k))
}

/// How sure the name of such an address can be. The company's keys are public, so anybody can
/// make an address that lists them. Where nobody else's keys are enough to sign, a payment out
/// of the address shows that the company signed it: Medium. Where the other keys are enough
/// without the company's, somebody could have borrowed the key to look like the company: Low.
pub fn company_key_confidence(family: &KeyFamily) -> Confidence {
    if family.of.saturating_sub(family.keys.len()) < family.needs {
        Confidence::Medium
    } else {
        Confidence::Low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPANY: &str = "0278143ae674b77ed33bdc93abdea3b13cf5e13e849f5a8bdf86fffdecb26f230a";
    const OTHER: &str = "037f0aff6d6aa9d35467901c84fead8e0ff0b728dd0c161bcaa08d0e2701d22fc6";

    fn shown(needs: usize, keys: &[&str]) -> ShownKeys {
        ShownKeys {
            needs,
            keys: keys.iter().map(|k| k.to_string()).collect(),
        }
    }

    fn family(needs: usize, of: usize, keys: &[&str]) -> KeyFamily {
        KeyFamily {
            keys: keys.iter().map(|k| x_of(k).unwrap()).collect(),
            needs,
            of,
            named_by: Address::parse(
                ct_core::Chain::Bitcoin,
                "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH",
            )
            .unwrap(),
            addresses: 100,
            named: 90,
            source: "company-keys".into(),
            as_of: None,
        }
    }

    #[test]
    fn an_address_is_of_the_family_only_with_all_its_keys_and_its_numbers() {
        let f = family(2, 2, &[COMPANY]);
        assert!(is_of(&f, &shown(2, &[OTHER, COMPANY])));
        // The same key written in its other form (its y the other way round is another point
        // with the same x: nobody but its owner can sign for that one either).
        assert!(is_of(
            &f,
            &shown(2, &[&COMPANY.replacen("02", "03", 1), OTHER])
        ));
        assert!(
            !is_of(&f, &shown(1, &[OTHER, COMPANY])),
            "one signature is enough here"
        );
        assert!(!is_of(&f, &shown(2, &[OTHER, COMPANY, OTHER])));
        assert!(!is_of(&f, &shown(2, &[OTHER, OTHER])));
        assert!(!is_of(&f, &ShownKeys::one(COMPANY.into())));
    }

    #[test]
    fn a_key_the_others_can_do_without_is_only_a_possibility() {
        assert_eq!(
            company_key_confidence(&family(2, 2, &[COMPANY])),
            Confidence::Medium
        );
        assert_eq!(
            company_key_confidence(&family(2, 3, &[COMPANY, OTHER])),
            Confidence::Medium
        );
        assert_eq!(
            company_key_confidence(&family(2, 3, &[COMPANY])),
            Confidence::Low
        );
        assert_eq!(
            company_key_confidence(&family(1, 2, &[COMPANY])),
            Confidence::Low
        );
    }

    #[test]
    fn keys_that_make_no_script_make_no_address() {
        assert!(shared_addresses(&ShownKeys::default()).is_empty());
        assert!(shared_addresses(&shown(17, &[COMPANY])).is_empty());
        assert!(shared_addresses(&shown(1, &["zz"])).is_empty());
    }
}

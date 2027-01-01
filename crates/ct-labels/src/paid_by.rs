//! Wallets of services that only customers' deposit addresses pay (`data/paid-by-deposit-addresses.toml`,
//! counted on a week of payments; ADR-0190). It names nobody: the names are labels.

use std::collections::HashSet;
use std::sync::OnceLock;

use ct_core::{Address, Chain};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    ethereum: Vec<(String, u32)>,
}

/// Whether `address` is such a wallet: a payment into it says that the payer is a deposit address.
pub fn only_deposit_addresses_pay(address: &Address) -> bool {
    static LISTED: OnceLock<HashSet<String>> = OnceLock::new();
    address.chain() == Chain::Ethereum
        && LISTED
            .get_or_init(|| {
                let file: File =
                    toml::from_str(include_str!("../../../data/paid-by-deposit-addresses.toml"))
                        .unwrap_or(File { ethereum: vec![] });
                file.ethereum.into_iter().map(|(a, _)| a).collect()
            })
            .contains(address.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_reads_and_every_wallet_on_it_is_found() {
        let text = include_str!("../../../data/paid-by-deposit-addresses.toml");
        let file: File = toml::from_str(text).unwrap();
        assert!(file.ethereum.len() >= 50);
        for (a, payers) in &file.ethereum {
            let address = Address::parse(Chain::Ethereum, a).unwrap();
            assert!(only_deposit_addresses_pay(&address), "{a}");
            assert!(*payers >= 100, "{a}");
        }
    }
}

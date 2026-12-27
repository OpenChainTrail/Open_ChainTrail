//! Bitcoin (UTXO) heuristics. See `docs/TRACING.md` §3.

pub mod batch_chain;
pub mod change;
pub mod change_card;
pub mod cluster;
pub mod coinjoin;
pub mod company_key;
pub mod connect;
pub mod deposit;
pub mod dormancy;
pub mod lightning;
pub mod payout_chain;
pub mod service;
pub mod shape;
pub mod split;
pub mod swap_vault;

pub use batch_chain::BatchRun;
pub use change::{
    ChangeGuess, ChangeSignal, ChangeVote, change_votes, combine_votes, detect_change,
};
pub use cluster::{Clusters, MergeEvidence};
pub use coinjoin::{CoinJoinInfo, CoinJoinKind, detect_coinjoin};
pub use deposit::{DepositForwarding, deposit_forwarding};
pub use dormancy::{Dormancy, dormancy};
pub use payout_chain::{PayoutChain, payout_chains};
pub use service::{ServiceHint, service_from_summary};
pub use shape::{TxShape, classify, is_peel_step};
pub use split::round_split;
pub use swap_vault::{SwapVault, VaultNetwork, swap_vault};

use ct_core::{TxOutput, UtxoTx};

/// Outputs that can carry value onward (excludes OP_RETURN data outputs).
pub(crate) fn spendable_outputs(tx: &UtxoTx) -> impl Iterator<Item = &TxOutput> {
    tx.outputs.iter().filter(|o| o.script_type.is_spendable())
}

#[cfg(test)]
pub(crate) mod fixtures {
    use ct_core::UtxoTx;

    pub fn tx(name: &str) -> UtxoTx {
        let path = format!(
            "{}/tests/fixtures/btc/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let json = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        ct_providers::esplora::parse_tx_json(&json).unwrap()
    }
}

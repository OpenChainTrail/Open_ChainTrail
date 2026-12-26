//! A swap network's Bitcoin vault told by the notes in its own payments (ADR-0148, TRACING.md §3.8), where the
//! trace's engine does not look: on an address page, and at a trace's busy ends, whose page is read beside
//! the trace ([`crate::pays_into`]).

use ct_core::{Address, UtxoTx};
use ct_heuristics::btc::{VaultNetwork, swap_vault};
use ct_labels::LabelIndex;

use crate::views::SwapVaultView;

/// What the page shows of `address`, `leads` being the trace's leads there. Nothing where a label names it.
pub(crate) fn on_page(
    labels: &LabelIndex,
    address: &Address,
    page: &[UtxoTx],
    leads: Vec<u32>,
) -> Option<SwapVaultView> {
    if !labels.all(address).is_empty() {
        return None;
    }
    let listed = |a: &Address| {
        let all = labels.all(a);
        all.iter().find_map(|l| VaultNetwork::of_label(&l.entity))
    };
    let found = swap_vault(address, page, &listed)?;
    let (title, _, claim) = ct_trace::btc::vault_end(&found);
    Some(SwapVaultView {
        address: address.to_string(),
        title,
        network: found.network.map(|n| n.name().to_string()),
        claim,
        leads,
    })
}

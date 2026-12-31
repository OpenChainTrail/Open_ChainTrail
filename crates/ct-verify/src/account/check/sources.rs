//! Which source gave the trace each fact: a source never checks its own answer.

use ct_trace::account::testing::AccountRecording;

/// A gap for a Tron recording made before the source of each fact was kept (audit LA-5).
pub(super) const UNRECORDED_ANSWERERS: &str = "this recording does not say which source answered each transaction and address (it was made before OpenChainTrail kept that): where one source failed during the trace and another answered, that answer was checked like the rest, possibly against the source that gave it";

/// Kinds of fact whose sources are compared by [`same_service`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FactKind {
    Transaction,
    Address,
}

/// Whether the verifier's source `checker` reads the same service the trace's reader `reader`
/// read a fact of this kind from: its agreement would only repeat that answer. The same name
/// is the same service; besides, a Tron address's facts TronGrid's reader gave (the `/v1`
/// lists' counts, `/wallet/getcontract`) are what TronGrid's node API source reads to check
/// them.
pub(super) fn same_service(checker: &str, reader: &str, kind: FactKind) -> bool {
    checker == reader
        || (kind == FactKind::Address
            && reader == ct_providers::TRONGRID_HOST
            && checker == crate::account::tron::TRONGRID_NODE)
}

/// Whether `checker`'s agreement on a transaction `reader` gave checks only what the raw
/// transaction proves: TronGrid's node API is the service TronGrid's reader read the
/// transaction from, so its block, time, fee, result, events and internal transfers repeat that
/// answer; only the raw bytes, hashed to the id, are the chain's own (ADR-0020 addendum).
pub(super) fn raw_bytes_only(checker: &str, reader: &str) -> bool {
    checker == crate::account::tron::TRONGRID_NODE && reader == ct_providers::TRONGRID_HOST
}

/// The source that answered the trace for this transaction, when the recording says.
pub(super) fn answered_tx<'r>(rec: &'r AccountRecording, hash: &str) -> Option<&'r str> {
    rec.tx_sources.as_ref()?.get(hash).map(String::as_str)
}

/// The source that gave the trace this address's facts, when the recording says.
pub(super) fn answered_account<'r>(rec: &'r AccountRecording, address: &str) -> Option<&'r str> {
    rec.account_sources
        .as_ref()?
        .get(address)
        .map(String::as_str)
}

/// Where the recording's histories were read from (before recordings kept it, the only
/// history source of each chain).
pub(super) fn history_source(rec: &AccountRecording) -> String {
    match (&rec.history_source, rec.chain) {
        (Some(s), _) => s.clone(),
        (None, Some(ct_core::Chain::Tron)) => "api.trongrid.io".into(),
        (None, _) => "eth.blockscout.com".into(),
    }
}

/// Where the recording's transactions and address facts were read from (before recordings
/// kept it, the only source of each chain).
pub(super) fn tx_source(rec: &AccountRecording) -> String {
    match (&rec.tx_source, rec.chain) {
        (Some(s), _) => s.clone(),
        (None, Some(ct_core::Chain::Tron)) => "api.trongrid.io".into(),
        (None, _) => "eth.blockscout.com".into(),
    }
}

/// A gap for a kind of fact no source here can check, saying what would.
pub(super) fn no_source_gap(rec: &AccountRecording, what: &str) -> String {
    match rec.chain {
        // Read by an earlier reader (before ADR-0023): Alchemy, with a key, lists and counts.
        Some(ct_core::Chain::Ethereum) if tx_source(rec) != "eth-mainnet.g.alchemy.com" => format!(
            "{what}: not checked (needs an Alchemy key: the free public node cannot list or count them)"
        ),
        Some(ct_core::Chain::Ethereum) => format!(
            "{what}: not checked (no source other than the one the trace read could list or count them)"
        ),
        Some(ct_core::Chain::Tron) => format!(
            "{what}: not checked (no open source shows them; the free Alchemy key in Settings lets TRX histories be checked)"
        ),
        _ => format!("{what}: not checked (no source here can list or count them)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audit LA-5: TronGrid's node API source reads the lists and the contract call TronGrid's
    /// reader gave an address's facts from, so it never checks those; another company's own answers
    /// are never checked against itself.
    #[test]
    fn the_same_service_never_checks_its_own_answer() {
        let (grid, node, other) = (
            ct_providers::TRONGRID_HOST,
            crate::account::tron::TRONGRID_NODE,
            ct_providers::ALCHEMY_TRON_HOST,
        );
        assert!(same_service(other, other, FactKind::Transaction));
        assert!(same_service(other, other, FactKind::Address));
        assert!(same_service(node, grid, FactKind::Address));
        assert!(!same_service(other, grid, FactKind::Address));
        assert!(!same_service(node, other, FactKind::Address));
        assert!(!same_service(node, grid, FactKind::Transaction));
    }
}

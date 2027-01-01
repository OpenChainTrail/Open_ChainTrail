//! Esplora REST API (mempool.space, blockstream.info, or a self-hosted electrs/Esplora).
//!
//! API reference: https://github.com/Blockstream/esplora/blob/master/API.md

use std::sync::Arc;

use async_trait::async_trait;
use ct_core::{
    Address, AddressSummary, BlockRef, Chain, MAX_SATS, OutputSpend, ScriptType, ShownKeys,
    SignatureKind, TxInput, TxOutput, UtxoTx,
};
use serde::Deserialize;

use crate::bitcoin::{AddressStart, BitcoinProvider, TxsBetween, normalize_txid, require_bitcoin};
use crate::error::{ProviderError, Result};
use crate::http::{HttpClient, Transport, get_json};

mod between;
mod raw_block;

pub struct Esplora {
    name: String,
    /// Base URL including the API prefix, without trailing slash,
    /// e.g. `https://mempool.space/api`.
    base: String,
    transport: Arc<dyn Transport>,
    /// Transactions on the first page of an address with more.
    first_page: usize,
}

impl Esplora {
    pub fn new(name: impl Into<String>, base: impl Into<String>, http: HttpClient) -> Self {
        Self::with_transport(name, base, Arc::new(http))
    }

    pub fn with_transport(
        name: impl Into<String>,
        base: impl Into<String>,
        transport: Arc<dyn Transport>,
    ) -> Self {
        let base = base.into().trim_end_matches('/').to_string();
        Esplora {
            name: name.into(),
            base,
            transport,
            first_page: PAGE,
        }
    }

    pub fn mempool_space(http: HttpClient) -> Self {
        Self::new("mempool.space", "https://mempool.space/api", http).with_long_first_page()
    }

    pub fn blockstream(http: HttpClient) -> Self {
        Self::new("blockstream.info", "https://blockstream.info/api", http)
    }

    /// Blockstream's software at a public address of its own (ADR-0187).
    pub fn btcscan(http: HttpClient) -> Self {
        Self::new("btcscan.org", "https://btcscan.org/api", http)
    }

    /// A volunteer's mempool explorer (ADR-0187).
    pub fn emzy(http: HttpClient) -> Self {
        Self::new("mempool.emzy.de", "https://mempool.emzy.de/api", http).with_long_first_page()
    }

    fn with_long_first_page(mut self) -> Self {
        self.first_page = LONG_PAGE;
        self
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        let url = format!("{}{}", self.base, path);
        get_json(self.transport.as_ref(), &self.name, &url).await
    }

    fn bad(&self, detail: impl Into<String>) -> ProviderError {
        ProviderError::BadResponse {
            source_name: self.name.clone(),
            detail: detail.into(),
        }
    }
}

#[async_trait]
impl BitcoinProvider for Esplora {
    fn name(&self) -> &str {
        &self.name
    }

    async fn tip_height(&self) -> Result<u64> {
        let url = format!("{}/blocks/tip/height", self.base);
        let text = self.transport.get_text(&self.name, &url).await?;
        text.trim()
            .parse()
            .map_err(|_| self.bad(format!("tip height not a number: {text}")))
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary> {
        require_bitcoin(address)?;
        let raw: EAddress = self.get(&format!("/address/{address}")).await?;
        Ok(raw.into_summary(address.clone()))
    }

    async fn address_start(&self, address: &Address) -> Result<AddressStart> {
        require_bitcoin(address)?;
        // Unconfirmed transactions first, then the newest confirmed ones.
        let raw: Vec<ETx> = self.get(&format!("/address/{address}/txs")).await?;
        let txs: Vec<UtxoTx> = raw
            .into_iter()
            .map(|t| t.into_tx().map_err(|e| self.bad(e)))
            .collect::<Result<_>>()?;
        Ok(AddressStart {
            summary: whole_history_summary(address, &txs, self.first_page),
            txs,
        })
    }

    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>> {
        require_bitcoin(address)?;
        let path = match after_txid {
            Some(t) => format!("/address/{address}/txs/chain/{}", normalize_txid(t)?),
            None => format!("/address/{address}/txs/chain"),
        };
        let raw: Vec<ETx> = self.get(&path).await?;
        raw.into_iter()
            .map(|t| t.into_tx().map_err(|e| self.bad(e)))
            .collect()
    }

    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        self.read_between(address, from, to).await
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx> {
        let txid = normalize_txid(txid)?;
        let raw: ETx = self.get(&format!("/tx/{txid}")).await?;
        raw.into_tx().map_err(|e| self.bad(e))
    }

    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>> {
        let txid = normalize_txid(txid)?;
        let raw: Vec<EOutspend> = self.get(&format!("/tx/{txid}/outspends")).await?;
        Ok(raw.into_iter().map(EOutspend::into_spend).collect())
    }
}

/// Confirmed transactions on a page of an address with more, and the fewest any Esplora server puts
/// on its first page: a shorter one holds the whole history.
pub(crate) const PAGE: usize = 25;
/// What mempool.space's program puts on that first page.
const LONG_PAGE: usize = 50;

/// The summary `/address/:address` would give, counted from the address's whole history;
/// `None` when the page may not hold all of it: too long, or a coin spent from the address
/// whose arrival is not on it.
fn whole_history_summary(address: &Address, txs: &[UtxoTx], page: usize) -> Option<AddressSummary> {
    if txs.is_empty() || txs.len() >= page {
        return None;
    }
    let ours = |a: &Option<Address>| a.as_ref() == Some(address);
    let mut s = AddressSummary {
        address: address.clone(),
        tx_count: 0,
        received_outputs: 0,
        received: 0,
        spent_outputs: 0,
        spent: 0,
        unconfirmed_tx_count: 0,
        unconfirmed_delta: 0,
    };
    for t in txs {
        let paid: Vec<u64> = t
            .outputs
            .iter()
            .filter(|o| ours(&o.address))
            .map(|o| o.value)
            .collect();
        let mut used: Vec<u64> = Vec::new();
        for i in t.inputs.iter().filter(|i| ours(&i.address)) {
            let from = i.prev_txid.as_deref()?;
            if !txs.iter().any(|p| p.txid == from) {
                return None;
            }
            used.push(i.value);
        }
        if paid.is_empty() && used.is_empty() {
            return None; // not a movement of this address: not the page asked for
        }
        let sum = |v: &[u64]| v.iter().map(|x| u128::from(*x)).sum::<u128>();
        if t.block.is_some() {
            s.tx_count += 1;
            s.received_outputs += paid.len() as u64;
            s.received += sum(&paid);
            s.spent_outputs += used.len() as u64;
            s.spent += sum(&used);
        } else {
            s.unconfirmed_tx_count += 1;
            s.unconfirmed_delta += sum(&paid) as i128 - sum(&used) as i128;
        }
    }
    Some(s)
}

/// Parse a raw Esplora `/tx/:txid` JSON document. Used to load saved fixtures in tests.
pub fn parse_tx_json(json: &str) -> std::result::Result<UtxoTx, String> {
    serde_json::from_str::<ETx>(json)
        .map_err(|e| e.to_string())?
        .into_tx()
}

/// Parse a raw Esplora `/tx/:txid/outspends` JSON document.
pub fn parse_outspends_json(json: &str) -> std::result::Result<Vec<OutputSpend>, String> {
    serde_json::from_str::<Vec<EOutspend>>(json)
        .map(|v| v.into_iter().map(EOutspend::into_spend).collect())
        .map_err(|e| e.to_string())
}

// ---- Esplora JSON shapes ---------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub(crate) struct EStatus {
    confirmed: bool,
    block_height: Option<u64>,
    block_hash: Option<String>,
    block_time: Option<u64>,
}

impl EStatus {
    fn block(&self) -> Option<BlockRef> {
        if !self.confirmed {
            return None;
        }
        Some(BlockRef {
            height: self.block_height?,
            hash: self.block_hash.clone()?,
            time: self.block_time?,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct EVout {
    scriptpubkey: String,
    scriptpubkey_type: String,
    scriptpubkey_address: Option<String>,
    value: u64,
}

impl EVout {
    fn script_type(&self) -> ScriptType {
        match self.scriptpubkey_type.as_str() {
            "p2pk" => ScriptType::P2pk,
            "p2pkh" => ScriptType::P2pkh,
            "p2sh" => ScriptType::P2sh,
            "v0_p2wpkh" => ScriptType::P2wpkh,
            "v0_p2wsh" => ScriptType::P2wsh,
            "v1_p2tr" => ScriptType::P2tr,
            "multisig" => ScriptType::Multisig,
            "op_return" => ScriptType::OpReturn,
            other => ScriptType::Other(other.to_string()),
        }
    }

    fn address(&self) -> Option<Address> {
        let raw = self.scriptpubkey_address.as_deref()?;
        match Address::parse(Chain::Bitcoin, raw) {
            Ok(a) => Some(a),
            Err(e) => {
                tracing::warn!(error = %crate::redact_ids(&e.to_string()), "unparseable output address");
                None
            }
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct EVin {
    txid: String,
    vout: u32,
    prevout: Option<EVout>,
    is_coinbase: bool,
    sequence: u32,
    #[serde(default)]
    inner_witnessscript_asm: Option<String>,
    #[serde(default)]
    scriptsig: String,
    #[serde(default)]
    witness: Vec<String>,
}

/// The pieces of data a script pushes (hex); what is no push is passed over.
fn pushes(script: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < script.len() {
        let (skip, len) = match script[at] {
            n @ 1..=75 => (1, usize::from(n)),
            0x4c if at + 1 < script.len() => (2, usize::from(script[at + 1])),
            0x4d if at + 2 < script.len() => (
                3,
                usize::from(u16::from_le_bytes([script[at + 1], script[at + 2]])),
            ),
            _ => (1, 0),
        };
        let start = at + skip;
        let end = (start + len).min(script.len());
        if len > 0 {
            out.push(&script[start..end]);
        }
        at = end;
    }
    out
}

/// A signature of the older kind: 0x30, its length, 0x02, …, and the byte that says what it
/// covers.
fn is_der(s: &[u8]) -> bool {
    (9..=73).contains(&s.len()) && s[0] == 0x30 && usize::from(s[1]) == s.len() - 3 && s[2] == 0x02
}

/// A public key in hex, where these bytes are one: 33 bytes, or the older 65.
fn public_key(bytes: &[u8]) -> Option<String> {
    matches!(
        (bytes.len(), bytes.first()),
        (33, Some(2 | 3)) | (65, Some(4))
    )
    .then(|| hex::encode(bytes))
}

/// The keys of a shared-signature script, `m` of whose `n` keys must sign; `None` for any
/// other script.
fn shared_keys(script: &[u8]) -> Option<ShownKeys> {
    const CHECK_MULTISIG: u8 = 0xae;
    let number = |op: u8| matches!(op, 0x51..=0x60).then(|| usize::from(op - 0x50));
    let [m, keys @ .., n, CHECK_MULTISIG] = script else {
        return None;
    };
    let mut rest = keys;
    let mut found = Vec::new();
    while let Some((&len, after)) = rest.split_first() {
        let key = after.get(..usize::from(len))?;
        found.push(public_key(key)?);
        rest = &after[key.len()..];
    }
    let needs = number(*m)?;
    (number(*n)? == found.len() && needs <= found.len()).then_some(ShownKeys { needs, keys: found })
}

impl EVin {
    /// The public keys the spend shows of the address it empties (`TxInput::keys`): what the
    /// address's own script asks for lies last among the pieces the spend gives.
    fn keys(&self) -> ShownKeys {
        let sig = hex::decode(&self.scriptsig).unwrap_or_default();
        let given = pushes(&sig).last().copied().unwrap_or_default();
        let witness = || -> Option<ShownKeys> {
            let [_signature, key] = self.witness.as_slice() else {
                return None;
            };
            public_key(&hex::decode(key).ok()?).map(ShownKeys::one)
        };
        let kind = self.prevout.as_ref().map(|p| p.scriptpubkey_type.as_str());
        match (kind, given) {
            (Some("p2pkh"), key) => public_key(key).map(ShownKeys::one),
            (Some("v0_p2wpkh"), _) => witness(),
            // A single-key address of the newer kind inside a P2SH one.
            (Some("p2sh"), [0x00, 0x14, hash @ ..]) if hash.len() == 20 => witness(),
            (Some("p2sh"), script) => shared_keys(script),
            _ => None,
        }
        .unwrap_or_default()
    }

    /// What kind its first signature is.
    fn signature(&self) -> SignatureKind {
        let script = hex::decode(&self.scriptsig).unwrap_or_default();
        let witness = self.witness.iter().filter_map(|w| hex::decode(w).ok());
        let mut all = pushes(&script)
            .into_iter()
            .map(<[u8]>::to_vec)
            .chain(witness);
        match all.find(|s| is_der(s)) {
            Some(s) if s[3] == 33 => SignatureKind::DerLong,
            Some(_) => SignatureKind::Der,
            None => SignatureKind::Other,
        }
    }

    /// Whether a signature of this input leaves the other inputs open: the last byte of a
    /// signature says what it covers, and its highest bit is `SIGHASH_ANYONECANPAY`.
    fn signed_alone(&self) -> bool {
        const ANYONE_CAN_PAY: u8 = 0x80;
        let sig = hex::decode(&self.scriptsig).unwrap_or_default();
        let mut witness: Vec<Vec<u8>> = self
            .witness
            .iter()
            .map(|w| hex::decode(w).unwrap_or_default())
            .collect();
        let taproot = self
            .prevout
            .as_ref()
            .is_some_and(|p| p.scriptpubkey_type == "v1_p2tr");
        if taproot {
            // Not signatures: the annex, and with a script the script and its control block.
            if witness.len() > 1 && witness.last().is_some_and(|w| w.first() == Some(&0x50)) {
                witness.pop();
            }
            if witness.len() > 1 {
                witness.truncate(witness.len() - 2);
            }
        }
        let covers = |s: &[u8]| s.last().is_some_and(|b| b & ANYONE_CAN_PAY != 0);
        pushes(&sig).into_iter().any(|s| is_der(s) && covers(s))
            || witness
                .iter()
                .any(|s| (if taproot { s.len() == 65 } else { is_der(s) }) && covers(s))
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct ETx {
    txid: String,
    version: u32,
    locktime: u32,
    vin: Vec<EVin>,
    vout: Vec<EVout>,
    weight: u32,
    fee: u64,
    status: EStatus,
}

impl ETx {
    pub(crate) fn into_tx(self) -> std::result::Result<UtxoTx, String> {
        let txid = normalize_txid(&self.txid).map_err(|e| e.to_string())?;
        let inputs = self
            .vin
            .into_iter()
            .map(|i| {
                if i.is_coinbase {
                    return Ok(TxInput {
                        prev_txid: None,
                        prev_vout: i.vout,
                        address: None,
                        value: 0,
                        script_type: None,
                        is_coinbase: true,
                        sequence: i.sequence,
                        witness_script: None,
                        signed_alone: None,
                        signature: None,
                        keys: None,
                    });
                }
                let signed_alone = Some(i.signed_alone());
                let signature = Some(i.signature());
                let keys = Some(i.keys());
                let prev = i
                    .prevout
                    .ok_or_else(|| format!("input {}:{} has no prevout", i.txid, i.vout))?;
                Ok(TxInput {
                    prev_txid: Some(i.txid),
                    prev_vout: i.vout,
                    address: prev.address(),
                    value: prev.value,
                    script_type: Some(prev.script_type()),
                    is_coinbase: false,
                    sequence: i.sequence,
                    witness_script: i.inner_witnessscript_asm,
                    signed_alone,
                    signature,
                    keys,
                })
            })
            .collect::<std::result::Result<Vec<_>, String>>()?;
        let outputs = self
            .vout
            .into_iter()
            .enumerate()
            .map(|(n, o)| TxOutput {
                index: n as u32,
                address: o.address(),
                value: o.value,
                script_type: o.script_type(),
                script_pubkey: o.scriptpubkey,
            })
            .collect();
        let tx = UtxoTx {
            chain: Chain::Bitcoin,
            txid,
            block: self.status.block(),
            version: self.version,
            locktime: self.locktime,
            inputs,
            outputs,
            fee: self.fee,
            vsize: self.weight.div_ceil(4),
        };
        let coins = tx.inputs.iter().map(|i| i.value);
        let mut coins = coins.chain(tx.outputs.iter().map(|o| o.value));
        if let Some(v) = coins.find(|v| *v > MAX_SATS) {
            return Err(format!("{}: {v} satoshis are more than exist", tx.txid));
        }
        Ok(tx)
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct EOutspend {
    spent: bool,
    txid: Option<String>,
    vin: Option<u32>,
    status: Option<EStatus>,
}

impl EOutspend {
    fn into_spend(self) -> OutputSpend {
        OutputSpend {
            spent: self.spent,
            spending_txid: self.txid,
            spending_vin: self.vin,
            block: self.status.as_ref().and_then(EStatus::block),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct EStats {
    funded_txo_count: u64,
    funded_txo_sum: u64,
    spent_txo_count: u64,
    spent_txo_sum: u64,
    tx_count: u64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct EAddress {
    chain_stats: EStats,
    mempool_stats: EStats,
}

impl EAddress {
    fn into_summary(self, address: Address) -> AddressSummary {
        let c = self.chain_stats;
        let m = self.mempool_stats;
        AddressSummary {
            address,
            tx_count: c.tx_count,
            received_outputs: c.funded_txo_count,
            received: c.funded_txo_sum as u128,
            spent_outputs: c.spent_txo_count,
            spent: c.spent_txo_sum as u128,
            unconfirmed_tx_count: m.tx_count,
            unconfirmed_delta: m.funded_txo_sum as i128 - m.spent_txo_sum as i128,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/tests/fixtures/esplora/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    fn parse_tx(name: &str) -> UtxoTx {
        serde_json::from_str::<ETx>(&fixture(name))
            .unwrap()
            .into_tx()
            .unwrap()
    }

    #[test]
    fn an_output_of_more_bitcoin_than_exist_is_refused() {
        let with = |sats: u64| {
            let mut v: serde_json::Value =
                serde_json::from_str(&fixture("tx_p2pk_block170.json")).unwrap();
            v["vout"][0]["value"] = sats.into();
            parse_tx_json(&v.to_string())
        };
        assert_eq!(with(MAX_SATS).unwrap().outputs[0].value, MAX_SATS);
        let why = with(MAX_SATS + 1).unwrap_err();
        assert!(why.contains("more than exist"), "{why}");
        // Values that would run over when added up, as a damaged answer may hold them.
        assert!(with(u64::MAX).is_err());
    }

    /// Real payments out of shared-signature addresses, their script in the signature's place
    /// (P2SH) and in the witness (P2WSH): how many must sign, and every key.
    #[test]
    fn the_keys_of_a_shared_signature_address_are_read_where_its_script_stands() {
        for (name, inputs, needs, of) in [
            ("tx_shared_bitmex_36ab6548.json", 1, 3, 4),
            ("tx_shared_bitmex_2d07777e.json", 8, 3, 4),
            ("tx_shared_bitx_4cc9fd26.json", 1, 2, 3),
            ("tx_shared_roobet_d1d27402.json", 31, 2, 2),
            ("tx_shared_bitflyer_033bbbe2.json", 28, 2, 3),
        ] {
            let t = parse_tx(name);
            assert_eq!(t.inputs.len(), inputs, "{name}");
            for i in &t.inputs {
                let k = i.shown_keys().unwrap_or_else(|| panic!("{name}: no keys"));
                assert_eq!((k.needs, k.keys.len()), (needs, of), "{name}");
                // Kept once: a script the program keeps as it is needs no second copy.
                let stored = i.keys.as_ref().expect("known");
                assert_eq!(stored.keys.is_empty(), i.witness_script.is_some(), "{name}");
            }
        }
        let k = parse_tx("tx_shared_bitmex_36ab6548.json").inputs[0].shown_keys();
        assert!(k.unwrap().keys[0].starts_with("04220936c3245597b1"));
    }

    #[test]
    fn an_input_that_shows_no_key_says_so_and_a_coinbase_nothing() {
        // A spend of a plain public key, and one of a taproot address.
        for name in ["tx_p2pk_block170.json", "tx_segwit_taproot.json"] {
            let t = parse_tx(name);
            for i in t
                .inputs
                .iter()
                .filter(|i| matches!(i.script_type, Some(ScriptType::P2pk | ScriptType::P2tr)))
            {
                assert_eq!(i.keys, Some(ShownKeys::default()), "{name}");
                assert_eq!(i.shown_keys(), None);
            }
        }
        let t = parse_tx("tx_coinbase_block1.json");
        assert_eq!(t.inputs[0].keys, None);
    }

    #[test]
    fn a_signature_that_leaves_the_other_inputs_open_is_told() {
        // Two marketplace sales: the seller's input is signed for its own part only (0x83).
        let alone = |name: &str| -> Vec<Option<bool>> {
            let tx = parse_tx(name);
            tx.inputs.iter().map(|i| i.signed_alone).collect()
        };
        assert_eq!(alone("tx_sale_9a8eb67d.json"), [Some(false), Some(true)]);
        assert_eq!(alone("tx_sale_34302e3b.json"), [Some(true), Some(false)]);
        // Signatures of the oldest kind, in the script: ordinary ones.
        assert_eq!(
            alone("tx_two_party_c38aac99.json"),
            [Some(false), Some(false)]
        );
        assert_eq!(alone("tx_coinbase_block1.json"), [None]);
        // The first number of the second one's signature is a byte longer.
        let tx = parse_tx("tx_two_party_c38aac99.json");
        let kinds: Vec<_> = tx.inputs.iter().map(|i| i.signature).collect();
        assert_eq!(
            kinds,
            [Some(SignatureKind::Der), Some(SignatureKind::DerLong)]
        );
        // The same with the last byte of one changed.
        let text = fixture("tx_two_party_c38aac99.json");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let script = v["vin"][0]["scriptsig"].as_str().unwrap();
        let len = usize::from_str_radix(&script[..2], 16).unwrap();
        let mut open = script.to_string();
        open.replace_range(len * 2..len * 2 + 2, "81");
        let tx: ETx = serde_json::from_str(&text.replace(script, &open)).unwrap();
        assert_eq!(tx.into_tx().unwrap().inputs[0].signed_alone, Some(true));
    }

    #[test]
    fn a_taproot_script_and_its_control_block_are_no_signatures() {
        let input = |witness: Vec<String>| EVin {
            txid: String::new(),
            vout: 0,
            prevout: Some(EVout {
                scriptpubkey: String::new(),
                scriptpubkey_type: "v1_p2tr".into(),
                scriptpubkey_address: None,
                value: 0,
            }),
            is_coinbase: false,
            sequence: 0,
            inner_witnessscript_asm: None,
            scriptsig: String::new(),
            witness,
        };
        let (long, open) = ("11".repeat(65), format!("{}83", "11".repeat(64)));
        assert!(input(vec![open.clone()]).signed_alone());
        assert!(input(vec![open.clone(), "50aa".into()]).signed_alone());
        assert!(input(vec![open.clone(), "51".into(), long.clone()]).signed_alone());
        // The control block's last byte says nothing.
        assert!(!input(vec!["11".repeat(64), "51".into(), open]).signed_alone());
        assert!(!input(vec![long]).signed_alone());
    }

    #[test]
    fn first_bitcoin_payment_p2pk() {
        // Block 170: first person-to-person payment (to Hal Finney).
        let tx = parse_tx("tx_p2pk_block170.json");
        assert_eq!(
            tx.txid,
            "f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16"
        );
        assert_eq!(tx.block.as_ref().unwrap().height, 170);
        assert_eq!(tx.block.as_ref().unwrap().time, 1_231_731_025);
        assert_eq!(tx.inputs.len(), 1);
        assert_eq!(tx.total_in(), 5_000_000_000);
        assert_eq!(
            tx.outputs.iter().map(|o| o.value).collect::<Vec<_>>(),
            vec![1_000_000_000, 4_000_000_000]
        );
        // P2PK outputs have no address; the script identifies them.
        assert!(tx.outputs.iter().all(|o| o.address.is_none()));
        assert!(tx.outputs.iter().all(|o| o.script_type == ScriptType::P2pk));
        assert!(!tx.outputs[0].script_pubkey.is_empty());
        assert_eq!(tx.fee, 0);
        assert!(!tx.is_coinbase());
    }

    #[test]
    fn coinbase_input() {
        let tx = parse_tx("tx_coinbase_block1.json");
        assert!(tx.is_coinbase());
        assert_eq!(tx.inputs[0].prev_txid, None);
        assert_eq!(tx.total_out(), 5_000_000_000);
        assert_eq!(tx.block.unwrap().height, 1);
    }

    #[test]
    fn modern_segwit_and_taproot() {
        let tx = parse_tx("tx_segwit_taproot.json");
        assert_eq!(tx.inputs.len(), 2);
        assert_eq!(tx.outputs.len(), 2);
        assert_eq!(tx.outputs[0].script_type, ScriptType::P2tr);
        assert_eq!(tx.outputs[1].script_type, ScriptType::P2wpkh);
        assert!(tx.outputs.iter().all(|o| o.address.is_some()));
        assert!(tx.inputs.iter().all(|i| i.address.is_some()));
        // Value is conserved: inputs = outputs + fee.
        assert_eq!(tx.total_in(), tx.total_out() + tx.fee);
    }

    #[test]
    fn outspends_spent_and_unspent() {
        let raw: Vec<EOutspend> =
            serde_json::from_str(&fixture("outspends_segwit_taproot.json")).unwrap();
        let spends: Vec<OutputSpend> = raw.into_iter().map(EOutspend::into_spend).collect();
        assert_eq!(spends.len(), 2);
        assert!(spends[0].spent);
        assert_eq!(spends[0].spending_vin, Some(0));
        assert!(
            spends[0]
                .spending_txid
                .as_deref()
                .unwrap()
                .starts_with("67561eac")
        );
        assert!(spends[0].block.is_some());
        assert!(!spends[1].spent);
        assert_eq!(spends[1].spending_txid, None);
    }

    #[test]
    fn early_outspends() {
        let raw: Vec<EOutspend> =
            serde_json::from_str(&fixture("outspends_block170.json")).unwrap();
        let spends: Vec<OutputSpend> = raw.into_iter().map(EOutspend::into_spend).collect();
        // Hal's output was spent in block 92240; Satoshi's change in block 181.
        assert_eq!(spends[0].block.as_ref().unwrap().height, 92_240);
        assert_eq!(spends[1].block.as_ref().unwrap().height, 181);
    }

    #[test]
    fn address_stats() {
        let raw: EAddress = serde_json::from_str(&fixture("address_stats.json")).unwrap();
        let addr = Address::parse(Chain::Bitcoin, "12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S").unwrap();
        let s = raw.into_summary(addr);
        assert_eq!(s.tx_count, 134);
        assert_eq!(s.received, 44_411_447);
        assert_eq!(s.balance(), 44_411_447);
    }

    /// The saved answer's address with unconfirmed movements (its mempool figures set by
    /// hand): what is on its way out is taken from what is on its way in.
    #[test]
    fn unconfirmed_movements_are_received_less_spent() {
        let mut v: serde_json::Value =
            serde_json::from_str(&fixture("address_stats.json")).unwrap();
        v["mempool_stats"]["tx_count"] = 3.into();
        v["mempool_stats"]["funded_txo_sum"] = 700.into();
        v["mempool_stats"]["spent_txo_sum"] = 1_000.into();
        let raw: EAddress = serde_json::from_value(v).unwrap();
        let addr = Address::parse(Chain::Bitcoin, "12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S").unwrap();
        let s = raw.into_summary(addr);
        assert_eq!((s.unconfirmed_tx_count, s.unconfirmed_delta), (3, -300));
        assert_eq!(s.received, 44_411_447);
    }

    #[test]
    fn saved_documents_parse_by_the_public_functions() {
        let spends = parse_outspends_json(&fixture("outspends_block170.json")).unwrap();
        assert_eq!(spends.len(), 2);
        assert_eq!(spends[0].block.as_ref().unwrap().height, 92_240);
        assert!(parse_outspends_json("{}").is_err());
        let tx = parse_tx_json(&fixture("tx_p2pk_block170.json")).unwrap();
        assert_eq!(tx.block.unwrap().height, 170);
        assert!(parse_tx_json("[]").is_err());
    }

    #[test]
    fn address_txs_page() {
        let raw: Vec<ETx> = serde_json::from_str(&fixture("address_txs_page.json")).unwrap();
        let txs: Vec<UtxoTx> = raw.into_iter().map(|t| t.into_tx().unwrap()).collect();
        assert_eq!(txs.len(), 2);
        assert!(txs.iter().all(|t| t.block.is_some()));
    }

    /// A saved page of mempool.space: the counts are taken from it only where it holds an
    /// address's whole history.
    #[test]
    fn a_whole_history_page_gives_the_address_counts() {
        let raw: Vec<ETx> = serde_json::from_str(&fixture("address_txs_page.json")).unwrap();
        let txs: Vec<UtxoTx> = raw.into_iter().map(|t| t.into_tx().unwrap()).collect();
        let at = |a: &str| Address::parse(Chain::Bitcoin, a).unwrap();
        let paid = at("12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S");
        let s = whole_history_summary(&paid, &txs, PAGE).unwrap();
        assert_eq!((s.tx_count, s.unconfirmed_tx_count), (2, 0));
        assert_eq!((s.received_outputs, s.received), (2, 546 + 1_497));
        assert_eq!((s.spent_outputs, s.spent), (0, 0));

        // This one spent a coin whose arrival is not on the page: there is more to read.
        let spender = at("bc1quxcmegx57kq6uvy5nupslnwhua5l0m2t6gqz97");
        assert!(whole_history_summary(&spender, &txs[1..], PAGE).is_none());
        // Not a movement of the address, no movement at all, and a page that may be cut short.
        assert!(whole_history_summary(&spender, &txs[..1], PAGE).is_none());
        assert!(whole_history_summary(&paid, &[], PAGE).is_none());
        let long: Vec<UtxoTx> = std::iter::repeat_n(txs[1].clone(), PAGE).collect();
        assert!(whole_history_summary(&paid, &long, PAGE).is_none());
        assert!(whole_history_summary(&paid, &long[1..], PAGE).is_some());
        // Where the first page of a longer history holds more, this one is whole.
        assert!(whole_history_summary(&paid, &long, LONG_PAGE).is_some());
    }

    /// A listener on 127.0.0.1 that answers each request by its path with a saved answer of
    /// mempool.space (any other path: 404), and the adapter reading from it. The handle gives
    /// the paths asked, in order, once `requests` of them were answered.
    async fn served(
        name: &str,
        answers: &[(&str, &str)],
        requests: usize,
    ) -> (Esplora, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let answers: Vec<(String, String)> = answers
            .iter()
            .map(|(path, body)| (path.to_string(), body.to_string()))
            .collect();
        let h = tokio::spawn(async move {
            let mut asked = Vec::new();
            for _ in 0..requests {
                let (mut s, _) = l.accept().await.unwrap();
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap();
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = head.split(' ').nth(1).unwrap_or_default().to_string();
                let (status, body) = match answers.iter().find(|(p, _)| *p == path) {
                    Some((_, body)) => ("200 OK", body.as_str()),
                    None => ("404 Not Found", "Transaction not found"),
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(resp.as_bytes()).await.unwrap();
                asked.push(path);
            }
            asked
        });
        let http = HttpClient::new(crate::http::HttpConfig {
            min_interval: std::time::Duration::ZERO,
            initial_backoff: std::time::Duration::from_millis(10),
            direct: true,
            ..Default::default()
        })
        .unwrap();
        // A trailing slash on the base is dropped: no path is asked with two.
        let api = Esplora::new(name, format!("http://{addr}/api/"), http);
        (api, h)
    }

    /// The chain tip as mempool.space answered it (2026-12-20, `tip_height.txt`): the number in
    /// the answer, from the path the API documents; and the adapter's name is the one it was
    /// given, in its answers' errors too.
    #[tokio::test]
    async fn the_tip_height_is_the_number_the_host_answers() {
        let saved = fixture("tip_height.txt");
        let (api, h) = served("served.example", &[("/api/blocks/tip/height", &saved)], 1).await;
        assert_eq!(api.name(), "served.example");
        assert_eq!(api.tip_height().await.unwrap(), 980_941);
        assert_eq!(h.await.unwrap(), ["/api/blocks/tip/height"]);

        // The same answer with the line end some hosts add.
        let (api, _h) = served("t", &[("/api/blocks/tip/height", "980941\n")], 1).await;
        assert_eq!(api.tip_height().await.unwrap(), 980_941);

        // An answer that is no number is an error naming the source, never a height.
        // (Hand-made: an error page where the number should be.)
        let (api, _h) = served("served.example", &[("/api/blocks/tip/height", "<html>")], 1).await;
        match api.tip_height().await {
            Err(ProviderError::BadResponse {
                source_name,
                detail,
            }) => {
                assert_eq!(source_name, "served.example");
                assert!(
                    detail.contains("tip height not a number: <html>"),
                    "{detail}"
                );
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            Esplora::mempool_space(HttpClient::new(Default::default()).unwrap()).name(),
            "mempool.space"
        );
        assert_eq!(
            Esplora::blockstream(HttpClient::new(Default::default()).unwrap()).name(),
            "blockstream.info"
        );
    }

    /// Every reading asks the path the API documents and gives what the saved answer holds.
    #[tokio::test]
    async fn readings_come_from_the_documented_paths() {
        let txid = "f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16";
        let address = "12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S";
        let after = "a".repeat(64);
        let tx_path = format!("/api/tx/{txid}");
        let spends_path = format!("/api/tx/{txid}/outspends");
        let address_path = format!("/api/address/{address}");
        let first_page = format!("/api/address/{address}/txs/chain");
        let next_page = format!("/api/address/{address}/txs/chain/{after}");
        let (tx, spends, stats, page) = (
            fixture("tx_p2pk_block170.json"),
            fixture("outspends_block170.json"),
            fixture("address_stats.json"),
            fixture("address_txs_page.json"),
        );
        let (api, h) = served(
            "served.example",
            &[
                (&tx_path, &tx),
                (&spends_path, &spends),
                (&address_path, &stats),
                (&first_page, &page),
                (&next_page, "[]"),
            ],
            6,
        )
        .await;
        // A transaction id in capitals is asked in the form the API takes.
        let t = api.tx(&txid.to_ascii_uppercase()).await.unwrap();
        assert_eq!((t.txid.as_str(), t.block.unwrap().height), (txid, 170));
        let s = api.outspends(txid).await.unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].block.as_ref().unwrap().height, 92_240);
        let a = Address::parse(Chain::Bitcoin, address).unwrap();
        let summary = api.address_summary(&a).await.unwrap();
        assert_eq!((summary.tx_count, summary.received), (134, 44_411_447));
        assert_eq!(summary.address, a);
        assert_eq!(api.address_txs(&a, None).await.unwrap().len(), 2);
        // The next page is asked after the last transaction of the one before.
        assert!(api.address_txs(&a, Some(&after)).await.unwrap().is_empty());
        // What the host does not have is "not found", not an empty answer.
        let missing = api.tx(&"0".repeat(64)).await;
        assert!(
            matches!(missing, Err(ProviderError::NotFound(_))),
            "{missing:?}"
        );
        assert_eq!(
            h.await.unwrap(),
            [
                tx_path,
                spends_path,
                address_path,
                first_page,
                next_page,
                format!("/api/tx/{}", "0".repeat(64)),
            ]
        );
    }

    /// Live check against mempool.space. Run with `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "network"]
    async fn live_mempool_space() {
        let http = HttpClient::new(Default::default()).unwrap();
        let api = Esplora::mempool_space(http);
        assert!(api.tip_height().await.unwrap() > 900_000);
        let tx = api
            .tx("f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16")
            .await
            .unwrap();
        assert_eq!(tx.block.unwrap().height, 170);
        let spends = api.outspends(&tx.txid).await.unwrap();
        assert!(spends.iter().all(|s| s.spent));
        let missing = api.tx(&"0".repeat(64)).await;
        assert!(
            matches!(missing, Err(ProviderError::NotFound(_))),
            "{missing:?}"
        );
    }
}

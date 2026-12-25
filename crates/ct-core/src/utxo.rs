//! UTXO-model transactions (Bitcoin).

use serde::{Deserialize, Serialize};

use crate::address::Address;
use crate::amount::Amount;
use crate::chain::Chain;

/// Output script types. Used by change-detection heuristics (`docs/TRACING.md` §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptType {
    P2pk,
    P2pkh,
    P2sh,
    P2wpkh,
    P2wsh,
    P2tr,
    Multisig,
    OpReturn,
    Other(String),
}

impl ScriptType {
    /// Whether the output can hold spendable value at an address.
    pub fn is_spendable(&self) -> bool {
        !matches!(self, ScriptType::OpReturn)
    }
}

/// The first signature of an input, as a habit of the wallet that made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureKind {
    /// The older kind (DER), its first number in 32 bytes or less.
    Der,
    /// The same with a 33-byte first number: many wallets sign again until it is shorter.
    DerLong,
    /// Another kind (Schnorr), or none found.
    Other,
}

/// Where and when a transaction was confirmed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BlockRef {
    pub height: u64,
    pub hash: String,
    /// Unix seconds (block header time).
    pub time: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TxInput {
    /// Transaction that created the spent output; `None` for coinbase inputs.
    pub prev_txid: Option<String>,
    pub prev_vout: u32,
    /// Address of the spent output, if it has one (P2PK and bare multisig do not).
    pub address: Option<Address>,
    /// Satoshis.
    pub value: u64,
    pub script_type: Option<ScriptType>,
    pub is_coinbase: bool,
    pub sequence: u32,
    /// For a P2WSH (or P2SH-P2WSH) spend: the witness script, as assembly. Identifies e.g.
    /// 2-of-2 multisig (Lightning channels). `None` when not known (older cached data).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness_script: Option<String>,
    /// A signature of this input leaves the other inputs open (`SIGHASH_ANYONECANPAY`): its
    /// signer agreed to their own part, whoever adds the rest. `None` when not known (older
    /// cached or recorded data).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_alone: Option<bool>,
    /// What kind its first signature is. `None` when not known (a coinbase, older cached or
    /// recorded data).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<SignatureKind>,
    /// The public keys the spend shows of the address it empties: the one key of a single-key
    /// address, or those of a shared-signature script behind a plain P2SH address. Empty when
    /// it shows none here (taproot, another kind of script, a script kept in
    /// `witness_script`: [`TxInput::shown_keys`] reads both). `None` when not known (a
    /// coinbase, older cached or recorded data).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<ShownKeys>,
}

/// The public keys a Bitcoin spend shows, in hex and in the script's order, and how many of
/// them must sign.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownKeys {
    /// Signatures the address asks for; 0 when no key is shown.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub needs: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl ShownKeys {
    /// The key of a single-key address.
    pub fn one(key: String) -> Self {
        ShownKeys {
            needs: 1,
            keys: vec![key],
        }
    }

    /// The keys of a shared-signature script (`needs` of them must sign), from its assembly:
    /// the script must be that and nothing else. A script with a time lock or a second way to
    /// spend beside it is another kind.
    fn from_asm(asm: &str) -> Option<Self> {
        let ops: Vec<&str> = asm.split_ascii_whitespace().collect();
        let number = |op: &str| {
            op.strip_prefix("OP_PUSHNUM_")?
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=16).contains(n))
        };
        let [m, keys @ .., n, "OP_CHECKMULTISIG"] = ops.as_slice() else {
            return None;
        };
        let keys: Vec<String> = keys
            .chunks(2)
            .map(|c| match c {
                ["OP_PUSHBYTES_33", key] if key.len() == 66 => Some(key.to_string()),
                ["OP_PUSHBYTES_65", key] if key.len() == 130 => Some(key.to_string()),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let needs = number(m)?;
        (number(n)? == keys.len() && needs <= keys.len()).then_some(ShownKeys { needs, keys })
    }
}

impl TxInput {
    /// The public keys this spend shows: [`TxInput::keys`], or those of the shared-signature
    /// script in [`TxInput::witness_script`]. `None` when it shows none, or they are not known.
    pub fn shown_keys(&self) -> Option<ShownKeys> {
        match (&self.keys, &self.witness_script) {
            (Some(k), _) if !k.keys.is_empty() => Some(k.clone()),
            (_, Some(asm)) => ShownKeys::from_asm(asm),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TxOutput {
    pub index: u32,
    pub address: Option<Address>,
    /// Satoshis.
    pub value: u64,
    pub script_type: ScriptType,
    /// Hex script. Identifies outputs without an address (e.g. P2PK).
    pub script_pubkey: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UtxoTx {
    pub chain: Chain,
    pub txid: String,
    /// `None` while unconfirmed.
    pub block: Option<BlockRef>,
    pub version: u32,
    pub locktime: u32,
    pub inputs: Vec<TxInput>,
    pub outputs: Vec<TxOutput>,
    /// Satoshis.
    pub fee: u64,
    pub vsize: u32,
}

/// How a transaction was put together, and its block: what two payments are compared by
/// (TRACING.md §3.5). Apart from the block, all of it is in the transaction's own bytes: what its
/// inputs held is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TxHabits {
    /// `None` while unconfirmed.
    pub block: Option<BlockRef>,
    pub version: u32,
    pub locktime: u32,
    /// Of each input in order: its sequence number, and the kind of its first signature
    /// (`None` where the source did not say).
    pub inputs: Vec<(u32, Option<SignatureKind>)>,
}

impl From<&UtxoTx> for TxHabits {
    fn from(t: &UtxoTx) -> Self {
        TxHabits {
            block: t.block.clone(),
            version: t.version,
            locktime: t.locktime,
            inputs: t.inputs.iter().map(|i| (i.sequence, i.signature)).collect(),
        }
    }
}

/// More satoshis than can ever exist (21 million bitcoin): no output holds more.
pub const MAX_SATS: u64 = 2_100_000_000_000_000;

impl UtxoTx {
    pub fn is_coinbase(&self) -> bool {
        self.inputs.first().is_some_and(|i| i.is_coinbase)
    }

    pub fn total_in(&self) -> u64 {
        let values = self.inputs.iter().map(|i| i.value);
        values.fold(0, u64::saturating_add)
    }

    pub fn total_out(&self) -> u64 {
        let values = self.outputs.iter().map(|o| o.value);
        values.fold(0, u64::saturating_add)
    }

    /// Distinct input addresses, in order of first appearance.
    pub fn input_addresses(&self) -> Vec<&Address> {
        let mut seen = std::collections::HashSet::new();
        self.inputs
            .iter()
            .filter_map(|i| i.address.as_ref())
            .filter(|a| seen.insert(*a))
            .collect()
    }

    pub fn amount(&self, sats: u64) -> Amount {
        Amount::new(sats as u128, self.chain.native_decimals())
    }
}

/// Whether (and by which transaction) an output was spent. Drives forward tracing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputSpend {
    pub spent: bool,
    pub spending_txid: Option<String>,
    pub spending_vin: Option<u32>,
    pub block: Option<BlockRef>,
}

impl OutputSpend {
    /// The spend of output `txid:vout` that `by`, a confirmed transaction with it among its
    /// inputs, shows by itself; `None` when it shows none (ADR-0120).
    pub fn shown_by(by: &UtxoTx, txid: &str, vout: u32) -> Option<OutputSpend> {
        let block = by.block.clone()?;
        let vin = by
            .inputs
            .iter()
            .position(|i| i.prev_vout == vout && i.prev_txid.as_deref() == Some(txid))?;
        Some(OutputSpend {
            spent: true,
            spending_txid: Some(by.txid.clone()),
            spending_vin: Some(u32::try_from(vin).ok()?),
            block: Some(block),
        })
    }
}

/// Aggregate statistics for an address (confirmed chain only unless noted).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressSummary {
    pub address: Address,
    pub tx_count: u64,
    pub received_outputs: u64,
    /// Base units.
    pub received: u128,
    pub spent_outputs: u64,
    /// Base units.
    pub spent: u128,
    pub unconfirmed_tx_count: u64,
    /// Net change from unconfirmed transactions, base units.
    pub unconfirmed_delta: i128,
}

impl AddressSummary {
    /// Confirmed balance in base units.
    pub fn balance(&self) -> u128 {
        self.received.saturating_sub(self.spent)
    }
}

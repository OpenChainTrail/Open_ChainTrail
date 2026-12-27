//! Everything the app reads for one trace, kept so that the trace runs again with no request
//! (ADR-0154).
//!
//! A [`Tape`] stands where a data source stands. Each question the app asks is a key (the
//! chain, the call and what it was asked), each answer the source's as the readers give it, so
//! the notes said beside a trace run again too, not the trace alone. A question the tape does
//! not hold is answered with an error and counted ([`Tape::misses`]): a case that asks one is
//! read again, never judged.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use ct_core::{
    AccountSummary, AccountTx, Address, AddressSummary, Chain, FeePage, FreezeList, FreezeState,
    HistoryPage, OutputSpend, OwnerRight, SignedTx, TokenBalance, TxHabits, UtxoTx,
};
use ct_providers::bitcoin::AddressStart;
use ct_providers::{
    AccountProvider, BitcoinProvider, Moment, Payments, PaymentsAsked, Prices, ProviderError,
    Result, TransfersPast, TxsBetween,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// An answer that is an error the source gives again whenever it is asked.
const REFUSED: &str = "$refused";
/// An answer kept as its JSON text, because it holds a number past what a [`Value`] can.
const TEXT: &str = "$text";
/// A transaction kept once in [`Kept::txs`], named by its key there.
const TX: &str = "$tx";

/// What a tape holds, as it is saved.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub answers: BTreeMap<String, Value>,
    /// Bitcoin transactions, each once however many answers hold it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub txs: BTreeMap<String, Value>,
}

impl Kept {
    /// Takes `v` apart: a Bitcoin transaction in it goes to `txs`, its key in its place.
    fn fold(&mut self, v: Value) -> Value {
        match v {
            Value::Array(a) => Value::Array(a.into_iter().map(|x| self.fold(x)).collect()),
            Value::Object(o) if o.contains_key("txid") && o.contains_key("inputs") => {
                let id = o["txid"].as_str().unwrap_or_default().to_string();
                let whole = Value::Object(o);
                // The same transaction can read differently (confirmed since): a second form
                // gets a key of its own.
                let key = (0..)
                    .map(|n| match n {
                        0 => id.clone(),
                        n => format!("{id}#{n}"),
                    })
                    .find(|k| self.txs.get(k).is_none_or(|t| *t == whole))
                    .expect("a free key");
                self.txs.insert(key.clone(), whole);
                serde_json::json!({ TX: key })
            }
            Value::Object(o) => {
                Value::Object(o.into_iter().map(|(k, x)| (k, self.fold(x))).collect())
            }
            v => v,
        }
    }

    fn unfold(&self, v: &Value) -> Value {
        match v {
            Value::Array(a) => Value::Array(a.iter().map(|x| self.unfold(x)).collect()),
            Value::Object(o) => match o.get(TX).and_then(Value::as_str) {
                Some(key) => self.txs.get(key).cloned().unwrap_or(Value::Null),
                None => Value::Object(o.iter().map(|(k, x)| (k.clone(), self.unfold(x))).collect()),
            },
            v => v.clone(),
        }
    }
}

#[derive(Default)]
struct State {
    kept: Kept,
    /// Keys asked since the tape was put in.
    asked: BTreeSet<String>,
    /// Keys asked that it does not hold, with why.
    misses: BTreeMap<String, String>,
}

/// A tape that several sources write to and read from; the one of the next case is put in with
/// [`Tape::put`].
#[derive(Clone, Default)]
pub struct Tape(Arc<Mutex<State>>);

impl Tape {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Puts `kept` in and forgets what was asked before.
    pub fn put(&self, kept: Kept) {
        *self.state() = State {
            kept,
            ..State::default()
        };
    }

    /// What was asked that the tape does not hold, with the reason.
    pub fn misses(&self) -> BTreeMap<String, String> {
        self.state().misses.clone()
    }

    /// The tape with only the answers asked for since it was put in.
    #[allow(dead_code)] // the builder's
    pub fn used(&self) -> Kept {
        let s = self.state();
        let mut out = Kept::default();
        for key in &s.asked {
            if let Some(v) = s.kept.answers.get(key) {
                let whole = s.kept.unfold(v);
                let v = out.fold(whole);
                out.answers.insert(key.clone(), v);
            }
        }
        out
    }

    /// The answer kept under `key`; else `live`'s, which is kept.
    async fn answer<T: Serialize + DeserializeOwned>(
        &self,
        key: String,
        live: Option<impl Future<Output = Result<T>>>,
    ) -> Result<T> {
        let held = {
            let mut s = self.state();
            s.asked.insert(key.clone());
            s.kept.answers.get(&key).map(|v| s.kept.unfold(v))
        };
        if let Some(v) = held {
            return read(&key, v);
        }
        let Some(live) = live else {
            let why = "not in the tape";
            self.state().misses.insert(key.clone(), why.into());
            return Err(ProviderError::NotHeld {
                source_name: "the tape".into(),
                detail: format!("{key} is {why}"),
            });
        };
        let answer = live.await;
        let mut s = self.state();
        let v = match &answer {
            Ok(v) => Some(
                serde_json::to_value(v).unwrap_or_else(|_| serde_json::json!({ TEXT: arg(v) })),
            ),
            Err(e) => refusal(e),
        };
        match v {
            Some(v) => {
                let v = s.kept.fold(v);
                s.kept.answers.insert(key, v);
            }
            None => {
                let why = answer.as_ref().err().map(ToString::to_string);
                s.misses.insert(key, why.unwrap_or_default());
            }
        }
        answer
    }
}

/// An error that is the source's answer (it would give it again), as it is kept; `None` for one
/// that is not (no connection, too many requests).
fn refusal(e: &ProviderError) -> Option<Value> {
    let (kind, text) = match e {
        ProviderError::NotFound(t) => ("not_found", t.clone()),
        ProviderError::Unsupported(t) => ("unsupported", t.clone()),
        ProviderError::NotHeld { detail, .. } => ("not_held", detail.clone()),
        ProviderError::InvalidInput(t) => ("invalid", t.clone()),
        _ => return None,
    };
    Some(serde_json::json!({ REFUSED: kind, "text": text }))
}

fn read<T: DeserializeOwned>(key: &str, v: Value) -> Result<T> {
    if let Some(kind) = v.get(REFUSED).and_then(Value::as_str) {
        let text = v["text"].as_str().unwrap_or_default().to_string();
        return Err(match kind {
            "not_found" => ProviderError::NotFound(text),
            "unsupported" => ProviderError::Unsupported(text),
            "invalid" => ProviderError::InvalidInput(text),
            _ => ProviderError::NotHeld {
                source_name: "the source".into(),
                detail: text,
            },
        });
    }
    let answer = match v.get(TEXT).and_then(Value::as_str) {
        Some(text) => serde_json::from_str(text),
        None => serde_json::from_value(v),
    };
    Ok(answer.unwrap_or_else(|e| panic!("{key} on the tape: {e}")))
}

fn arg(v: &impl Serialize) -> String {
    serde_json::to_string(v).expect("a question as JSON")
}

/// Bitcoin's source: the tape, with the live one behind it while a case is read.
pub struct TapedBitcoin {
    pub tape: Tape,
    pub live: Option<Arc<dyn BitcoinProvider>>,
}

/// `self.live.call(args)` under the tape, by a key of the call's name and its arguments.
macro_rules! taped {
    ($self:ident, $chain:expr, $call:ident ( $($a:expr),* )) => {{
        #[allow(unused_mut)]
        let mut key = format!("{} {}", $chain, stringify!($call));
        $( key.push(' '); key.push_str(&arg(&$a)); )*
        $self
            .tape
            .answer(key, $self.live.as_ref().map(|p| p.$call($($a),*)))
            .await
    }};
}

#[async_trait]
impl BitcoinProvider for TapedBitcoin {
    fn name(&self) -> &str {
        "the tape"
    }
    async fn tip_height(&self) -> Result<u64> {
        taped!(self, "bitcoin", tip_height())
    }
    async fn address_summary(&self, address: &Address) -> Result<AddressSummary> {
        taped!(self, "bitcoin", address_summary(address))
    }
    async fn address_activity(&self, address: &Address) -> Result<AddressSummary> {
        taped!(self, "bitcoin", address_activity(address))
    }
    async fn address_start(&self, address: &Address) -> Result<AddressStart> {
        taped!(self, "bitcoin", address_start(address))
    }
    async fn address_txs(&self, address: &Address, after: Option<&str>) -> Result<Vec<UtxoTx>> {
        taped!(self, "bitcoin", address_txs(address, after))
    }
    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        taped!(self, "bitcoin", address_txs_between(address, from, to))
    }
    async fn address_uses(&self, address: &Address) -> Result<Vec<(String, u64)>> {
        taped!(self, "bitcoin", address_uses(address))
    }
    async fn tx(&self, txid: &str) -> Result<UtxoTx> {
        taped!(self, "bitcoin", tx(txid))
    }
    async fn habits(&self, txid: &str) -> Result<TxHabits> {
        taped!(self, "bitcoin", habits(txid))
    }
    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>> {
        taped!(self, "bitcoin", outspends(txid))
    }
}

/// An account chain's source, as [`TapedBitcoin`].
pub struct TapedAccount {
    pub chain: Chain,
    pub tape: Tape,
    pub live: Option<Arc<dyn AccountProvider>>,
}

#[async_trait]
impl AccountProvider for TapedAccount {
    fn name(&self) -> &str {
        "the tape"
    }
    fn chain(&self) -> Chain {
        self.chain
    }
    async fn tip_height(&self) -> Result<u64> {
        taped!(self, self.chain, tip_height())
    }
    async fn account(&self, address: &Address) -> Result<AccountSummary> {
        taped!(self, self.chain, account(address))
    }
    async fn account_sourced(&self, address: &Address) -> Result<(AccountSummary, String)> {
        taped!(self, self.chain, account_sourced(address))
    }
    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        taped!(self, self.chain, history(address, token, cursor))
    }
    async fn tx(&self, hash: &str) -> Result<AccountTx> {
        taped!(self, self.chain, tx(hash))
    }
    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String)> {
        taped!(self, self.chain, tx_sourced(hash))
    }
    async fn recent(&self, address: &Address, cursor: Option<&str>) -> Result<HistoryPage> {
        taped!(self, self.chain, recent(address, cursor))
    }
    async fn token_balances(&self, address: &Address) -> Result<Vec<TokenBalance>> {
        taped!(self, self.chain, token_balances(address))
    }
    async fn signed_by(&self, address: &Address) -> Result<Vec<SignedTx>> {
        taped!(self, self.chain, signed_by(address))
    }
    async fn fee_page(&self, address: &Address) -> Result<FeePage> {
        taped!(self, self.chain, fee_page(address))
    }
    async fn owner_right(&self, address: &Address) -> Result<Option<OwnerRight>> {
        taped!(self, self.chain, owner_right(address))
    }
    async fn own_signature(&self, address: &Address) -> Result<Option<String>> {
        taped!(self, self.chain, own_signature(address))
    }
    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128> {
        // A balance can be past what a JSON number holds here: kept as text.
        let key = format!("{} balance_at {} {block}", self.chain, arg(address));
        let live = self.live.as_ref().map(|p| async move {
            let b = p.balance_at(address, block).await?;
            Ok(b.to_string())
        });
        let text: String = self.tape.answer(key, live).await?;
        Ok(text.parse().expect("a balance on the tape"))
    }
    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>> {
        // Without a moment the key is the one of the tapes made before it could be given.
        let mut key = format!(
            "{} transfers_past {} {} {n}",
            self.chain,
            arg(address),
            arg(token)
        );
        if let Some(m) = &before {
            write!(key, " before {} {}", m.block_height, m.time).expect("a string takes it");
        }
        let live = self
            .live
            .as_ref()
            .map(|p| p.transfers_past(address, token, n, before));
        self.tape.answer(key, live).await
    }
    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
        taped!(self, self.chain, payments_between(asked))
    }
    async fn prices_at(&self, time: u64) -> Result<Prices> {
        taped!(self, self.chain, prices_at(time))
    }
    async fn freeze_state(&self, list: &FreezeList, holder: &Address) -> Result<FreezeState> {
        let key = format!(
            "{} freeze_state {} {}",
            self.chain,
            list.issuer,
            arg(holder)
        );
        let live = self.live.as_ref().map(|p| p.freeze_state(list, holder));
        self.tape.answer(key, live).await
    }
}

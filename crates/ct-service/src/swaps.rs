//! Where a forward trace paid into a service that swaps coins across chains, what the service
//! paid out for that payment, and on which chain. Two services keep a public record that says
//! so: THORChain, below (ADR-0104, TRACING.md §4.8), and NEAR Intents, in [`intents`] (ADR-0125,
//! §4.9). Of a third, Bridgers, the payments themselves say it: on Bitcoin in both directions, on
//! Tron the payments in, in [`bridgers`] (ADR-0147, ADR-0177, §4.12). Of a fourth, Relay, both payments
//! carry one number, in [`relay`] (ADR-0180, §4.14). Where no record can be read, what the payer's own
//! address got on another chain may show it, as an inference, in [`own_address`] (ADR-0184, §4.15).
//!
//! Three kinds of knowledge, kept apart in the view:
//! - the network's own record of the payment (one request to a THORChain node): a statement
//!   by the network, said as its record;
//! - the paying transaction on the other chain, read by this app's own reader of that chain:
//!   a fact of that chain (who was paid, how much, when);
//! - on Bitcoin, the note the paying transaction carries, which names the payment it answers:
//!   a fact too.
//!
//! The note is said beside the trace: no lead, no amount and no end changes. The trail goes on
//! as a trace of its own from the paying transaction. What is read here is not among the facts
//! the result rests on, so it is not kept in the trace's record; "Verify facts" checks the
//! paying transaction when the trace that starts from it is checked.

use std::collections::BTreeMap;

use ct_core::{
    Address, Asset, Chain, SwapOut, SwapRecord, THOR_DECIMALS, UtxoTx, is_swap_memo, memo_answer,
    op_return_text, swap_asset, swap_chain, swap_chain_name,
};
use ct_labels::LabelIndex;
use ct_providers::{
    AccountProvider, BitcoinProvider, NearLedger, ProviderError, SavedSwaps, ThorNode,
};
use ct_trace::account::allocate::mul_div;
use ct_trace::account::{AccountFlow, AccountTraceReport};
use ct_trace::{Direction, TraceReport};
use futures_util::future::join;

use crate::error::short_reason;
use crate::views::{AssetView, SwapOutView, SwapSeen, SwapStatus, SwapView};

mod bridgers;
mod intents;
pub(crate) mod own_address;
mod relay;
pub(crate) use relay::links as relay_links;

/// The name the label data gives the network's vaults and routers.
const THORCHAIN: &str = "THORChain";
/// Payments into one service asked about for one trace, at most (the largest first): each is a
/// request or more to its record and to the other chain.
const MAX_SWAP_READS: usize = 4;

/// The services' own public records.
pub(crate) struct Records {
    pub thor: ThorNode,
    pub near: NearLedger,
    /// SideShift's list, for `payout_match` (ADR-0143).
    pub saved: SavedSwaps,
    /// The chains read only for what a payer's own address got there (ADR-0184).
    pub further: Vec<own_address::further::Further>,
}

/// The readers a swap note needs: the services' records, and this app's readers of the chains
/// they pay out on.
pub(crate) struct Readers<'a> {
    pub thor: &'a ThorNode,
    pub near: &'a NearLedger,
    pub bitcoin: &'a dyn BitcoinProvider,
    pub accounts: &'a [Box<dyn AccountProvider>],
    pub further: &'a [own_address::further::Further],
}

/// A payment into the network found in a trace.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Deposit {
    pub tx: String,
    pub address: Address,
    pub asset: Asset,
    /// The whole payment and the traced part of it, base units of `asset`.
    pub whole: u128,
    pub traced: u128,
    pub leads: Vec<u32>,
    /// The address is labelled as the network's: a payment there without a record is said.
    /// Otherwise only the payment's own memo led here, and without a record nothing is said.
    pub labelled: bool,
}

fn is_thorchain(labels: &LabelIndex, address: &Address) -> bool {
    labels.all(address).iter().any(|l| l.entity == THORCHAIN)
}

fn largest_first(mut found: Vec<Deposit>) -> Vec<Deposit> {
    found.sort_by(|a, b| b.traced.cmp(&a.traced).then_with(|| a.tx.cmp(&b.tx)));
    found.truncate(MAX_SWAP_READS);
    found
}

/// The first text an `OP_RETURN` output of the transaction holds.
fn memo_of(tx: &UtxoTx) -> Option<String> {
    tx.outputs
        .iter()
        .find_map(|o| op_return_text(&o.script_pubkey))
}

/// The notes of a finished Bitcoin trace, `now` in unix time: the two services with a record at
/// once, whose records are kept by different hosts.
pub(crate) async fn of_bitcoin(
    readers: &Readers<'_>,
    labels: &LabelIndex,
    report: &TraceReport,
    txs: &BTreeMap<String, UtxoTx>,
    now: u64,
) -> Vec<SwapView> {
    let thor = notes(readers, bitcoin_deposits(labels, report, txs));
    let near = intents::bitcoin_payments(labels, report, txs, now);
    let (mut all, more) = join(thor, intents::notes(readers, near)).await;
    all.extend(more);
    // After them: it asks the readers of the same chains.
    all.extend(bridgers::notes(readers, bridgers::payments(report, txs), now).await);
    all
}

/// As [`of_bitcoin`] for an account trace.
pub(crate) async fn of_account(
    readers: &Readers<'_>,
    labels: &LabelIndex,
    report: &AccountTraceReport,
    now: u64,
) -> Vec<SwapView> {
    let thor = notes(readers, account_deposits(labels, report));
    let near = intents::account_payments(labels, report);
    let (mut all, more) = join(thor, intents::notes(readers, near)).await;
    all.extend(more);
    // After them: it asks the readers of the same chains.
    all.extend(bridgers::order_notes(readers, bridgers::account_payments(report), now).await);
    all.extend(relay::notes(readers, relay::payments(report), now).await);
    // Last: only for the ends nothing above leads on from.
    let endings = own_address::endings(report, &all);
    all.extend(own_address::notes(readers, endings).await);
    all
}

/// The payments of a forward Bitcoin trace that may be payments into the network: a traced
/// transfer to an address a lead is at, where the address is labelled as the network's or
/// the transaction carries a swap memo.
fn bitcoin_deposits(
    labels: &LabelIndex,
    report: &TraceReport,
    txs: &BTreeMap<String, UtxoTx>,
) -> Vec<Deposit> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let mut found: Vec<Deposit> = Vec::new();
    for f in &report.flows {
        let Some(to) = &f.to else { continue };
        let leads: Vec<u32> = report
            .leads
            .iter()
            .enumerate()
            .filter(|(_, l)| l.address.as_ref() == Some(to))
            .map(|(i, _)| i as u32)
            .collect();
        if leads.is_empty() {
            continue;
        }
        if let Some(d) = found
            .iter_mut()
            .find(|d| d.tx == f.txid && &d.address == to)
        {
            d.traced = d.traced.saturating_add(u128::from(f.amount));
            continue;
        }
        let Some(tx) = txs.get(&f.txid) else { continue };
        let labelled = is_thorchain(labels, to);
        if !labelled && !memo_of(tx).is_some_and(|m| is_swap_memo(&m)) {
            continue;
        }
        let whole: u128 = tx
            .outputs
            .iter()
            .filter(|o| o.address.as_ref() == Some(to))
            .map(|o| u128::from(o.value))
            .sum();
        found.push(Deposit {
            tx: f.txid.clone(),
            address: to.clone(),
            asset: Asset::native(Chain::Bitcoin),
            whole,
            traced: u128::from(f.amount),
            leads,
            labelled,
        });
    }
    for d in &mut found {
        d.traced = d.traced.min(d.whole);
    }
    largest_first(found)
}

/// The payments of a forward Ethereum, Base or Tron trace into an address labelled as the
/// network's (a router contract or a vault).
fn account_deposits(labels: &LabelIndex, report: &AccountTraceReport) -> Vec<Deposit> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let mut found: Vec<Deposit> = Vec::new();
    let mut transfers: Vec<(usize, Transfer)> = Vec::new();
    for f in &report.flows {
        let leads: Vec<u32> = report
            .leads
            .iter()
            .enumerate()
            .filter(|(_, l)| l.address.as_ref() == Some(&f.to) && l.asset == f.asset)
            .map(|(i, _)| i as u32)
            .collect();
        if leads.is_empty() || !is_thorchain(labels, &f.to) {
            continue;
        }
        // One payment of one coin per transaction is what the network records; a transaction
        // with two traced transfers into it is left to the record to refuse.
        if let Some(i) = found
            .iter()
            .position(|d| d.tx == f.tx_hash && d.address == f.to && d.asset == f.asset)
        {
            let d = &mut found[i];
            d.traced = d.traced.saturating_add(f.amount);
            let known = transfers.iter_mut().filter(|(n, _)| *n == i);
            if !known.map(|(_, t)| t).any(|t| t.takes(f)) {
                d.whole = d.whole.saturating_add(f.transfer_amount);
                transfers.push((i, Transfer::of(f)));
            }
            continue;
        }
        transfers.push((found.len(), Transfer::of(f)));
        found.push(Deposit {
            tx: f.tx_hash.clone(),
            address: f.to.clone(),
            asset: f.asset.clone(),
            whole: f.transfer_amount,
            traced: f.amount,
            leads,
            labelled: true,
        });
    }
    for d in &mut found {
        d.traced = d.traced.min(d.whole);
    }
    largest_first(found)
}

/// One transfer of a transaction as the trace followed it: the engine lists it once for each part that
/// reached its sender on another way, every time with the whole transfer's amount.
struct Transfer<'a> {
    from: &'a Address,
    whole: u128,
    traced: u128,
}

impl<'a> Transfer<'a> {
    fn of(f: &'a AccountFlow) -> Self {
        Transfer {
            from: &f.from,
            whole: f.transfer_amount,
            traced: f.amount,
        }
    }

    /// Whether `f` is another part of this same transfer (of the same transaction, coin and
    /// recipient), which is then added to it.
    fn takes(&mut self, f: &AccountFlow) -> bool {
        let traced = self.traced.saturating_add(f.amount);
        let same = *self.from == f.from && self.whole == f.transfer_amount && traced <= self.whole;
        if same {
            self.traced = traced;
        }
        same
    }
}

/// An amount of a coin with `decimals` in the network's units (a hundred-millionth),
/// rounded down as the network does.
fn in_thor_units(raw: u128, decimals: u8) -> u128 {
    let d = u32::from(decimals);
    let t = u32::from(THOR_DECIMALS);
    if d >= t {
        raw / 10u128.pow((d - t).min(30))
    } else {
        raw.saturating_mul(10u128.pow(t - d))
    }
}

/// Whether the record's coin is the asset: the same chain, and the same contract (the
/// record writes contracts in upper case) or none on both sides.
fn same_asset(recorded: &str, asset: &Asset) -> bool {
    let Some((chain, _, contract)) = swap_asset(recorded) else {
        return false;
    };
    if swap_chain(chain) != Some(asset.chain) {
        return false;
    }
    match (contract, &asset.contract) {
        (None, None) => true,
        (Some(c), Some(a)) => c.eq_ignore_ascii_case(a.as_str()),
        _ => false,
    }
}

/// Whether the record's recipient is this address: hex addresses whatever their case, any
/// other form letter for letter.
fn same_address(address: &Address, recorded: &str) -> bool {
    if address.chain().is_evm() {
        address.as_str().eq_ignore_ascii_case(recorded)
    } else {
        address.as_str() == recorded
    }
}

/// Whether the record is of this payment: the chain, the coin and the whole amount paid
/// in; on Bitcoin the address paid too (a swap transaction's change is not the payment).
fn is_record_of(record: &SwapRecord, d: &Deposit) -> bool {
    same_asset(&record.deposit.asset, &d.asset)
        && record.deposit.amount == in_thor_units(d.whole, d.asset.decimals)
        && (d.asset.chain != Chain::Bitcoin || record.deposit.to == d.address.as_str())
}

/// The part of `paid` that stands for the traced part of the payment in.
fn traced_part(paid: u128, d: &Deposit) -> u128 {
    if d.traced >= d.whole || d.whole == 0 {
        return paid;
    }
    mul_div(paid, d.traced, d.whole)
}

fn not_read(e: &ProviderError, chain: Chain) -> SwapSeen {
    let reason = match e {
        ProviderError::NotFound(_) => format!(
            "{} does not show this transaction yet",
            chain.display_name()
        ),
        ProviderError::KeyRequired(_) => format!(
            "reading {} needs the free Alchemy key (Settings)",
            chain.display_name()
        ),
        other => short_reason(other),
    };
    SwapSeen::NotRead { reason }
}

/// What Bitcoin shows for a payment out: the outputs of the paying transaction to the
/// recipient, and whether its memo names the payment it answers.
fn seen_on_bitcoin(tx: &UtxoTx, out: &SwapOut, deposit_id: &str, d: &Deposit) -> SwapSeen {
    let paid: u128 = tx
        .outputs
        .iter()
        .filter(|o| o.address.as_ref().is_some_and(|a| a.as_str() == out.to))
        .map(|o| u128::from(o.value))
        .sum();
    if paid == 0 {
        return SwapSeen::Differs {
            reason: "the transaction the record names does not pay this address".into(),
        };
    }
    if paid != out.amount {
        return SwapSeen::Differs {
            reason: format!(
                "the transaction pays this address {paid} sats, the record says {}",
                out.amount
            ),
        };
    }
    let names = memo_of(tx)
        .and_then(|m| memo_answer(&m))
        .is_some_and(|a| a.deposit == deposit_id && a.refund == out.refund);
    SwapSeen::Paid {
        asset: AssetView::from(&Asset::native(Chain::Bitcoin)),
        amount: paid.to_string(),
        traced: traced_part(paid, d).to_string(),
        time: tx.block.as_ref().map(|b| b.time),
        confirmed: tx.block.is_some(),
        names_deposit: Some(names),
        matched: None,
    }
}

/// What an account chain shows for a payment out: the transfers of the paying transaction
/// to the recipient in the recorded coin.
fn seen_on_account(tx: &ct_core::AccountTx, out: &SwapOut, d: &Deposit) -> SwapSeen {
    if !tx.success {
        return SwapSeen::Differs {
            reason: "the transaction the record names failed".into(),
        };
    }
    let to_recipient: Vec<_> = tx
        .transfers
        .iter()
        .filter(|t| same_address(&t.to, &out.to) && same_asset(&out.asset, &t.asset))
        .collect();
    let Some(first) = to_recipient.first() else {
        return SwapSeen::Differs {
            reason: "the transaction the record names does not pay this address in this coin"
                .into(),
        };
    };
    let paid = (to_recipient.iter()).fold(0_u128, |sum, t| sum.saturating_add(t.amount.raw));
    if in_thor_units(paid, first.asset.decimals) != out.amount {
        return SwapSeen::Differs {
            reason: format!(
                "the transaction pays this address {paid} base units of {}, which is not the amount in the record",
                first.asset.symbol
            ),
        };
    }
    SwapSeen::Paid {
        asset: AssetView::from(&first.asset),
        amount: paid.to_string(),
        traced: traced_part(paid, d).to_string(),
        time: tx.block.as_ref().map(|b| b.time),
        confirmed: tx.block.is_some(),
        // The memo of a payment out on these chains is in the router's event, which is not
        // read here: the link to the payment in is the network's record alone.
        names_deposit: None,
        matched: None,
    }
}

async fn seen(readers: &Readers<'_>, record: &SwapRecord, out: &SwapOut, d: &Deposit) -> SwapSeen {
    let Some(chain) = swap_chain(&out.chain) else {
        return SwapSeen::NotRead {
            reason: format!(
                "OpenChainTrail does not read {}",
                swap_chain_name(&out.chain)
            ),
        };
    };
    let Some(tx) = &out.tx else {
        return SwapSeen::NotRead {
            reason: "the record names no transaction".into(),
        };
    };
    if chain == Chain::Bitcoin {
        return match readers.bitcoin.tx(&tx.to_ascii_lowercase()).await {
            Ok(t) => seen_on_bitcoin(&t, out, &record.deposit.tx, d),
            Err(e) => not_read(&e, chain),
        };
    }
    let Some(reader) = readers.accounts.iter().find(|p| p.chain() == chain) else {
        return SwapSeen::NotRead {
            reason: format!("{} is not available in this build", chain.display_name()),
        };
    };
    let hash = match ct_providers::account::normalize_tx_hash(chain, tx) {
        Ok(h) => h,
        Err(e) => return not_read(&e, chain),
    };
    match reader.tx(&hash).await {
        Ok(t) => seen_on_account(&t, out, d),
        Err(e) => not_read(&e, chain),
    }
}

/// The paying transaction's id in its own chain's form.
fn out_tx(out: &SwapOut) -> Option<String> {
    let tx = out.tx.as_ref()?;
    Some(match swap_chain(&out.chain) {
        Some(Chain::Bitcoin | Chain::Tron) => tx.to_ascii_lowercase(),
        Some(c) if c.is_evm() => format!("0x{}", tx.to_ascii_lowercase()),
        _ => tx.clone(),
    })
}

fn view(service: &str, d: &Deposit, status: SwapStatus) -> SwapView {
    SwapView {
        service: service.into(),
        leads: d.leads.clone(),
        address: d.address.to_string(),
        deposit_tx: d.tx.clone(),
        back: false,
        unspent: false,
        asset: AssetView::from(&d.asset),
        amount: d.whole.to_string(),
        traced: d.traced.to_string(),
        record: status,
    }
}

/// The note for one payment, from the network's record of it.
async fn note(readers: &Readers<'_>, d: &Deposit) -> Option<SwapView> {
    let record = match readers.thor.record(&d.tx).await {
        Ok(Some(r)) if is_record_of(&r, d) => r,
        // A record of another payment in the same transaction (its change, another coin):
        // this transfer is not what the network took.
        Ok(Some(_)) | Ok(None) => {
            return d.labelled.then(|| view(THORCHAIN, d, SwapStatus::NoRecord));
        }
        Err(e) => {
            return d.labelled.then(|| {
                view(
                    THORCHAIN,
                    d,
                    SwapStatus::NotRead {
                        reason: short_reason(&e),
                    },
                )
            });
        }
    };
    // A fee the network paid an app on its own ledger is not where the payment went, unless
    // nothing else was paid out.
    let off_ledger = record.outs.iter().any(|o| o.tx.is_some());
    let mut outs = Vec::new();
    for o in record.outs.iter().filter(|o| o.tx.is_some() || !off_ledger) {
        let symbol = swap_asset(&o.asset).map_or(o.asset.as_str(), |a| a.1);
        outs.push(SwapOutView {
            chain: swap_chain(&o.chain),
            chain_name: swap_chain_name(&o.chain),
            recipient: o.to.clone(),
            tx: out_tx(o),
            refund: o.refund,
            symbol: symbol.to_string(),
            recorded: o.amount.to_string(),
            decimals: Some(THOR_DECIMALS),
            record_tx: None,
            shown: seen(readers, &record, o, d).await,
        });
    }
    Some(view(
        THORCHAIN,
        d,
        SwapStatus::Recorded {
            memo: record.memo.clone(),
            pending: record.pending,
            outs,
            inside: Vec::new(),
            tx: None,
        },
    ))
}

/// The notes for the payments found, in their order.
async fn notes(readers: &Readers<'_>, deposits: Vec<Deposit>) -> Vec<SwapView> {
    let mut out = Vec::new();
    for d in &deposits {
        if let Some(v) = note(readers, d).await {
            out.push(v);
        }
    }
    out
}

#[cfg(test)]
mod tests;

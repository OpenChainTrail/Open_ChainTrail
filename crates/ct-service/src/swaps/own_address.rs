//! Where a trace on Ethereum or a rollup ends at a bridge, a swap service or a contract whose records this app
//! cannot read: what the payer's own address on the other chains got soon after, when it is likely the same money
//! (ADR-0184, TRACING.md §4.15). The receipt is a fact of its chain; that it answers the payment is an inference.
//!
//! Nothing is said where nothing fits: that the lists show no such receipt is no finding. Ether a contract paid
//! is in no list on most of these chains; for a payment in ether the jump of the balance shows it there.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::time::Duration;

use ct_core::{AccountTx, Claim, EntityCategory};
use ct_heuristics::own_address::{
    OWN_ADDRESS_AROUND, OWN_ADDRESS_HEURISTIC, OWN_ADDRESS_LEAST, OWN_ADDRESS_MIN_DOLLARS,
    OWN_ADDRESS_MOST, Receipt, Worth, contracts_of, own_address, own_address_confidence, worth_of,
};
use ct_providers::{PaymentsAsked, Prices, Side};
use ct_trace::account::{AccountLead, BridgeOutcome};
use ct_trace::report::LeadKind;
use futures_util::future::{join, join_all};
use tokio::time::{Instant, timeout_at};

use super::intents::payments_in;
use super::*;
use further::Further;

pub(crate) mod further;

/// What the note is filed under, in the place of a service's name.
pub(crate) const OWN_ADDRESS: &str = "the payer's own address";
/// The time the chains' answers for one trace may take.
const CHAINS_TIME: Duration = Duration::from_secs(45);
/// Receipts of about that worth read one by one, to see who sent them; an address with more gets such sums all
/// the time, and nothing is said.
const MAX_RECEIPTS: usize = 12;
/// A part of a payment that came back to its payer in the same transaction, as one in: a refund of what was
/// too much, not a swap.
const BACK_PART: f64 = 0.02;

/// The chain whose own payments the rule is not measured on: money that arrives there is found, a payment that
/// leaves it is not followed (ADR-0184).
const NOT_MEASURED_FROM: Chain = Chain::Optimism;

/// The transaction by which a lead's money left its payer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ending {
    tx: String,
    asset: Asset,
    address: Address,
    traced: u128,
    lead: u32,
}

/// Whether the money may have gone on through this end. At an exchange the payer's receipts elsewhere were no
/// more frequent after a payment than before it; a decoded bridge states its recipient itself.
fn passes_on(lead: &AccountLead) -> bool {
    use EntityCategory::*;
    let kind = match lead.category {
        None => true,
        Some(c) => matches!(
            c,
            Bridge | Dex | Defi | SwapService | PaymentProcessor | UnknownService
        ),
    };
    let decoded = |o: &BridgeOutcome| matches!(o, BridgeOutcome::Recorded { .. });
    lead.kind == LeadKind::Endpoint
        && kind
        && !lead.bridge_exits.iter().any(|e| decoded(&e.outcome))
}

/// The endings of a forward trace that no note of `known` already leads on from, the largest first.
pub(crate) fn endings(report: &AccountTraceReport, known: &[SwapView]) -> Vec<Ending> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let told = |lead: usize| {
        let of = known.iter().filter(|n| n.leads.contains(&(lead as u32)));
        let mut outs = of.filter_map(|n| match &n.record {
            SwapStatus::Recorded { outs, .. } => Some(outs),
            _ => None,
        });
        outs.any(|o| {
            o.iter().any(|o| {
                matches!(o.shown, SwapSeen::Paid { .. })
                    || o.chain.is_none() && !o.chain_name.is_empty()
            })
        })
    };
    let mut found: Vec<(u128, Ending)> = Vec::new();
    for (i, lead) in report.leads.iter().enumerate() {
        let Some(address) = lead
            .address
            .as_ref()
            .filter(|_| passes_on(lead) && !told(i))
        else {
            continue;
        };
        if !lead.asset.chain.is_evm() || lead.asset.chain == NOT_MEASURED_FROM {
            continue;
        }
        let into = payments_in(report, &lead.asset)
            .into_iter()
            .filter(|p| p.2 == address);
        // The largest payment into it: what the lead stands for, all or most of it.
        let Some((tx, _, _, _, _, traced)) = into.max_by_key(|p| p.5) else {
            continue;
        };
        found.push((
            lead.seed_equivalent,
            Ending {
                tx: tx.to_string(),
                asset: lead.asset.clone(),
                address: address.clone(),
                traced,
                lead: i as u32,
            },
        ));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.tx.cmp(&b.1.tx)));
    found.truncate(MAX_SWAP_READS);
    found.into_iter().map(|f| f.1).collect()
}

/// An amount as a number of whole coins: only ever compared, never shown.
fn coins(raw: u128, decimals: u8) -> f64 {
    raw as f64 / 10f64.powi(i32::from(decimals))
}

fn worth(asset: &Asset) -> Option<Worth> {
    worth_of(asset.chain, asset.contract.as_ref().map(Address::as_str))
}

/// What left the sender of a transaction for good: one coin, and nothing of another came back for it.
fn gave(tx: &AccountTx) -> Option<(Asset, u128)> {
    let mut moved: BTreeMap<Option<&str>, (u128, u128, &Asset)> = BTreeMap::new();
    for t in tx.transfers.iter().filter(|t| t.from != t.to) {
        let coin = t.asset.contract.as_ref().map(Address::as_str);
        let of = moved.entry(coin).or_insert((0, 0, &t.asset));
        if t.from == tx.from {
            of.0 = of.0.saturating_add(t.amount.raw);
        } else if t.to == tx.from {
            of.1 = of.1.saturating_add(t.amount.raw);
        }
    }
    if moved.values().any(|(out, back, _)| back > out) {
        return None;
    }
    let mut left = moved.values().filter(|(out, back, asset)| {
        out > back && *back as f64 <= *out as f64 * BACK_PART && worth(asset).is_some()
    });
    let (out, back, asset) = left.next()?;
    // Ether beside a token is the bridge's fee, which its worth would have to show: the token is what moved.
    match left.next() {
        None => Some(((*asset).clone(), out - back)),
        Some((o, b, a)) if asset.contract.is_none() && left.next().is_none() => {
            Some(((*a).clone(), o - b))
        }
        Some(_) => None,
    }
}

/// A receipt of the payer's address on another chain.
#[derive(Debug, Clone)]
struct Got {
    tx: String,
    /// `None`: one of the chains read only for this ([`further`]).
    chain: Option<Chain>,
    chain_name: &'static str,
    asset: AssetView,
    raw: u128,
    time: u64,
    is: Receipt,
}

struct Payment<'a> {
    of: &'a Ending,
    /// Who sent the transaction.
    payer: Address,
    asset: Asset,
    whole: u128,
    at: u64,
    price: Prices,
}

impl Payment<'_> {
    fn dollars(&self, by: Worth, coins: f64) -> Option<f64> {
        let one = match by {
            Worth::Dollar => 1.0,
            Worth::Ether => self.price.own,
            Worth::Bitcoin => self.price.bitcoin?,
        };
        Some(one * coins)
    }

    /// What was paid, in dollars.
    fn paid(&self) -> Option<f64> {
        self.dollars(worth(&self.asset)?, coins(self.whole, self.asset.decimals))
    }

    /// What arrived as a part of what was paid: in coins where both are worth by the same, else in dollars.
    fn compared(&self, by: Worth, arrived: f64) -> Option<(bool, f64)> {
        if by == worth(&self.asset)? {
            return Some((true, arrived / coins(self.whole, self.asset.decimals)));
        }
        Some((false, self.dollars(by, arrived)? / self.paid()?))
    }

    /// What the payer's address on `reader`'s chain got of about that worth in the time around the payment, its
    /// own transactions left out. `None`: it gets such sums all the time.
    async fn got(&self, reader: &dyn AccountProvider) -> Result<Option<Vec<Got>>, ProviderError> {
        let chain = reader.chain();
        let address = Address::parse(chain, self.payer.as_str())
            .map_err(|e| ProviderError::InvalidInput(e.to_string()))?;
        let tokens = contracts_of(chain).filter_map(|c| Address::parse(chain, c).ok());
        let asked = PaymentsAsked {
            address,
            side: Side::In,
            other: None,
            coins: std::iter::once(None).chain(tokens.map(Some)).collect(),
            from: self.at.saturating_sub(OWN_ADDRESS_AROUND),
            to: self.at.saturating_add(OWN_ADDRESS_AROUND),
        };
        let list = reader.payments_between(&asked).await?;
        if !list.complete {
            return Err(ProviderError::Unsupported(
                "more payments than are read for one question".into(),
            ));
        }
        // One transaction can pay in several parts.
        let mut sums: BTreeMap<(String, Option<Address>), (Asset, u128, u64)> = BTreeMap::new();
        for p in list.payments.into_iter().filter(|p| p.from != p.to) {
            let of = sums
                .entry((p.tx_hash, p.asset.contract.clone()))
                .or_insert((p.asset, 0, p.time));
            of.1 = of.1.saturating_add(p.amount.raw);
        }
        let all = sums
            .into_iter()
            .filter_map(|((tx, _), (asset, raw, time))| {
                let (on, name) = (Some(chain), chain.display_name());
                self.fits(
                    worth(&asset)?,
                    (on, name),
                    tx,
                    AssetView::from(&asset),
                    raw,
                    time,
                )
            });
        let fits: Vec<Got> = all.collect();
        if fits.len() > MAX_RECEIPTS {
            return Ok(None);
        }
        let senders = join_all(fits.iter().map(|g| reader.tx(&g.tx))).await;
        let senders = senders.into_iter().map(|t| Ok(t?.from.to_string()));
        self.by_others(fits, senders).map(Some)
    }

    /// The same on a chain read only for this.
    async fn got_further(&self, there: &Further) -> Result<Option<Vec<Got>>, ProviderError> {
        let (from, to) = (
            self.at.saturating_sub(OWN_ADDRESS_AROUND),
            self.at.saturating_add(OWN_ADDRESS_AROUND),
        );
        let list = there
            .reader
            .arrived(self.payer.as_str(), &there.tokens(), from, to)
            .await?;
        let mut sums: BTreeMap<(String, Option<String>), (u128, u64)> = BTreeMap::new();
        for p in list {
            let of = sums.entry((p.tx, p.contract)).or_insert((0, p.time));
            of.0 = of.0.saturating_add(p.raw);
        }
        let all = sums
            .into_iter()
            .filter_map(|((tx, contract), (raw, time))| {
                let (_, symbol, decimals, by) = there.coin(contract.as_deref())?;
                let asset = AssetView {
                    symbol: symbol.into(),
                    decimals,
                    contract,
                };
                self.fits(by, (None, there.name), tx, asset, raw, time)
            });
        let fits: Vec<Got> = all.collect();
        if fits.len() > MAX_RECEIPTS {
            return Ok(None);
        }
        let senders = join_all(fits.iter().map(|g| there.reader.sender(&g.tx))).await;
        self.by_others(fits, senders.into_iter()).map(Some)
    }

    /// What a receipt in ether would be for a payment in ether.
    fn wei_wanted(&self) -> Option<RangeInclusive<u128>> {
        let ether = self.asset.decimals == 18 && worth(&self.asset)? == Worth::Ether;
        let part = |p: f64| self.whole / 1_000 * (p * 1_000.0).round() as u128;
        ether.then(|| part(OWN_ADDRESS_LEAST)..=part(OWN_ADDRESS_MOST))
    }

    /// For a payment in ether: what the jump of the balance on `reader`'s chain shows, where contracts' payments are in no list.
    async fn jump(&self, reader: &dyn AccountProvider) -> Result<Vec<Got>, ProviderError> {
        let chain = reader.chain();
        let Some(wanted) = self.wei_wanted() else {
            return Ok(Vec::new());
        };
        let address = Address::parse(chain, self.payer.as_str())
            .map_err(|e| ProviderError::InvalidInput(e.to_string()))?;
        let Some(j) = reader.ether_jump(&address, self.at, &wanted).await? else {
            return Ok(Vec::new());
        };
        let asset = AssetView::from(&Asset::native(chain));
        let on = (Some(chain), chain.display_name());
        let sender = reader.tx(&j.tx).await.map(|t| t.from.to_string());
        let fits = Vec::from_iter(self.fits(Worth::Ether, on, j.tx, asset, j.raw, j.time));
        self.by_others(fits, std::iter::once(sender))
    }

    /// The same on a chain read only for this.
    async fn jump_further(&self, there: &Further) -> Result<Vec<Got>, ProviderError> {
        let Some(wanted) = self.wei_wanted() else {
            return Ok(Vec::new());
        };
        let payer = self.payer.as_str();
        let Some(j) = there.reader.ether_jump(payer, self.at, wanted).await? else {
            return Ok(Vec::new());
        };
        let (_, symbol, decimals, by) = further::ETHER;
        let asset = AssetView {
            symbol: symbol.into(),
            decimals,
            contract: None,
        };
        let sender = there.reader.sender(&j.tx).await;
        let fits = Vec::from_iter(self.fits(by, (None, there.name), j.tx, asset, j.raw, j.time));
        self.by_others(fits, std::iter::once(sender))
    }

    /// A receipt of about the payment's worth; `None` for any other.
    fn fits(
        &self,
        by: Worth,
        (chain, chain_name): (Option<Chain>, &'static str),
        tx: String,
        asset: AssetView,
        raw: u128,
        time: u64,
    ) -> Option<Got> {
        let (same, part) = self.compared(by, coins(raw, asset.decimals))?;
        let after = time as i64 - self.at as i64;
        let fits = (OWN_ADDRESS_LEAST..=OWN_ADDRESS_MOST).contains(&part);
        fits.then_some(Got {
            tx,
            chain,
            chain_name,
            asset,
            raw,
            time,
            is: Receipt { same, part, after },
        })
    }

    /// Those the payer's own transactions did not bring: what one of its own brought is a swap or a withdrawal
    /// of its own there.
    fn by_others(
        &self,
        fits: Vec<Got>,
        senders: impl Iterator<Item = Result<String, ProviderError>>,
    ) -> Result<Vec<Got>, ProviderError> {
        let mut others = Vec::new();
        for (g, sender) in fits.into_iter().zip(senders) {
            if !sender?.eq_ignore_ascii_case(self.payer.as_str()) {
                others.push(g);
            }
        }
        Ok(others)
    }
}

/// The payment behind an ending, where it is one that can be followed this way.
async fn payment<'a>(
    readers: &Readers<'_>,
    of: &'a Ending,
) -> Result<Option<Payment<'a>>, ProviderError> {
    let reader = |c: Chain| readers.accounts.iter().find(|r| r.chain() == c);
    let (Some(here), Some(ethereum)) = (reader(of.asset.chain), reader(Chain::Ethereum)) else {
        return Ok(None);
    };
    let tx = here.tx(&of.tx).await?;
    let (Some(block), true, Some((asset, whole))) = (&tx.block, tx.success, gave(&tx)) else {
        return Ok(None);
    };
    // Otherwise the trace followed another coin or another person's payment in this transaction.
    if asset.contract != of.asset.contract {
        return Ok(None);
    }
    let price = ethereum.prices_at(block.time).await?;
    let p = Payment {
        of,
        payer: tx.from.clone(),
        asset,
        whole,
        at: block.time,
        price,
    };
    let enough = p.paid().is_some_and(|d| d >= OWN_ADDRESS_MIN_DOLLARS);
    Ok(enough.then_some(p))
}

fn said(p: &Payment<'_>, g: &Got, chance: f64, unread: &[&str]) -> Option<SwapView> {
    let confidence = own_address_confidence(chance)?;
    let on = g.chain_name;
    let when = match g.is.after {
        0.. => format!("{} seconds after", g.is.after),
        _ => format!("{} seconds before", -g.is.after),
    };
    let mut evidence = vec![
        format!("the address that sent the payment got {:.1}% of its worth on {on}, {when} it", g.is.part * 100.0),
        "one person holds the same address on all these chains, and most people move money across chains to themselves".into(),
        "the address did not send the transaction that brought it".into(),
        "no ledger joins the two payments: the chance is how often such a receipt comes after a payment and not before one".into(),
        "this note changes no amount and no end".into(),
    ];
    if let [first @ .., last] = unread {
        let names = match first {
            [] => last.to_string(),
            _ => format!("{} and {last}", first.join(", ")),
        };
        evidence.push(format!(
            "{names} could not be read: it may have arrived there"
        ));
    }
    let paid = Deposit {
        tx: p.of.tx.clone(),
        address: p.of.address.clone(),
        asset: p.asset.clone(),
        whole: p.whole,
        traced: p.of.traced.min(p.whole),
        leads: vec![p.of.lead],
        labelled: false,
    };
    let out = SwapOutView {
        chain: g.chain,
        chain_name: on.to_string(),
        // One key holds the same address on all of them.
        recipient: p.payer.to_string(),
        tx: Some(g.tx.clone()),
        refund: false,
        symbol: String::new(),
        recorded: String::new(),
        decimals: None,
        record_tx: None,
        shown: SwapSeen::Paid {
            asset: g.asset.clone(),
            amount: g.raw.to_string(),
            traced: traced_part(g.raw, &paid).to_string(),
            time: Some(g.time),
            confirmed: true,
            names_deposit: None,
            matched: None,
        },
    };
    let status = SwapStatus::OwnAddress {
        // Rounded down: a chance is never said higher than it is, and never as certain.
        percent: (chance * 100.0).floor().clamp(0.0, 99.0) as u8,
        out: Box::new(out),
        claim: Box::new(Claim::Inference {
            heuristic: OWN_ADDRESS_HEURISTIC.into(),
            confidence,
            evidence,
        }),
    };
    Some(view(OWN_ADDRESS, &paid, status))
}

async fn note(readers: &Readers<'_>, of: &Ending) -> Result<Option<SwapView>, ProviderError> {
    let Some(p) = payment(readers, of).await? else {
        return Ok(None);
    };
    let others = || {
        let all = readers.accounts.iter().map(AsRef::as_ref);
        all.filter(|r| r.chain().is_evm() && r.chain() != of.asset.chain)
    };
    let answers = join_all(others().map(|r| async {
        let name = r.chain().display_name();
        (name, p.got(r).await)
    }));
    let further = join_all(
        readers
            .further
            .iter()
            .map(|f| async { (f.name, p.got_further(f).await) }),
    );
    let (answers, further) = join(answers, further).await;
    let (mut all, mut unread) = (Vec::new(), Vec::new());
    let mut not_read = |chain: &'static str, e: ProviderError| {
        let why = ct_providers::redact_ids(&e.to_string());
        tracing::warn!("what the payer's address got on {chain} not read: {why}");
        if !unread.contains(&chain) {
            unread.push(chain);
        }
    };
    for (chain, answer) in answers.into_iter().chain(further) {
        match answer {
            Ok(Some(got)) => all.extend(got),
            Ok(None) => return Ok(None),
            Err(e) => not_read(chain, e),
        }
    }
    let dollars = p.paid().unwrap_or(0.0);
    let best = |all: &[Got]| {
        let receipts: Vec<Receipt> = all.iter().map(|g| g.is).collect();
        own_address(dollars, &receipts)
    };
    let mut found = best(&all);
    // Ether paid by a contract is in no list on some chains: where the lists answer nothing, the balances are
    // asked. They take several times as long.
    if found.is_none_or(|(_, chance)| own_address_confidence(chance).is_none()) {
        let unlisted = others().filter(|r| matches!(r.chain(), Chain::Arbitrum | Chain::Optimism));
        let here = join_all(unlisted.map(|r| async {
            let name = r.chain().display_name();
            (name, p.jump(r).await)
        }));
        let there = join_all(
            readers
                .further
                .iter()
                .map(|f| async { (f.name, p.jump_further(f).await) }),
        );
        let (here, there) = join(here, there).await;
        for (chain, answer) in here.into_iter().chain(there) {
            match answer {
                Ok(got) => {
                    for g in got {
                        if !all.iter().any(|a| a.tx == g.tx && a.chain_name == chain) {
                            all.push(g);
                        }
                    }
                }
                Err(ProviderError::Unsupported(_)) => {}
                Err(e) => not_read(chain, e),
            }
        }
        found = best(&all);
    }
    Ok(found.and_then(|(i, chance)| said(&p, &all[i], chance, &unread)))
}

/// The notes for these endings, the largest first. A chain that cannot be read leaves one out.
pub(crate) async fn notes(readers: &Readers<'_>, endings: Vec<Ending>) -> Vec<SwapView> {
    let until = Instant::now() + CHAINS_TIME;
    let mut all: Vec<SwapView> = Vec::new();
    for e in &endings {
        match timeout_at(until, note(readers, e)).await {
            Ok(Ok(found)) => all.extend(found),
            Ok(Err(e)) => {
                let why = ct_providers::redact_ids(&e.to_string());
                tracing::warn!("a payment's way on by the payer's own address not read: {why}");
            }
            Err(_) => break,
        }
    }
    one_for_one(&mut all);
    all
}

/// One receipt answers one payment: named for two, it is named for neither.
fn one_for_one(notes: &mut Vec<SwapView>) {
    let arrived = |n: &SwapView| match &n.record {
        SwapStatus::OwnAddress { out, .. } => Some((out.chain_name.clone(), out.tx.clone())),
        _ => None,
    };
    let all: Vec<_> = notes.iter().map(arrived).collect();
    notes.retain(|n| all.iter().filter(|a| **a == arrived(n)).count() == 1);
}

#[cfg(test)]
mod tests;

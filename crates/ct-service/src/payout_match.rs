//! Where a forward trace paid into FixedFloat or SideShift: which payment out of the service's
//! own wallets was possibly made for that payment (ADR-0134, TRACING.md §4.10).
//!
//! The rule is `ct_heuristics::payout_match`. No record joins the two payments: the service's
//! payments out in the minutes after, on Bitcoin, Ethereum and Tron, are compared by their
//! worth and their time, and one is named only where its chance is high enough. What the
//! payments are is read by this app's own readers of the three chains, with what the coins were
//! worth from the same ledgers; that one was made for the other is an inference.
//!
//! The note is said beside the trace: no lead, no amount and no end changes, and the trail goes
//! on only where the person asks for it. What is read here is not among the facts the result
//! rests on, so it is not kept in the trace's record; "Verify facts" checks the payment out
//! when the trace that starts from it is checked.
//!
//! Before the arithmetic, a payment into SideShift is looked up in the service's own public list
//! of swaps by its exact amount (`listed.rs`, ADR-0143).

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, Asset, Chain, Claim, SavedSwapList, UtxoTx};
use ct_heuristics::listed_swap::{is_listed, made_for_another};
use ct_heuristics::payout_match::{
    Market, PAYOUT_MATCH_AFTER_BITCOIN, PAYOUT_MATCH_AROUND, PAYOUT_MATCH_BEFORE,
    PAYOUT_MATCH_CONFIDENCE, PAYOUT_MATCH_HEURISTIC, PAYOUT_MATCH_MIN_DOLLARS, PaidIn, Payout,
    PerCoin, SwapCoin, SwapService, coins_to_count, fit, payout_match,
};
use ct_labels::LabelIndex;
use ct_providers::{
    AccountProvider, BitcoinProvider, PaymentsAsked, ProviderError, SavedSwaps, Side,
};
use ct_trace::account::testing::AccountRecording;
use ct_trace::account::{AccountTraceReport, deposit_code};
use ct_trace::rules::{PAYOUT_MATCH_MAX_READS, PAYOUT_MATCH_WAIT_SECS};
use ct_trace::{Direction, TraceReport};

use crate::error::short_reason;
use crate::views::{AssetView, ListedPaid, PayoutFound, PayoutMatchView};

mod listed;

/// The chains the two services' wallets are known on.
const CHAINS: [Chain; 3] = [Chain::Ethereum, Chain::Tron, Chain::Bitcoin];
/// A list of payments may trail the chain by about this many seconds.
const TRAILS: u64 = 120;

/// This app's readers of the chains, and whether the person stopped the trace meanwhile.
pub(crate) struct Readers<'a> {
    pub bitcoin: &'a dyn BitcoinProvider,
    pub accounts: &'a [Box<dyn AccountProvider>],
    /// SideShift's public list as saved (ADR-0143); `None`: not asked.
    pub saved: Option<&'a SavedSwaps>,
    pub stopped: &'a (dyn Fn() -> bool + Sync),
}

/// A payment into a service found in a trace.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Deposit {
    pub service: SwapService,
    pub tx: String,
    pub time: u64,
    /// The address the service gave its customer.
    pub address: Address,
    pub asset: Asset,
    /// The coin the arithmetic knows it as; `None`: one only the service's list has.
    pub coin: Option<SwapCoin>,
    /// The whole payment and the traced part of it, base units of `asset`.
    pub whole: u128,
    pub traced: u128,
    pub leads: Vec<u32>,
    /// The address is known as the service's by its contract's code only (ADR-0127).
    pub by_code: bool,
}

/// What an address is to a service.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    /// A wallet of the service.
    Wallet(SwapService),
    /// An address it gave a customer.
    Deposit(SwapService),
}

fn known(labels: &LabelIndex, address: &Address) -> Option<Is> {
    if let Some(s) = SwapService::paying_from(address) {
        return Some(Is::Wallet(s));
    }
    labels.all(address).iter().find_map(|l| {
        let service = SwapService::named(&l.entity)?;
        let given = l.role.as_deref().is_some_and(|r| r.contains("deposit"));
        Some(if given {
            Is::Deposit(service)
        } else {
            Is::Wallet(service)
        })
    })
}

/// A payment the trace carried its money by: its start, or a transfer it followed.
struct Carried<'a> {
    tx: &'a str,
    to: &'a Address,
    time: Option<u64>,
    whole: u128,
    traced: u128,
}

/// Adds the payment to `found`, or its traced part to the one there already.
fn add(found: &mut Vec<Deposit>, p: &Carried<'_>, service: SwapService, asset: &Asset) {
    let coin = SwapCoin::of(asset.chain, asset.contract.as_ref());
    let listed =
        service == SwapService::SideShift && is_listed(asset.chain, asset.contract.as_ref());
    if coin.is_none() && !listed {
        return;
    }
    let Some(time) = p.time.filter(|t| *t >= service.known_since()) else {
        return;
    };
    let same = |d: &&mut Deposit| d.tx == p.tx && &d.address == p.to && &d.asset == asset;
    if let Some(d) = found.iter_mut().find(same) {
        d.traced = d.traced.saturating_add(p.traced).min(d.whole);
        return;
    }
    found.push(Deposit {
        service,
        tx: p.tx.to_string(),
        time,
        address: p.to.clone(),
        asset: asset.clone(),
        coin,
        whole: p.whole,
        traced: p.traced.min(p.whole),
        leads: Vec::new(),
        by_code: false,
    });
}

fn largest_first(mut found: Vec<Deposit>) -> Vec<Deposit> {
    found.retain(|d| !d.leads.is_empty());
    found.sort_by(|a, b| b.traced.cmp(&a.traced).then_with(|| a.tx.cmp(&b.tx)));
    found.truncate(PAYOUT_MATCH_MAX_READS);
    found
}

/// The service whose customers' deposit contracts have this contract's code (ADR-0127).
fn by_code(labels: &LabelIndex, read: &AccountRecording, address: &Address) -> Option<SwapService> {
    let summary = read.accounts.get(address.as_str())?;
    let code = deposit_code(labels, address.chain(), summary)?;
    let pays = match known(labels, &code.family.pays) {
        Some(Is::Wallet(s)) => s,
        _ => return None,
    };
    (code.confidence >= PAYOUT_MATCH_CONFIDENCE).then_some(pays)
}

/// The payments of a forward Ethereum or Tron trace into an address that a label calls a
/// deposit address of the service, whose code says so, or that paid the same coin on to a wallet
/// of the service in what the trace `read`.
pub(crate) fn account_deposits(
    labels: &LabelIndex,
    report: &AccountTraceReport,
    read: &AccountRecording,
) -> Vec<Deposit> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let mut asked: BTreeMap<&str, Option<Is>> = BTreeMap::new();
    let transfers = read.history.values().flat_map(|p| &p.transfers);
    let starts = report.starts.iter().map(|s| &s.to);
    let carried: BTreeSet<&str> = starts
        .chain([&report.seed_to])
        .chain(report.flows.iter().map(|f| &f.to))
        .map(Address::as_str)
        .collect();
    // The wallet each of the trace's addresses paid on to, with the coin and when it did.
    let mut paid_on: Vec<(&Address, &Asset, &Address, SwapService, u64)> = Vec::new();
    for t in transfers.filter(|t| carried.contains(t.from.as_str())) {
        let is = asked
            .entry(t.to.as_str())
            .or_insert_with(|| known(labels, &t.to));
        if let Some(Is::Wallet(s)) = *is {
            paid_on.push((&t.from, &t.asset, &t.to, s, t.time));
        }
    }
    let starts: Vec<Carried<'_>> = if report.starts.is_empty() {
        vec![Carried {
            tx: &report.seed_tx,
            to: &report.seed_to,
            time: report.seed_time,
            whole: report.seed_transfer_amount,
            traced: report.seed_amount,
        }]
    } else {
        report
            .starts
            .iter()
            .map(|s| Carried {
                tx: &s.tx,
                to: &s.to,
                time: s.time,
                whole: s.amount,
                traced: s.traced,
            })
            .collect()
    };
    let starts = starts.into_iter().map(|p| (p, &report.seed_asset));
    let flows = report.flows.iter().map(|f| {
        let p = Carried {
            tx: &f.tx_hash,
            to: &f.to,
            time: f.time,
            whole: f.transfer_amount,
            traced: f.amount,
        };
        (p, &f.asset)
    });
    let mut found: Vec<Deposit> = Vec::new();
    let mut wallets: BTreeMap<String, BTreeSet<&Address>> = BTreeMap::new();
    for (p, asset) in starts.chain(flows) {
        let mut coded = false;
        let service = match known(labels, p.to) {
            Some(Is::Deposit(s)) => s,
            // The service's own wallet: the deposit was a step before.
            Some(Is::Wallet(_)) => continue,
            None => {
                let on = paid_on
                    .iter()
                    .filter(|(from, a, _, _, at)| {
                        *from == p.to && *a == asset && p.time.is_none_or(|t| t <= *at)
                    })
                    .collect::<Vec<_>>();
                let to = wallets.entry(p.to.to_string()).or_default();
                to.extend(on.iter().map(|w| w.2));
                match on.first() {
                    Some(first) => first.3,
                    None => {
                        coded = true;
                        let Some(s) = by_code(labels, read, p.to) else {
                            continue;
                        };
                        s
                    }
                }
            }
        };
        add(&mut found, &p, service, asset);
        let this = |d: &&mut Deposit| d.tx == p.tx && &d.address == p.to && &d.asset == asset;
        if let Some(d) = found.iter_mut().find(this) {
            d.by_code = coded;
        }
    }
    for d in &mut found {
        let to = wallets.get(d.address.as_str());
        let at = |ends: &dyn Fn(&Address) -> bool| -> Vec<u32> {
            let leads = report.leads.iter().enumerate();
            leads
                .filter(|(_, l)| l.asset == d.asset && l.address.as_ref().is_some_and(ends))
                .map(|(i, _)| i as u32)
                .collect()
        };
        // At the service's wallet; where the trace stopped before it, at the address given.
        // (What little stays behind at that address went into no swap.)
        let mut leads = at(&|a| to.is_some_and(|w| w.contains(a)));
        if leads.is_empty() {
            leads = at(&|a| a == &d.address);
        }
        d.leads = leads;
    }
    largest_first(found)
}

/// The payments of a forward Bitcoin trace into an address whose coin was spent to a wallet of
/// the service, or that a label calls a deposit address of it.
pub(crate) fn bitcoin_deposits(
    labels: &LabelIndex,
    report: &TraceReport,
    txs: &BTreeMap<String, UtxoTx>,
) -> Vec<Deposit> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    // Every coin spent by a transaction that pays a wallet of the service.
    let mut spent: BTreeMap<(&str, u32), (SwapService, &Address, &str)> = BTreeMap::new();
    for t in txs.values() {
        let paid = t.outputs.iter().find_map(|o| {
            let to = o.address.as_ref()?;
            match known(labels, to) {
                Some(Is::Wallet(s)) => Some((s, to, t.txid.as_str())),
                _ => None,
            }
        });
        let Some(paid) = paid else { continue };
        for i in &t.inputs {
            if let Some(prev) = &i.prev_txid {
                spent.insert((prev, i.prev_vout), paid);
            }
        }
    }
    let asset = Asset::native(Chain::Bitcoin);
    let traced_to = |coin: &str| -> u64 {
        let to = report.flows.iter();
        to.filter(|f| f.to_coin.as_deref() == Some(coin))
            .fold(0, |sum, f| sum.saturating_add(f.amount))
    };
    let mut coins: BTreeMap<(&str, u32), u64> = BTreeMap::new();
    for o in &report.seed_outputs {
        let traced = if o.traced == 0 { o.amount } else { o.traced };
        coins.insert((&o.txid, o.vout), traced);
    }
    for f in &report.flows {
        let coin = f.to_coin.as_deref().and_then(|c| c.rsplit_once(':'));
        if let Some((tx, vout)) = coin.and_then(|(tx, v)| Some((tx, v.parse().ok()?))) {
            coins
                .entry((tx, vout))
                .or_insert_with(|| traced_to(&format!("{tx}:{vout}")));
        }
    }
    let mut found: Vec<Deposit> = Vec::new();
    for ((tx, vout), traced) in coins {
        let Some(t) = txs.get(tx) else { continue };
        let Some(out) = t.outputs.iter().find(|o| o.index == vout) else {
            continue;
        };
        let Some(to) = &out.address else { continue };
        let on = spent.get(&(tx, vout));
        let service = match (known(labels, to), on) {
            (Some(Is::Deposit(s)), _) => s,
            (None, Some((s, _, _))) => *s,
            _ => continue,
        };
        let p = Carried {
            tx,
            to,
            time: t.block.as_ref().map(|b| b.time),
            whole: u128::from(out.value),
            traced: u128::from(traced),
        };
        let before = found.len();
        add(&mut found, &p, service, &asset);
        if found.len() > before {
            let leads = report.leads.iter().enumerate().filter(|(_, l)| {
                let at = |a: &Address| a == to || on.is_some_and(|(_, w, _)| a == *w);
                let swept = on.is_some_and(|(_, _, by)| l.txid.as_deref() == Some(by));
                (l.address.as_ref().is_some_and(at) || swept) && reached(report, l, tx)
            });
            let leads = leads.map(|(i, _)| i as u32).collect();
            found[before].leads = leads;
        }
    }
    largest_first(found)
}

/// Whether the way to the lead goes through `tx`: a start's own transaction is on every way.
fn reached(report: &TraceReport, lead: &ct_trace::Lead, tx: &str) -> bool {
    lead.path.iter().any(|t| t == tx) || report.seed_outputs.iter().any(|o| o.txid == tx)
}

/// A payment out of one of the service's wallets, as its chain shows it.
#[derive(Debug, Clone)]
struct PaidOut {
    tx: String,
    to: Address,
    asset: Asset,
    raw: u128,
    time: u64,
    payout: Payout,
}

/// What the note of one deposit is made from.
struct Read<'a, 'b> {
    readers: &'a Readers<'b>,
    deposit: &'a Deposit,
    /// Why a chain could not be read, the first reason of each.
    unread: BTreeMap<Chain, String>,
}

fn reason(e: &ProviderError, chain: Chain) -> String {
    match e {
        ProviderError::KeyRequired(_) => format!(
            "reading {} needs the free Alchemy key (Settings)",
            chain.display_name()
        ),
        other => short_reason(other),
    }
}

fn no_reader(chain: Chain) -> ProviderError {
    ProviderError::Unsupported(format!(
        "{} is not available in this build",
        chain.display_name()
    ))
}

/// An amount as a number of whole coins: only ever compared, never shown.
fn whole_coins(raw: u128, decimals: u8) -> f64 {
    raw as f64 / 10f64.powi(i32::from(decimals))
}

impl Read<'_, '_> {
    fn failed(&mut self, chain: Chain, why: String) {
        tracing::warn!(
            "a swap service's payments on {} not read: {}",
            chain.display_name(),
            ct_providers::redact_ids(&why)
        );
        self.unread.entry(chain).or_insert(why);
    }

    fn reader(&self, chain: Chain) -> Option<&dyn AccountProvider> {
        let p = self.readers.accounts.iter().find(|p| p.chain() == chain)?;
        Some(p.as_ref())
    }

    /// What each coin was worth when the deposit was made, `None` where it was not read.
    async fn prices(&mut self) -> PerCoin<Option<f64>> {
        let mut price: PerCoin<Option<f64>> = SwapCoin::ALL.map(|c| c.is_dollar().then_some(1.0));
        for (chain, own) in [
            (Chain::Ethereum, SwapCoin::Ether),
            (Chain::Tron, SwapCoin::Trx),
        ] {
            let read = match self.reader(chain) {
                Some(reader) => reader.prices_at(self.deposit.time).await,
                None => Err(no_reader(chain)),
            };
            match read {
                Ok(p) => {
                    price[own as usize] = Some(p.own);
                    if chain == Chain::Ethereum {
                        price[SwapCoin::Bitcoin as usize] = p.bitcoin;
                    }
                }
                Err(e) => self.failed(chain, reason(&e, chain)),
            }
        }
        price
    }

    /// The service's payments in `coins` of one chain between two times.
    async fn paid_out(
        &mut self,
        chain: Chain,
        coins: &[SwapCoin],
        from: u64,
        to: u64,
    ) -> Option<Vec<PaidOut>> {
        let wallet = self.deposit.service.pays_from(chain)?;
        let wallet = Address::parse(chain, wallet).ok()?;
        let found = if chain == Chain::Bitcoin {
            self.bitcoin_out(&wallet, from, to).await
        } else {
            self.account_out(chain, &wallet, coins, from, to).await
        };
        match found {
            Ok(Some(list)) => Some(list),
            Ok(None) => {
                self.failed(chain, "more payments than are read for one question".into());
                None
            }
            Err(e) => {
                self.failed(chain, reason(&e, chain));
                None
            }
        }
    }

    /// `Ok(None)`: more payments than are read.
    async fn bitcoin_out(
        &self,
        wallet: &Address,
        from: u64,
        to: u64,
    ) -> Result<Option<Vec<PaidOut>>, ProviderError> {
        let read = self.readers.bitcoin;
        let list = read.address_txs_between(wallet, from, to).await?;
        let mut out = Vec::new();
        for t in &list.txs {
            let from_it = t.inputs.iter().any(|i| i.address.as_ref() == Some(wallet));
            let Some(block) = t.block.as_ref().filter(|_| from_it) else {
                continue;
            };
            for o in &t.outputs {
                if let Some(to) = o.address.as_ref().filter(|a| *a != wallet) {
                    let coin = Asset::native(Chain::Bitcoin);
                    let paid = (u128::from(o.value), block.time);
                    out.extend(self.paid(&t.txid, to, &coin, paid));
                }
            }
        }
        Ok(list.complete.then_some(out))
    }

    async fn account_out(
        &self,
        chain: Chain,
        wallet: &Address,
        coins: &[SwapCoin],
        from: u64,
        to: u64,
    ) -> Result<Option<Vec<PaidOut>>, ProviderError> {
        let Some(reader) = self.reader(chain) else {
            return Err(no_reader(chain));
        };
        let contract = |c: &SwapCoin| c.contract().and_then(|a| Address::parse(chain, a).ok());
        let asked = PaymentsAsked {
            address: wallet.clone(),
            side: Side::Out,
            other: None,
            coins: coins.iter().map(contract).collect(),
            from,
            to,
        };
        let list = reader.payments_between(&asked).await?;
        let paid = list
            .payments
            .iter()
            .filter_map(|p| self.paid(&p.tx_hash, &p.to, &p.asset, (p.amount.raw, p.time)))
            .collect();
        Ok(list.complete.then_some(paid))
    }

    fn paid(
        &self,
        tx: &str,
        to: &Address,
        asset: &Asset,
        (raw, time): (u128, u64),
    ) -> Option<PaidOut> {
        Some(PaidOut {
            tx: tx.to_string(),
            to: to.clone(),
            asset: asset.clone(),
            raw,
            time,
            payout: Payout {
                coin: SwapCoin::of(asset.chain, asset.contract.as_ref())?,
                amount: whole_coins(raw, asset.decimals),
                after: time as f64 - self.deposit.time as f64,
            },
        })
    }
}

/// The coins of `chain` among `coins`.
fn on(chain: Chain, coins: &[SwapCoin]) -> Vec<SwapCoin> {
    let its = coins.iter().filter(|c| c.chain() == chain);
    its.copied().collect()
}

/// Forgets what a coin was worth, so that no payout in it is named and that it may be one of
/// those counts against every other.
fn not_read(price: &mut PerCoin<Option<f64>>, coins: &[SwapCoin]) {
    for c in coins {
        price[*c as usize] = None;
    }
}

/// What the service's payments of that time say by arithmetic. `None`: the person stopped the
/// trace, or the deposit is in a coin the arithmetic does not know.
async fn by_amount(
    readers: &Readers<'_>,
    labels: &LabelIndex,
    d: &Deposit,
    list: Option<&SavedSwapList>,
    now: u64,
) -> Option<PayoutFound> {
    let from = d.time.saturating_add(PAYOUT_MATCH_WAIT_SECS);
    if now < from {
        return Some(PayoutFound::TooSoon { from });
    }
    let coin = d.coin?;
    let mut read = Read {
        readers,
        deposit: d,
        unread: BTreeMap::new(),
    };
    let mut price = read.prices().await;
    let worth = price[coin as usize].map(|p| p * whole_coins(d.whole, d.asset.decimals));
    let Some(dollars) = worth else {
        return Some(nothing(read.unread));
    };
    if dollars < PAYOUT_MATCH_MIN_DOLLARS {
        return Some(PayoutFound::Nothing);
    }
    let paid = PaidIn { coin, dollars };
    // A swap from a coin into itself is none; a coin without a price cannot be compared.
    let compared = |price: &PerCoin<Option<f64>>, chain: Chain| -> Vec<SwapCoin> {
        let mut coins = on(chain, &SwapCoin::ALL);
        coins.retain(|c| *c != coin && price[*c as usize].is_some());
        coins
    };
    let before = d.time.saturating_sub(PAYOUT_MATCH_BEFORE as u64);
    let mut near: Vec<PaidOut> = Vec::new();
    for chain in CHAINS {
        let coins = compared(&price, chain);
        if coins.is_empty() {
            continue;
        }
        if (readers.stopped)() {
            return None;
        }
        let last = coins[0].looked_for() as u64;
        match read.paid_out(chain, &coins, before, d.time + last).await {
            Some(list) => near.extend(list),
            None => not_read(&mut price, &coins),
        }
    }
    let covered = (now - d.time).saturating_sub(TRAILS) as f64;
    let mut market = Market {
        price,
        often: d.service.often(),
        until: covered.clamp(PAYOUT_MATCH_AFTER_BITCOIN, PAYOUT_MATCH_AROUND),
    };
    let payouts = |list: &[PaidOut]| list.iter().map(|p| p.payout).collect::<Vec<_>>();
    let count = coins_to_count(d.service, &paid, &payouts(&near), &market);
    let mut all: Vec<PaidOut> = near;
    all.retain(|p| !count.contains(&p.payout.coin));
    for chain in CHAINS {
        let coins = on(chain, &count);
        if coins.is_empty() {
            continue;
        }
        if (readers.stopped)() {
            return None;
        }
        let around = PAYOUT_MATCH_AROUND as u64;
        let until = d.time + market.until as u64;
        let first = d.time.saturating_sub(around);
        match read.paid_out(chain, &coins, first, until).await {
            Some(list) => all.extend(list),
            None => not_read(&mut market.price, &coins),
        }
    }
    let payouts = payouts(&all);
    let named = payout_match(d.service, &paid, &payouts, &market)
        // The service moving its own coins is no customer's payout.
        .filter(|(i, _)| known(labels, &all[*i].to).is_none())
        // The service's own list gives that payment out another payment in.
        .filter(|(i, _)| {
            let deposit = (&d.asset, d.whole, d.time);
            !list.is_some_and(|l| made_for_another(l, deposit, (&all[*i].asset, all[*i].raw)))
        });
    let Some((i, chance)) = named else {
        return Some(nothing(read.unread));
    };
    let its = fit(d.service, &paid, &payouts, i, &market)?;
    Some(said(d, &all[i], chance, its, &read.unread))
}

fn nothing(unread: BTreeMap<Chain, String>) -> PayoutFound {
    match unread.into_values().next() {
        Some(reason) => PayoutFound::NotRead { reason },
        None => PayoutFound::Nothing,
    }
}

/// The part of `paid` that stands for the traced part of the payment in.
fn traced_part(paid: u128, d: &Deposit) -> u128 {
    if d.traced >= d.whole || d.whole == 0 {
        return paid;
    }
    ct_trace::account::allocate::mul_div(paid, d.traced, d.whole)
}

fn said(
    d: &Deposit,
    out: &PaidOut,
    chance: f64,
    fit: ct_heuristics::payout_match::Fit,
    unread: &BTreeMap<Chain, String>,
) -> PayoutFound {
    let service = d.service.name();
    let chain = out.asset.chain;
    // Rounded down: a chance is never said higher than it is, and never as certain.
    let percent = (chance * 100.0).floor().clamp(0.0, 99.0) as u8;
    let wallet = if (d.service, chain) == (SwapService::FixedFloat, Chain::Bitcoin) {
        // No list names it: the study behind the rule found it (ADR-0134).
        format!(
            "the address that made this payment is taken for {service}'s: thousands of its payments fit what was paid into {service} on other chains, and no list names it"
        )
    } else {
        format!(
            "{service} pays its customers on {} from the address that made this payment",
            chain.display_name()
        )
    };
    let mut evidence = vec![
        wallet,
        format!(
            "the payment is worth {:.2}% of what was paid in, by both coins' prices of that minute and with the network's fee added; {service} keeps a fixed share",
            fit.part * 100.0
        ),
        match fit.alike {
            0 => format!(
                "{service} made no other payment of about this size in {} in the hours around it",
                out.asset.symbol
            ),
            n => format!(
                "{service} made {n} other {} of about this size in {} in the hours around it",
                if n == 1 { "payment" } else { "payments" },
                out.asset.symbol
            ),
        },
        "no ledger joins the two payments, and the service has not confirmed it: only its records can"
            .into(),
        "this note changes no amount and no end".into(),
    ];
    if d.by_code {
        evidence.push(format!(
            "that the address paid in at is {service}'s is itself likely, not certain: its contract has the code of {service}'s deposit contracts"
        ));
    }
    for c in unread.keys() {
        evidence.push(format!(
            "{} was not read in full: the payment may have been made there, which the chance allows for",
            c.display_name()
        ));
    }
    PayoutFound::Named {
        chain,
        tx: out.tx.clone(),
        recipient: out.to.to_string(),
        asset: AssetView::from(&out.asset),
        amount: out.raw.to_string(),
        traced: traced_part(out.raw, d).to_string(),
        time: out.time,
        after: out.time as i64 - d.time as i64,
        percent,
        claim: Box::new(Claim::Inference {
            heuristic: PAYOUT_MATCH_HEURISTIC.into(),
            confidence: PAYOUT_MATCH_CONFIDENCE,
            evidence,
        }),
    }
}

/// The notes for the payments found, in their order. `now`: unix seconds.
pub(crate) async fn notes(
    readers: &Readers<'_>,
    labels: &LabelIndex,
    deposits: Vec<Deposit>,
    now: u64,
) -> Vec<PayoutMatchView> {
    let mut out = Vec::new();
    let mut days = listed::SavedDays::default();
    for d in deposits {
        let saved = days.around(readers, &d, now).await;
        let (list, silent) = (saved.list(), saved.silent(&d));
        let found = match listed::found(readers, list, &d, now).await {
            Some(found) => Some(found),
            None => by_amount(readers, labels, &d, list, now).await,
        };
        if (readers.stopped)() {
            break;
        }
        // Too soon while the list may still get the swap. A coin that only the list has and that
        // it is silent about: said too, with why.
        let found = listed::or_later(found, &saved, &d, now)
            .or_else(|| silent.is_some().then_some(PayoutFound::NotListed));
        let Some(found) = found else {
            continue;
        };
        let list_silent = silent.filter(|_| !matches!(found, PayoutFound::TooSoon { .. }));
        out.push(PayoutMatchView {
            service: d.service.name().into(),
            address: d.address.to_string(),
            deposit_tx: d.tx,
            time: d.time,
            asset: AssetView::from(&d.asset),
            amount: d.whole.to_string(),
            traced: d.traced.to_string(),
            leads: d.leads,
            found,
            list_silent,
        });
    }
    one_for_one(&mut out);
    out
}

/// One payment out, or one row of a service's list, answers one payment in. Where two payments
/// of the trace lead to the same one, nothing tells which it is: it is named for neither.
fn one_for_one(notes: &mut [PayoutMatchView]) {
    let key = |n: &PayoutMatchView| match &n.found {
        PayoutFound::Named {
            tx,
            recipient,
            amount,
            ..
        }
        | PayoutFound::Listed {
            paid:
                ListedPaid::Found {
                    tx,
                    recipient,
                    amount,
                    ..
                },
            ..
        } => Some(format!("{tx} {recipient} {amount}")),
        PayoutFound::Listed {
            coin,
            network,
            amount,
            created,
            ..
        } => Some(format!("{} {coin} {network} {amount} {created}", n.service)),
        _ => None,
    };
    let keys: Vec<Option<String>> = notes.iter().map(key).collect();
    for (n, k) in notes.iter_mut().zip(&keys) {
        if k.is_some() && keys.iter().filter(|other| *other == k).count() > 1 {
            n.found = PayoutFound::Nothing;
        }
    }
}

#[cfg(test)]
mod tests;

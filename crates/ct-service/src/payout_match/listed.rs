//! A payment into SideShift looked up by its exact amount in the service's own public list of
//! finished swaps, as this project saves it (ADR-0143, TRACING.md §4.11), and the payment out
//! that the row speaks of, read from its chain. Which row is this payment's is an inference; the
//! rule is `ct_heuristics::listed_swap`.

use std::time::Duration;

use ct_core::time::format_utc;
use ct_core::{Amount, Chain, Claim, ListedCoin, ListedSwap, SavedSwapList};
use ct_heuristics::listed_swap::{
    InList, PAYOUT_LISTED_AFTER, PAYOUT_LISTED_BEFORE, PAYOUT_LISTED_CONFIDENCE,
    PAYOUT_LISTED_DONE, PAYOUT_LISTED_HEURISTIC, PAYOUT_LISTED_PAID_WITHIN, in_list, is_listed,
    listed_coin, listed_over, paid_between,
};
use ct_heuristics::payout_match::SwapService;
use ct_providers::{Payment, PaymentsAsked, ProviderError, Side};

use super::{Deposit, Readers, no_reader, reason, traced_part};
use crate::views::{AssetView, ListSilent, ListedPaid, PayoutFound};

/// Seconds the saved list may trail the service: it is read about every half hour.
const LIST_TRAILS: u64 = 2_400;
/// A list last read longer ago than this is not being saved any more.
const STILL_SAVED: u64 = 3 * 3_600;

/// Longest wait for the saved list. It is a small plain file: a network that blocks its host
/// must not hold the trace up through every retry.
const LIST_WAIT: Duration = Duration::from_secs(10);

/// The saved days read for one trace, so that several payments ask once. One failure is the
/// answer for all of them.
#[derive(Default)]
pub(super) struct SavedDays {
    held: Vec<((u64, u64), SavedSwapList)>,
    failed: bool,
}

/// The saved list as it stands for one payment in.
pub(super) enum Saved<'a> {
    /// Not the list's business: another service or coin.
    NotAsked,
    /// Paid in less than an hour ago: not asked yet.
    TooEarly,
    NotRead,
    Held(&'a SavedSwapList),
}

impl SavedDays {
    /// The saved swaps around the deposit.
    pub(super) async fn around(
        &mut self,
        readers: &Readers<'_>,
        d: &Deposit,
        now: u64,
    ) -> Saved<'_> {
        let listed = d.service == SwapService::SideShift
            && is_listed(d.asset.chain, d.asset.contract.as_ref());
        let Some(saved) = readers.saved.filter(|_| listed) else {
            return Saved::NotAsked;
        };
        if now < d.time.saturating_add(PAYOUT_LISTED_DONE) {
            return Saved::TooEarly;
        }
        let day = |t: u64| t - t % 86_400;
        let from = day(d.time.saturating_sub(PAYOUT_LISTED_BEFORE));
        let to = day(d.time + PAYOUT_LISTED_AFTER);
        let at = self.held.iter().position(|(days, _)| *days == (from, to));
        if let Some(at) = at {
            return Saved::Held(&self.held[at].1);
        }
        if self.failed {
            return Saved::NotRead;
        }
        let why = match tokio::time::timeout(LIST_WAIT, saved.between(from, to)).await {
            Ok(Ok(list)) => {
                self.held.push(((from, to), list));
                return self
                    .held
                    .last()
                    .map_or(Saved::NotRead, |(_, l)| Saved::Held(l));
            }
            Ok(Err(e)) => e.to_string(),
            Err(_) => format!("no answer in {} seconds", LIST_WAIT.as_secs()),
        };
        tracing::warn!("SideShift's saved list of swaps not read: {why}");
        self.failed = true;
        Saved::NotRead
    }
}

impl<'a> Saved<'a> {
    pub(super) fn list(&self) -> Option<&'a SavedSwapList> {
        match self {
            Saved::Held(list) => Some(*list),
            _ => None,
        }
    }

    /// Why the list does not say what was paid out for the deposit; `None` where it does, or was
    /// not asked.
    pub(super) fn silent(&self, d: &Deposit) -> Option<ListSilent> {
        match self {
            Saved::NotAsked | Saved::TooEarly => None,
            Saved::NotRead => Some(ListSilent::NotRead),
            Saved::Held(list) => match in_list(list, &d.asset, d.whole, d.time) {
                InList::One(_) => None,
                InList::Several(_) => Some(ListSilent::Several),
                InList::None => Some(ListSilent::Absent),
                InList::NotHeld { .. } => Some(ListSilent::Hole),
            },
        }
    }
}

/// What the list says of the deposit, where one of its swaps is the only one that fits.
pub(super) async fn found(
    readers: &Readers<'_>,
    list: Option<&SavedSwapList>,
    d: &Deposit,
    now: u64,
) -> Option<PayoutFound> {
    let InList::One(swap) = in_list(list?, &d.asset, d.whole, d.time) else {
        return None;
    };
    let paid = paid(readers, swap, d, now).await;
    let claim = claim(d, swap, &paid);
    let out = &swap.paid_out;
    Some(PayoutFound::Listed {
        coin: out.coin.clone(),
        network: out.network.clone(),
        amount: out.amount.clone(),
        created: swap.created,
        over: Some(over(d, swap))
            .filter(|o| *o > 0)
            .map(|o| o.to_string()),
        paid,
        claim: Box::new(claim),
    })
}

/// `found`, or when to look again where nothing was found and the list may still get the swap.
pub(super) fn or_later(
    found: Option<PayoutFound>,
    saved: &Saved<'_>,
    d: &Deposit,
    now: u64,
) -> Option<PayoutFound> {
    let empty = matches!(
        found,
        None | Some(PayoutFound::Nothing | PayoutFound::NotRead { .. })
    );
    let soon = match saved {
        Saved::TooEarly => true,
        Saved::Held(l) => {
            let last = l.whole.iter().map(|(_, to)| *to).max().unwrap_or(0);
            in_list(l, &d.asset, d.whole, d.time) == InList::NotHeld { soon: true }
                && now.saturating_sub(last) < STILL_SAVED
        }
        Saved::NotAsked | Saved::NotRead => false,
    };
    if empty && soon {
        let from = (d.time + PAYOUT_LISTED_DONE).max(now) + LIST_TRAILS;
        return Some(PayoutFound::TooSoon { from });
    }
    found
}

/// The service's payments of exactly the listed amount, in the time after the deposit.
async fn paid(readers: &Readers<'_>, swap: &ListedSwap, d: &Deposit, now: u64) -> ListedPaid {
    let Some((chain, contract)) = listed_coin(&swap.paid_out) else {
        return ListedPaid::NotLookedFor;
    };
    let wallet = d.service.pays_from(chain);
    let Some(wallet) = wallet.and_then(|w| ct_core::Address::parse(chain, w).ok()) else {
        return ListedPaid::NotLookedFor;
    };
    let (from, to) = paid_between(swap, d.time);
    let asked = PaymentsAsked {
        address: wallet,
        side: Side::Out,
        other: None,
        coins: vec![contract],
        from,
        to: to.min(now).max(from),
    };
    let reader = readers.accounts.iter().find(|p| p.chain() == chain);
    let read = match reader {
        Some(r) => r.payments_between(&asked).await,
        None => Err(no_reader(chain)),
    };
    let not_read = |e: &ProviderError| ListedPaid::NotRead {
        reason: reason(e, chain),
    };
    let list = match read {
        Ok(list) if list.complete => list,
        Ok(_) => {
            return ListedPaid::NotRead {
                reason: "more payments than are read for one question".into(),
            };
        }
        Err(e) => return not_read(&e),
    };
    let exact = |p: &&Payment| swap.paid_out.units(p.asset.decimals) == Some(p.amount.raw);
    let mut fit: Vec<&Payment> = list.payments.iter().filter(exact).collect();
    match (fit.pop(), fit.len()) {
        (Some(p), 0) => ListedPaid::Found {
            chain,
            tx: p.tx_hash.clone(),
            recipient: p.to.to_string(),
            asset: AssetView::from(&p.asset),
            amount: p.amount.raw.to_string(),
            traced: traced_part(p.amount.raw, d).to_string(),
            time: p.time,
            after: p.time as i64 - d.time as i64,
        },
        (last, more) => ListedPaid::Unclear {
            chain,
            payments: (more + usize::from(last.is_some())) as u32,
        },
    }
}

/// Base units the listed amount lies above the payment.
fn over(d: &Deposit, swap: &ListedSwap) -> u128 {
    listed_over(&swap.paid_in, &d.asset, d.whole).unwrap_or(0)
}

/// "0.25 ETH on Base": a side of a listed swap in words.
fn said(of: &ListedCoin) -> String {
    let network = listed_coin(of).map_or(of.network.as_str(), |(c, _)| c.display_name());
    format!("{} {} on {network}", of.amount, of.coin)
}

fn claim(d: &Deposit, swap: &ListedSwap, paid: &ListedPaid) -> Claim {
    let service = d.service.name();
    let wallet = |chain: Chain| format!("{service}'s wallet on {}", chain.display_name());
    let hours = PAYOUT_LISTED_PAID_WITHIN / 3_600;
    let mut evidence = vec![
        format!(
            "{service}'s own public list of finished swaps has one of exactly {} from around that time, ordered on {}, and none that finished in the hour after the payment is missing from the list as OpenChainTrail's project saved it",
            said(&swap.paid_in),
            format_utc(swap.created)
        ),
        format!(
            "that list says {} was paid out for it",
            said(&swap.paid_out)
        ),
    ];
    if over(d, swap) > 0 {
        evidence.push(format!(
            "that amount is {} {} more than this payment: on Tron the list counts what lay at the address already, where {service} leaves a trace behind and strangers send tiny amounts",
            Amount::new(over(d, swap), d.asset.decimals),
            d.asset.symbol
        ));
    }
    match paid {
        ListedPaid::Found { chain, .. } => evidence.push(format!(
            "{} made one payment of exactly that amount in the {hours} hours after, and it is this one",
            wallet(*chain)
        )),
        ListedPaid::Unclear { chain, payments: 0 } => evidence.push(format!(
            "{} made no payment of exactly that amount in the {hours} hours after: it may have been paid from another one",
            wallet(*chain)
        )),
        ListedPaid::Unclear { chain, payments } => evidence.push(format!(
            "{} made {payments} payments of exactly that amount in the {hours} hours after, so which one it was cannot be told",
            wallet(*chain)
        )),
        ListedPaid::NotLookedFor | ListedPaid::NotRead { .. } => {}
    }
    evidence.push(
        "the list names no address and no transaction: that this swap is this payment's follows from the exact amount and the time only"
            .into(),
    );
    evidence.push("this note changes no amount and no end".into());
    if d.by_code {
        evidence.push(format!(
            "that the address paid in at is {service}'s is itself likely, not certain: its contract has the code of {service}'s deposit contracts"
        ));
    }
    Claim::Inference {
        heuristic: PAYOUT_LISTED_HEURISTIC.into(),
        confidence: PAYOUT_LISTED_CONFIDENCE,
        evidence,
    }
}

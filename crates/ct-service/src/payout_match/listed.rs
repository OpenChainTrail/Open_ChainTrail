//! A payment into SideShift looked up by its exact amount in the service's own public list of
//! finished swaps, as this project saves it (ADR-0143, TRACING.md §4.11), and the payment out
//! that the row speaks of, read from its chain. Which row is this payment's is an inference; the
//! rule is `ct_heuristics::listed_swap`.

use ct_core::time::format_utc;
use ct_core::{Chain, Claim, ListedCoin, ListedSwap, SavedSwapList};
use ct_heuristics::listed_swap::{
    InList, PAYOUT_LISTED_AFTER, PAYOUT_LISTED_BEFORE, PAYOUT_LISTED_CONFIDENCE,
    PAYOUT_LISTED_DONE, PAYOUT_LISTED_HEURISTIC, PAYOUT_LISTED_PAID_WITHIN, in_list, listed_coin,
    paid_between,
};
use ct_heuristics::payout_match::SwapService;
use ct_providers::{Payment, PaymentsAsked, ProviderError, Side};

use super::{Deposit, Readers, no_reader, reason, traced_part};
use crate::views::{AssetView, ListedPaid, PayoutFound};

/// Seconds the saved list may trail the service: it is read about every half hour.
const LIST_TRAILS: u64 = 2_400;
/// A list last read longer ago than this is not being saved any more.
const STILL_SAVED: u64 = 3 * 3_600;

/// The saved swaps around the deposit. `None`: not of this service, too early, or not read.
pub(super) async fn held(readers: &Readers<'_>, d: &Deposit, now: u64) -> Option<SavedSwapList> {
    let saved = readers
        .saved
        .filter(|_| d.service == SwapService::SideShift)?;
    if now < d.time.saturating_add(PAYOUT_LISTED_DONE) {
        return None;
    }
    let first = d.time.saturating_sub(PAYOUT_LISTED_BEFORE);
    match saved.between(first, d.time + PAYOUT_LISTED_AFTER).await {
        Ok(list) => Some(list),
        Err(e) => {
            tracing::warn!("SideShift's saved list of swaps not read: {e}");
            None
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
        paid,
        claim: Box::new(claim),
    })
}

/// `found`, or when to look again where nothing was found and the list may still get the swap.
pub(super) fn or_later(
    found: Option<PayoutFound>,
    list: Option<&SavedSwapList>,
    d: &Deposit,
    now: u64,
) -> Option<PayoutFound> {
    let empty = matches!(
        found,
        None | Some(PayoutFound::Nothing | PayoutFound::NotRead { .. })
    );
    let soon = list.is_some_and(|l| {
        let last = l.whole.iter().map(|(_, to)| *to).max().unwrap_or(0);
        in_list(l, &d.asset, d.whole, d.time) == InList::NotHeld { soon: true }
            && now.saturating_sub(last) < STILL_SAVED
    });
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
            "{service}'s own public list of finished swaps has one of exactly {} from around that time, ordered on {}, and none that finished in the hour after the payment is missing from the list as ChainTrail's project saved it",
            said(&swap.paid_in),
            format_utc(swap.created)
        ),
        format!(
            "that list says {} was paid out for it",
            said(&swap.paid_out)
        ),
    ];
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

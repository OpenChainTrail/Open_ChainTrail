//! Look-alike addresses (address poisoning) as the UI shows them (ADR-0059, TRACING.md §4.6).
//!
//! The shared characters and the movements named are facts; that one address was made to be
//! mistaken for the other is an inference, Low, and worded "possibly" wherever it is shown.

use ct_core::{AccountTx, Address, Claim, Transfer};
use ct_heuristics::lookalike::{
    LOOKALIKE_CONFIDENCE, LOOKALIKE_HEURISTIC, LookAlike, Seen, lookalikes,
};
use ct_providers::AccountProvider;
use ct_trace::account::AccountSeed;
use ct_trace::rules::SEED_LOOKALIKE_PAGES;

use crate::date;
use crate::views::{AssetView, LookalikeSeenView, LookalikeView};

fn seen_view(s: &Seen) -> LookalikeSeenView {
    LookalikeSeenView {
        tx_hash: s.tx_hash.clone(),
        time: s.time,
        incoming: s.incoming,
        asset: AssetView::from(&s.asset),
        amount: s.amount,
    }
}

/// What every address of the chain starts with, left out of the count.
fn lead(a: &Address) -> &'static str {
    if a.chain().is_evm() { "0x" } else { "T" }
}

/// "the same first 4 and last 6 characters"; "the same last 4 characters" when no start is shared.
fn shared_text(start: usize, end: usize) -> String {
    match start {
        0 => format!("the same last {end} characters"),
        1 => format!("the same first character and last {end} characters"),
        _ => format!("the same first {start} and last {end} characters"),
    }
}

pub(crate) fn view(wallet: &Address, f: &LookAlike) -> LookalikeView {
    let like_is_wallet = &f.earlier == wallet;
    let mut evidence = vec![format!(
        "{} and {} have {} after \"{}\"",
        f.later,
        f.earlier,
        shared_text(f.shared_start, f.shared_end),
        lead(&f.later)
    )];
    evidence.push(match &f.earlier_first {
        Some(e) => format!(
            "among the movements of {wallet} that were read, {} appears first on {} and {} on {}",
            f.earlier,
            date(e.time),
            f.later,
            date(f.later_first.time)
        ),
        None => format!(
            "{} is the wallet itself; {} first appears in its movements on {}",
            f.earlier,
            f.later,
            date(f.later_first.time)
        ),
    });
    evidence.push(
        "two addresses rarely agree in that many characters by chance; a copy made to be mistaken for the \
         other is one explanation, one owner choosing similar addresses is another"
            .into(),
    );
    LookalikeView {
        wallet: wallet.to_string(),
        address: f.later.to_string(),
        like: f.earlier.to_string(),
        like_is_wallet,
        shared_start: f.shared_start as u32,
        shared_end: f.shared_end as u32,
        first_seen: seen_view(&f.later_first),
        like_first_seen: f.earlier_first.as_ref().map(seen_view),
        paid: f.paid_later as u32,
        first_paid: f.first_paid_later.as_ref().map(seen_view),
        claim: Claim::Inference {
            heuristic: LOOKALIKE_HEURISTIC.into(),
            confidence: LOOKALIKE_CONFIDENCE,
            evidence,
        },
    }
}

/// Look-alike pairs among the counterparties of one page of an address's activity.
pub(crate) fn on_page(wallet: &Address, transfers: &[Transfer]) -> Vec<LookalikeView> {
    lookalikes(wallet, transfers)
        .iter()
        .map(|f| view(wallet, f))
        .collect()
}

/// The one address that paid `seed.to` the seed asset in the seed transaction; `None` when
/// several did, or the address paid itself.
fn payer(tx: &AccountTx, seed: &AccountSeed) -> Option<Address> {
    let mut from = tx
        .transfers
        .iter()
        .filter(|t| t.to == seed.to && t.asset.contract == seed.token)
        .map(|t| &t.from);
    let first = from.next()?;
    (from.all(|f| f == first) && first != &seed.to).then(|| first.clone())
}

/// Whether the address a trace starts at looks like another address its payer dealt with
/// earlier (ADR-0059): the payer's recent activity is read, up to [`SEED_LOOKALIKE_PAGES`]
/// pages and never past `as_of`, and each transaction the answer names is read through
/// `provider` (the trace's recorder), so it is kept with the trace's facts and checked by
/// "Verify facts". Any failed read gives `None`: nothing is said then, and nothing said
/// means nothing was established either way.
pub(crate) async fn at_seed(
    provider: &dyn AccountProvider,
    seed: &AccountSeed,
    as_of: Option<u64>,
) -> Option<LookalikeView> {
    let warn = |what: &str, e: &dyn std::fmt::Display| {
        tracing::warn!(
            "look-alike check: {what} not read: {}",
            ct_providers::redact_ids(&e.to_string())
        );
    };
    let tx = provider
        .tx(&seed.tx_hash)
        .await
        .map_err(|e| warn("the start", &e))
        .ok()?;
    let payer = payer(&tx, seed)?;
    let mut transfers = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..SEED_LOOKALIKE_PAGES {
        let page = provider
            .recent(&payer, cursor.as_deref())
            .await
            .map_err(|e| warn("the payer's activity", &e))
            .ok()?;
        transfers.extend(
            page.transfers
                .into_iter()
                .filter(|t| as_of.is_none_or(|h| t.block_height <= h)),
        );
        match page.next {
            Some(n) => cursor = Some(n),
            None => break,
        }
    }
    let found = lookalikes(&payer, &transfers)
        .into_iter()
        .find(|f| f.later == seed.to)?;
    // The transactions named are read like the trace's own, so they are in its record.
    for s in [Some(&found.later_first), found.earlier_first.as_ref()]
        .into_iter()
        .flatten()
    {
        if s.tx_hash != seed.tx_hash {
            provider
                .tx(&s.tx_hash)
                .await
                .map_err(|e| warn("a transaction it names", &e))
                .ok()?;
        }
    }
    Some(view(&payer, &found))
}

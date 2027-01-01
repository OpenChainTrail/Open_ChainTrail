//! Whose customer's deposit address an account without a name likely is, read and said on the
//! address page (ADR-0190, TRACING.md §4.16). The rule is `ct_heuristics::whose`.

use ct_core::{Address, Asset, Chain, Confidence, EntityCategory, Transfer};
use ct_heuristics::pays_into::{DEPOSIT_ROLE_WORDS, without_wallet_number};
use ct_heuristics::whose::{Coin, Movement, WHOSE_PAGES, whose};
use ct_labels::LabelIndex;
use ct_providers::AccountProvider;

use crate::error::Result;
use crate::views::WhoseView;

/// The chains it was measured on: on any other nothing is read or said.
fn measured(chain: Chain) -> bool {
    chain == Chain::Ethereum
}

/// A service people hold an account at.
fn has_customers(c: EntityCategory) -> bool {
    matches!(
        c,
        EntityCategory::Exchange
            | EntityCategory::SwapService
            | EntityCategory::PaymentProcessor
            | EntityCategory::WalletService
            | EntityCategory::Gambling
    )
}

/// A service by name, and what kind it is.
type Service = (String, EntityCategory);

/// The service whose own wallet `address` is, by every label of Medium or more it has: all must
/// name that one, and none may call it a customer's deposit address, which is what the customers
/// themselves pay into.
fn own_wallet(labels: &LabelIndex, address: &Address) -> Option<Service> {
    let mut found: Option<Service> = None;
    for l in labels.all(address) {
        if l.confidence < Confidence::Medium {
            continue;
        }
        let role = l.role.as_deref().unwrap_or_default().to_ascii_lowercase();
        // "wallet that empties customers' deposit addresses" is the service's. A bridge is paid
        // from people's own wallets, so paying it says nothing of whose the payer is.
        if !has_customers(l.category)
            || role.contains("bridge")
            || role.contains(DEPOSIT_ROLE_WORDS) && !role.starts_with("wallet")
        {
            return None;
        }
        let name = without_wallet_number(&l.entity);
        match &found {
            None if !name.is_empty() => found = Some((name.to_string(), l.category)),
            Some((n, _)) if n == name => {}
            _ => return None,
        }
    }
    found
}

/// The coin a movement is of, where its worth is known: anyone can make a token that seems to
/// leave an address.
fn coin(asset: &Asset, dollars: &[Asset]) -> Option<Coin> {
    match &asset.contract {
        None => Some(Coin::Native),
        Some(c) => dollars
            .iter()
            .position(|d| d.contract.as_ref() == Some(c))
            .map(Coin::Dollar),
    }
}

/// What the address page says of `address`; `None`: unknown. Labels of its own are not looked at.
pub(crate) async fn read(
    p: &dyn AccountProvider,
    labels: &LabelIndex,
    address: &Address,
) -> Result<Option<WhoseView>> {
    if !measured(p.chain()) {
        return Ok(None);
    }
    let dollars: Vec<Asset> = Asset::well_known_tokens()
        .into_iter()
        .filter(|a| a.chain == p.chain())
        .collect();
    let mut newest: Vec<Transfer> = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..WHOSE_PAGES {
        let page = p.recent(address, cursor.as_deref()).await?;
        newest.extend(page.transfers);
        cursor = page.next;
        // A page that rules it out is enough; one that allows it is not.
        if cursor.is_none() || judge(labels, address, &newest, &dollars).is_none() {
            break;
        }
    }
    let found = judge(labels, address, &newest, &dollars);
    // A contract speaks for itself, by its code (ADR-0127): only an account signs for itself. It is
    // one request, where the facts that say the same take several seconds.
    if found.is_none() || p.own_signature(address).await?.is_none() {
        return Ok(None);
    }
    Ok(found)
}

fn judge(
    labels: &LabelIndex,
    address: &Address,
    newest: &[Transfer],
    dollars: &[Asset],
) -> Option<WhoseView> {
    let mut seen: Vec<(Coin, bool, u128, Option<Service>)> = Vec::new();
    for t in newest.iter().rev().filter(|t| t.from != t.to) {
        let out = &t.from == address;
        if let Some(coin) = coin(&t.asset, dollars) {
            let other = if out { &t.to } else { &t.from };
            seen.push((coin, out, t.amount.raw, own_wallet(labels, other)));
        }
    }
    let moves: Vec<Movement<'_>> = seen
        .iter()
        .map(|(coin, out, amount, service)| Movement {
            coin: *coin,
            out: *out,
            amount: *amount,
            service: service.as_ref().map(|s| s.0.as_str()),
        })
        .collect();
    let found = whose(&moves)?;
    let category = seen
        .iter()
        .filter_map(|m| m.3.as_ref())
        .find(|s| s.0 == found.service)?
        .1;
    Some(WhoseView {
        entity: found.service.to_string(),
        category,
        confidence: found.confidence,
    })
}

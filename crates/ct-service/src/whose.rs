//! Whose customer's deposit address an account without a name likely is, read and said on the
//! address page (ADR-0190, TRACING.md §4.16). The rule is `ct_heuristics::whose`.

use ct_core::{Address, Asset, Chain, Confidence, EntityCategory, Transfer};
use ct_heuristics::pays_into::{DEPOSIT_ROLE_WORDS, without_wallet_number};
use ct_heuristics::whose::{Coin, Movement, WHOSE_FORWARDERS, WHOSE_PAGES, whose};
use ct_labels::{LabelIndex, only_deposit_addresses_pay};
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

/// What the labels say of a wallet of a service.
#[derive(Clone)]
struct Service {
    /// The name as shown.
    name: String,
    category: EntityCategory,
    /// A label of Medium or more says it. Else it counts only beside a wallet of the same name
    /// that one does.
    sure: bool,
}

/// A name without what lists add to it: "Huobi (HTX)", "Huobi 12" and "Huobi" are one service, and
/// so are "Coinbase: Miscellaneous" and "Coinbase".
fn plain_name(entity: &str) -> &str {
    let cut = entity.find(" (").or_else(|| entity.find(": "));
    without_wallet_number(cut.map_or(entity, |i| &entity[..i]))
}

/// A role that says people or their deposit addresses are on the other side of it, not the service.
fn of_a_customer(role: &str) -> bool {
    role.contains("bridge")
        || role.contains(DEPOSIT_ROLE_WORDS)
            // "wallet that empties customers' deposit addresses" is the service's.
            && !(role.starts_with("wallet") || role.starts_with("treasury"))
}

/// The service whose own wallet `address` is, by its labels: all of Medium or more must name that
/// one, and none may call it a customer's deposit address, which is what the customers themselves
/// pay into, or a bridge, which people pay from their own wallets. Without one of Medium, the Low
/// ones are asked the same way.
fn own_wallet(labels: &LabelIndex, address: &Address) -> Option<Service> {
    let all = labels.all(address);
    let sure = all.iter().any(|l| l.confidence >= Confidence::Medium);
    let mut found: Option<(Service, Confidence)> = None;
    for l in all {
        if sure && l.confidence < Confidence::Medium {
            continue;
        }
        let role = l.role.as_deref().unwrap_or_default().to_ascii_lowercase();
        let name = plain_name(&l.entity);
        if !has_customers(l.category) || of_a_customer(&role) || name.is_empty() {
            return None;
        }
        if found
            .as_ref()
            .is_some_and(|(f, _)| plain_name(&f.name) != name)
        {
            return None;
        }
        if found.as_ref().is_none_or(|(_, c)| *c < l.confidence) {
            let service = Service {
                name: without_wallet_number(&l.entity).to_string(),
                category: l.category,
                sure,
            };
            found = Some((service, l.confidence));
        }
    }
    found.map(|f| f.0)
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
    // one request, where the facts that say the same take several seconds. The one kind of contract
    // that is named here can do nothing but hand on.
    let Some(mut found) = found else {
        return Ok(None);
    };
    if p.own_signature(address).await?.is_none() {
        let code = p.contract_code(address).await?;
        if !code.is_some_and(|c| WHOSE_FORWARDERS.contains(&c.as_str())) {
            return Ok(None);
        }
        found.confidence = Confidence::Medium;
    }
    Ok(Some(found))
}

fn judge(
    labels: &LabelIndex,
    address: &Address,
    newest: &[Transfer],
    dollars: &[Asset],
) -> Option<WhoseView> {
    let mut seen: Vec<(Coin, bool, u128, Option<Service>, bool)> = Vec::new();
    for t in newest.iter().rev().filter(|t| t.from != t.to) {
        let out = &t.from == address;
        if let Some(coin) = coin(&t.asset, dollars) {
            let other = if out { &t.to } else { &t.from };
            let alone = out && only_deposit_addresses_pay(other);
            seen.push((coin, out, t.amount.raw, own_wallet(labels, other), alone));
        }
    }
    // Labels spell one service in several ways; the payments are compared by its plain name.
    let sure: Vec<String> = seen
        .iter()
        .filter_map(|m| m.3.as_ref().filter(|s| s.sure))
        .map(|s| plain_name(&s.name).to_string())
        .collect();
    let moves: Vec<Movement<'_>> = seen
        .iter()
        .map(|(coin, out, amount, service, alone)| Movement {
            coin: *coin,
            out: *out,
            amount: *amount,
            service: service
                .as_ref()
                .map(|s| plain_name(&s.name))
                .filter(|n| sure.iter().any(|s| s == n)),
            only_deposits_pay_it: *alone,
        })
        .collect();
    let found = whose(&moves)?;
    let service = seen
        .iter()
        .filter_map(|m| m.3.as_ref())
        .find(|s| s.sure && plain_name(&s.name) == found.service)?;
    Some(WhoseView {
        entity: service.name.clone(),
        category: service.category,
        confidence: found.confidence,
    })
}

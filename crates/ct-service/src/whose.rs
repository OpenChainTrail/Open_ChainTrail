//! Whose an account without a name likely is, read and said on the address page: a customer's
//! deposit address at a service (ADR-0190, TRACING.md §4.16, `ct_heuristics::whose`), else a
//! company's own wallet (ADR-0197, §4.17, `ct_heuristics::own_wallet`).

use std::collections::{BTreeSet, HashMap};

use ct_core::{Address, Asset, Chain, Confidence, EntityCategory, Transfer};
use ct_heuristics::own_wallet::{
    Flow, OWN_PAYER_PAYMENTS, OWN_PAYMENTS_READ, Payer, counts_as_payer, payers_to_ask,
    rough_worth, whose_own,
};
use ct_heuristics::pays_into::{DEPOSIT_ROLE_WORDS, without_wallet_number};
use ct_heuristics::whose::{Coin, Movement, WHOSE_FORWARDERS, WHOSE_PAGES, whose};
use ct_labels::{LabelIndex, only_deposit_addresses_pay};
use ct_providers::{AccountProvider, Paid};
use futures_util::future::try_join_all;

use crate::error::Result;
use crate::views::{WhoseKind, WhoseView};

/// The chains the deposit addresses were measured on: on any other nothing is read or said. Companies'
/// own wallets were on Ethereum only.
fn measured(chain: Chain) -> bool {
    matches!(chain, Chain::Ethereum | Chain::Arbitrum | Chain::Base)
}

/// Tether's token on Arbitrum One, which is not among the tokens the traces know.
const ARBITRUM_USDT: &str = "0xfd086bc7cd5c481dcc9c85ebe478a1c0b69fcbb9";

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
/// so are "Coinbase: Miscellaneous" and "Coinbase", "Kuna.io" and "Kuna".
fn plain_name(entity: &str) -> &str {
    let cut = entity.find(" (").or_else(|| entity.find(": "));
    let name = without_wallet_number(cut.map_or(entity, |i| &entity[..i]));
    [".com", ".io", ".net", ".org"]
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name)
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

/// The company whose own wallet an address surely is, by its labels. Swap services are left out: they
/// trade at exchanges and hold deposit addresses there, and people pay them from their own wallets. So is
/// a wallet that is one of two companies', as "HitBTC or Changelly" says.
fn company(labels: &LabelIndex, address: &Address) -> Option<Service> {
    own_wallet(labels, address)
        .filter(|s| s.sure && s.category != EntityCategory::SwapService && !s.name.contains(" or "))
}

/// The coin a movement is of, where its worth is known: anyone can make a token that seems to
/// leave an address.
fn coin(contract: Option<&Address>, dollars: &[Asset]) -> Option<Coin> {
    match contract {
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
    let mut dollars: Vec<Asset> = Asset::well_known_tokens()
        .into_iter()
        .filter(|a| a.chain == p.chain())
        .collect();
    if let (Chain::Arbitrum, Ok(c)) = (p.chain(), Address::parse(Chain::Arbitrum, ARBITRUM_USDT)) {
        dollars.push(Asset::token(Chain::Arbitrum, c, "USDT", 6));
    }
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
        if p.chain() != Chain::Ethereum {
            return Ok(None);
        }
        return company_wallet(p, labels, address, &dollars).await;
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

/// A payment by whom it was made or whom it went to, its coin and its amount.
type Seen = (Address, Coin, u128);

/// The company whose own wallet `address` likely is (§4.17). `None`: unknown.
async fn company_wallet(
    p: &dyn AccountProvider,
    labels: &LabelIndex,
    address: &Address,
    dollars: &[Asset],
) -> Result<Option<WhoseView>> {
    let tokens: Vec<Address> = dollars.iter().filter_map(|d| d.contract.clone()).collect();
    let read = async |of: &Address, out: bool, rows: usize| -> Result<Vec<Seen>> {
        let paid = p.newest_paid(of, out, &tokens, rows).await?;
        Ok(paid
            .into_iter()
            .filter(|x: &Paid| x.other != *of)
            .filter_map(|x| Some((x.other, coin(x.contract.as_ref(), dollars)?, x.raw)))
            .collect())
    };
    let come = read(address, false, OWN_PAYMENTS_READ).await?;
    let mut payers: Vec<Address> = Vec::new();
    let mut met: BTreeSet<&str> = BTreeSet::new();
    for (who, coin, raw) in &come {
        if counts_as_payer(*coin, *raw) && met.insert(who.as_str()) {
            payers.push(who.clone());
        }
    }
    let asked = payers_to_ask(&payers);
    let out = read(address, true, OWN_PAYMENTS_READ).await?;
    // A contract's payments are its code's doing, not its company's.
    if out.is_empty() || p.own_signature(address).await?.is_none() {
        return Ok(None);
    }
    // A payer with a name of its own is no customer's deposit address.
    let nameless = asked.iter().filter(|a| company(labels, a).is_none());
    let paid = try_join_all(nameless.map(|a| read(a, true, OWN_PAYER_PAYMENTS))).await?;

    let mut names: HashMap<&Address, Service> = HashMap::new();
    for (a, ..) in come.iter().chain(&out).chain(paid.iter().flatten()) {
        if a != address
            && !names.contains_key(a)
            && let Some(s) = company(labels, a)
        {
            names.insert(a, s);
        }
    }
    let name = |a: &Address| names.get(a).map(|s| plain_name(&s.name));
    let by: Vec<Payer<'_>> = paid
        .iter()
        .map(|list| {
            let to: BTreeSet<&Address> = list.iter().map(|x| &x.0).collect();
            Payer {
                paid: to.len(),
                companies: to.into_iter().filter_map(name).collect(),
            }
        })
        .collect();
    let flow = |x| {
        let (a, c, raw): &Seen = x;
        Flow {
            other: a.as_str(),
            worth: rough_worth(*c, *raw),
            company: name(a),
        }
    };
    let out: Vec<Flow<'_>> = out.iter().map(flow).collect();
    let come: Vec<Flow<'_>> = come.iter().map(flow).collect();
    let service = |n: &str| names.values().find(|s| plain_name(&s.name) == n);
    let found = whose_own(&by, &out, &come, |n| {
        service(n).is_some_and(|s| s.category == EntityCategory::Exchange)
    });
    Ok(found.and_then(|own| {
        let s = service(own.company)?;
        Some(WhoseView {
            entity: s.name.clone(),
            kind: if own.or_deposit {
                WhoseKind::Address
            } else {
                WhoseKind::Wallet
            },
            category: s.category,
            confidence: Confidence::Medium,
        })
    }))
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
        if let Some(coin) = coin(t.asset.contract.as_ref(), dollars) {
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
        kind: WhoseKind::Deposit,
        category: service.category,
        confidence: found.confidence,
    })
}

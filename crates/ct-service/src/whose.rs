//! Whose an account without a name likely is, read and said on the address page: a customer's
//! deposit address at a service (ADR-0190, TRACING.md §4.16, `ct_heuristics::whose`), else a
//! company's own wallet (ADR-0197, §4.17, `ct_heuristics::own_wallet`).

use std::collections::{BTreeSet, HashMap};

use ct_core::{Address, Asset, Chain, Confidence, EntityCategory};
use ct_heuristics::own_wallet::{
    Flow, OWN_PAYER_PAYMENTS, OWN_PAYMENTS_READ, Payer, counts_as_payer, payers_to_ask,
    rough_worth, whose_own,
};
use ct_heuristics::pays_into::{DEPOSIT_ROLE_WORDS, without_wallet_number};
use ct_heuristics::whose::{
    Coin, Movement, WHOSE_FORWARDERS, WHOSE_PAYMENTS_READ, WHOSE_PAYMENTS_READ_TRON,
    WHOSE_TOKENS_ASKED, WHOSE_WALLETS_PAID_MOST, filled_by_the_service, whose, whose_by_tokens,
};
use ct_labels::{LabelIndex, only_deposit_addresses_pay};
use ct_providers::{AccountProvider, Paid};
use futures_util::future::{try_join, try_join_all};

use crate::error::Result;
use crate::views::{WhoseKind, WhoseView};

/// The chains this was measured on: on any other nothing is read or said.
fn measured(chain: Chain) -> bool {
    matches!(
        chain,
        Chain::Ethereum | Chain::Arbitrum | Chain::Base | Chain::Tron
    )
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
    /// Its label says customers' deposits are collected in it.
    collects: bool,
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
    let mut collects = false;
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
        collects |= role.contains(COLLECTS_WORDS);
        if found.as_ref().is_none_or(|(_, c)| *c < l.confidence) {
            let service = Service {
                name: without_wallet_number(&l.entity).to_string(),
                category: l.category,
                sure,
                collects: false,
            };
            found = Some((service, l.confidence));
        }
    }
    found.map(|f| Service { collects, ..f.0 })
}

/// How a role says that customers' deposits are collected in a wallet.
const COLLECTS_WORDS: &str = "collects customers' dep";

/// The service a payment of a deposit address into `address` speaks for. People pay a swap service's
/// wallet, or one that is one of two companies', from their own wallets too: such a wallet counts only
/// where deposit addresses alone pay it.
fn collected_by(labels: &LabelIndex, address: &Address) -> Option<Service> {
    own_wallet(labels, address).filter(|s| {
        (s.category != EntityCategory::SwapService && !s.name.contains(" or "))
            || s.collects
            || only_deposit_addresses_pay(address)
    })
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
    let tron = p.chain() == Chain::Tron;
    let mut dollars: Vec<Asset> = Asset::well_known_tokens()
        .into_iter()
        .filter(|a| a.chain == p.chain() && (!tron || a.symbol == "USDT"))
        .collect();
    if let (Chain::Arbitrum, Ok(c)) = (p.chain(), Address::parse(Chain::Arbitrum, ARBITRUM_USDT)) {
        dollars.push(Asset::token(Chain::Arbitrum, c, "USDT", 6));
    }
    let found = deposit(p, labels, address, &dollars).await?;
    // A contract speaks for itself, by its code (ADR-0127): only an account signs for itself. It is
    // one request, where the facts that say the same take several seconds. The one kind of contract
    // that is named here can do nothing but hand on.
    // On Tron a service moves coins out of deposit addresses with its own keys or a contract's: it was measured
    // without that question, and a company's own wallet was not measured.
    if tron {
        return Ok(found);
    }
    let Some(mut found) = found else {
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
    if !matches!(p.chain(), Chain::Ethereum | Chain::Arbitrum | Chain::Base) {
        return Ok(None); // not measured
    }
    let tokens: Vec<Address> = dollars.iter().filter_map(|d| d.contract.clone()).collect();
    let read = async |of: &Address, out: bool, rows: usize| -> Result<Vec<Seen>> {
        let paid = p.newest_paid(of, out, &tokens, rows, false).await?;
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

/// The service whose customer's deposit address `address` likely is (§4.16). `None`: unknown.
async fn deposit(
    p: &dyn AccountProvider,
    labels: &LabelIndex,
    address: &Address,
    dollars: &[Asset],
) -> Result<Option<WhoseView>> {
    let tokens: Vec<Address> = dollars.iter().filter_map(|d| d.contract.clone()).collect();
    let tron = p.chain() == Chain::Tron;
    let rows = if tron {
        WHOSE_PAYMENTS_READ_TRON
    } else {
        WHOSE_PAYMENTS_READ
    };
    let read = |out| p.newest_paid(address, out, &tokens, rows, true);
    let (come, out) = try_join(read(false), read(true)).await?;
    // A list cut short says nothing of the time before it: the block it ends in may be cut too.
    let from = [&come, &out]
        .into_iter()
        .filter(|l| l.len() >= rows)
        .filter_map(|l| l.last().map(|x| x.when + 1))
        .max()
        .unwrap_or(0);
    let mut seen: Vec<(u64, bool, Coin, &Paid)> = Vec::new();
    for (out, list) in [(false, &come), (true, &out)] {
        for x in list.iter().rev() {
            if x.when >= from
                && x.other != *address
                && let Some(coin) = coin(x.contract.as_ref(), dollars)
            {
                seen.push((x.when, out, coin, x));
            }
        }
    }
    // What came in a block came before what left in it: money can't be handed on before.
    seen.sort_by_key(|m| (m.0, m.1));
    let mut names: HashMap<&Address, Option<Service>> = HashMap::new();
    for (.., x) in &seen {
        names
            .entry(&x.other)
            .or_insert_with(|| collected_by(labels, &x.other));
    }
    let moves: Vec<Movement<'_>> = seen
        .iter()
        .map(|&(_, out, coin, x)| {
            let service = names[&x.other].as_ref();
            Movement {
                coin,
                out,
                amount: x.raw,
                service: service.map(|s| plain_name(&s.name)),
                sure: service.is_some_and(|s| s.sure),
                only_deposits_pay_it: out && only_deposit_addresses_pay(&x.other),
            }
        })
        .collect();
    let of_coins = whose(&moves);
    let paid: BTreeSet<&Address> = (seen.iter().filter(|m| m.1)).map(|m| &m.3.other).collect();
    let kind = |service: &str| {
        if paid.len() > WHOSE_WALLETS_PAID_MOST || filled_by_the_service(&moves, service) {
            WhoseKind::Address
        } else {
            WhoseKind::Deposit
        }
    };
    let said = |service: &str, confidence| {
        let s = (names.values().flatten())
            .filter(|s| plain_name(&s.name) == service)
            .max_by_key(|s| s.sure)?;
        Some(view(s, kind(service), confidence))
    };
    if let Some(w) = of_coins.as_ref().filter(|w| !w.by_low_names) {
        return Ok(said(w.service, w.confidence));
    }
    if tron {
        return Ok(of_coins.and_then(|w| said(w.service, w.confidence)));
    }
    // Nothing known of its ether and dollars: the other tokens it moved itself.
    let mut called = p.contracts_called(address, WHOSE_PAYMENTS_READ).await?;
    called.retain(|c| !tokens.contains(c));
    called.truncate(WHOSE_TOKENS_ASKED);
    if !called.is_empty() {
        let paid = p
            .newest_paid(address, true, &called, WHOSE_PAYMENTS_READ, false)
            .await?;
        let to: Vec<Option<Service>> = (paid.iter())
            .filter(|x| x.contract.is_some() && x.other != *address)
            .map(|x| collected_by(labels, &x.other).filter(|s| s.sure))
            .collect();
        let by: Vec<Option<&str>> = (to.iter())
            .map(|s| s.as_ref().map(|s| plain_name(&s.name)))
            .collect();
        if let Some(w) = whose_by_tokens(&by, &moves) {
            let s = (to.iter().flatten()).find(|s| plain_name(&s.name) == w.service);
            return Ok(s.map(|s| view(s, kind(w.service), w.confidence)));
        }
    }
    Ok(of_coins.and_then(|w| said(w.service, w.confidence)))
}

fn view(s: &Service, kind: WhoseKind, confidence: Confidence) -> WhoseView {
    WhoseView {
        entity: s.name.clone(),
        kind,
        category: s.category,
        confidence,
    }
}

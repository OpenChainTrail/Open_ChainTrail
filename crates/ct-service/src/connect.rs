//! "Are these wallets connected?": a handful of Bitcoin addresses compared (ADR-0115,
//! TRACING.md §3.5).
//!
//! The rules are `ct_heuristics::btc::connect`; this reads what they need (each address's
//! history, and that of the quiet addresses several of them used) and says what was found,
//! what was looked at and set aside with the reason, and what was not read. A group is the
//! app's own conclusion and names nobody; that no link was found is never said as "not
//! connected".

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

use ct_core::{Address, Chain, Claim, Confidence, LabelLookup, UtxoTx};
use ct_heuristics::btc::connect::{
    self, CONNECT_MANY_EMPTIED, CONNECT_QUIET_MAX_TXS, JointKind, Known, Link, LinkKind, Met,
};
use ct_heuristics::btc::{deposit_forwarding, service_from_summary};
use ct_labels::LabelIndex;
use ct_providers::BitcoinProvider;
use ct_trace::Progress;
use serde::{Deserialize, Serialize};

use crate::AppService;
use crate::error::{ErrorKind, Result, ServiceError};
use crate::label_commands::label_view;
use crate::views::LabelView;

mod accounts;
mod outward;
mod signs;
pub use accounts::{AccountConnectRequest, compare_accounts};
pub use outward::{
    ConnectLimits, ConnectOthersView, ConnectSearchEnd, ConnectSearchView, MAX_STEPS, MAX_WALLETS,
};

/// The most addresses compared at once.
pub const MAX_ADDRESSES: usize = 20;
/// Pages of 25 transactions read of each address: 200, the newest.
const MAX_PAGES: usize = 8;
/// Addresses between them whose activity is looked at, those most of them used first.
const MAX_BETWEEN_LOOKED: usize = 12;
/// Of those, the quiet ones whose history is read too.
const MAX_BETWEEN_READ: usize = 8;
/// Other wallets strong signs lead to that are listed.
const MAX_OTHERS: usize = 50;
/// Addresses a group's coins were swept into whose activity is looked at.
const MAX_SWEPT_LOOKED: usize = 4;
/// Transactions listed under one link.
const MAX_TXIDS: usize = 10;

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectRequest {
    pub addresses: Vec<String>,
    /// Wallets nobody asked about that may be read; none for the usual number.
    #[serde(default)]
    pub max_wallets: Option<u32>,
    /// Steps from the wallets asked about that may be gone; none for the usual number.
    #[serde(default)]
    pub max_steps: Option<u32>,
}

impl ConnectRequest {
    /// The limits asked for, the usual ones where none are given.
    pub fn limits(&self) -> Result<ConnectLimits> {
        let usual = ConnectLimits::default();
        let within = |given: Option<u32>, usual: u32, most: u32, what: &str| match given {
            Some(n) if n == 0 || n > most => Err(ServiceError::invalid(format!(
                "{what}: give a number from 1 to {most}."
            ))),
            n => Ok(n.unwrap_or(usual)),
        };
        Ok(ConnectLimits {
            wallets: within(
                self.max_wallets,
                usual.wallets,
                MAX_WALLETS,
                "Extra wallets to check",
            )?,
            steps: within(
                self.max_steps,
                usual.steps,
                MAX_STEPS,
                "Steps out from yours",
            )?,
        })
    }
}

/// What a comparison found.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectView {
    pub chain: Chain,
    pub answer: ConnectAnswer,
    /// The addresses asked about, in the order given, then the quiet ones read between them.
    pub addresses: Vec<ConnectAddressView>,
    pub groups: Vec<ConnectGroupView>,
    /// Which of them has full control over which (Tron): a fact that joins nobody, so `answer`
    /// does not count it.
    pub controls: Vec<ConnectControlView>,
    /// Every sign that links them and the others of their groups, strongest first.
    pub links: Vec<ConnectLinkView>,
    /// Addresses emptied into one place in one go, some of those asked about among them.
    pub waves: Vec<ConnectWaveView>,
    /// What looks like a link and was not counted.
    pub set_aside: Vec<ConnectSetAsideView>,
    /// Addresses two or more of them used that were not looked at (the limit was reached).
    pub not_looked_at: u32,
    /// The search further out, where what the wallets did themselves did not join them all.
    pub search: Option<ConnectSearchView>,
    /// The data source.
    pub source: String,
}

/// The key of `holder` alone has the owner's right over `over`: it can move all of it and change
/// who may. Read from the account as it was then (ADR-0142).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectControlView {
    pub holder: String,
    pub over: String,
    /// The account's own key can still do so alone too.
    pub own_key: bool,
}

/// The answer in one word; the groups and links say the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectAnswer {
    /// All of them are in one group.
    All,
    /// Some are.
    Some,
    /// None are, but weak links join two or more.
    Weak,
    /// No link was found in what was read.
    NoneFound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectAddressView {
    pub address: String,
    /// Asked about; else read because two or more of those used it.
    pub asked: bool,
    pub labels: Vec<LabelView>,
    pub tx_count: u64,
    /// The source counted only that far: there are at least so many.
    pub at_least: bool,
    /// Transactions read, the newest (on an account chain: movements).
    pub read: u32,
    /// Its whole confirmed history was read.
    pub whole: bool,
    /// Busy as a service's wallet is.
    pub busy: bool,
    /// Emptied as an exchange empties the address it gave a customer (TRACING.md §3.3a).
    pub deposit: bool,
}

/// Addresses one hand is probably behind.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectGroupView {
    /// Those asked about.
    pub members: Vec<String>,
    /// Others read between them that belong to it by the same links.
    pub between: Vec<String>,
    pub claim: Claim,
    /// A member is a service's by its label, its activity or the way it is emptied: then the
    /// hand can be the service's, and its customers are different people.
    pub maybe_service: bool,
    /// The busy address their coins were sent on to whole when spent together, as a service
    /// gathers what its customers deposited: then the hand is possibly the service's.
    pub swept_into: Option<ConnectSweptView>,
    /// How many wallets were emptied in the largest go that joins members, where those are
    /// many: then the hand is possibly a service's, too.
    pub emptied_among: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectSweptView {
    pub address: String,
    pub tx_count: u64,
}

/// One sign, with every wallet it links: one transaction that spends coins of ten wallets is
/// one sign, not one for each pair.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectLinkView {
    pub kind: LinkKind,
    pub wallets: Vec<String>,
    /// The address both used.
    pub via: Option<String>,
    /// For the change of a payment: the one of `wallets` that took it.
    pub change: Option<String>,
    /// The first transactions it rests on, oldest first.
    pub txids: Vec<String>,
    pub tx_count: u32,
    /// Block time of the first (Unix seconds).
    pub time: u64,
    pub both_ways: bool,
    /// For a payment or a first ether that went one way: the one of `wallets` it came from.
    #[serde(default)]
    pub payer: Option<String>,
    pub claim: Claim,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectWaveView {
    pub to: String,
    /// Block times of the first and the last.
    pub from_time: u64,
    pub to_time: u64,
    /// How many addresses were emptied.
    pub count: u32,
    /// Those asked about. The others are counted and not named: they can be strangers.
    pub asked: Vec<String>,
}

/// Why something several addresses share was not counted as a link.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum ConnectSetAsideView {
    /// The shared address is a named party's: many people deal with it.
    Named {
        address: String,
        entity: String,
        used_by: Vec<String>,
    },
    /// The shared address is busy.
    Busy {
        address: String,
        tx_count: u64,
        /// The source counted only this far.
        #[serde(default)]
        at_least: bool,
        used_by: Vec<String>,
    },
    /// The shared address is a contract, which many people use.
    Contract {
        address: String,
        used_by: Vec<String>,
    },
    /// The same address paid them, and nothing else joins it to them.
    Payer {
        address: String,
        used_by: Vec<String>,
    },
    /// They signed transactions together that are `CoinJoin`s: the first of them, and how many.
    CoinJoin {
        txids: Vec<String>,
        tx_count: u32,
        used_by: Vec<String>,
    },
    /// The same, for purchases between two parties.
    Trade {
        txids: Vec<String>,
        tx_count: u32,
        used_by: Vec<String>,
    },
    /// The same, for the deposits two traders lock up together.
    Deposit {
        txids: Vec<String>,
        tx_count: u32,
        used_by: Vec<String>,
    },
}

/// One address's activity and its newest transactions.
struct History {
    tx_count: u64,
    busy: bool,
    txs: Vec<UtxoTx>,
    whole: bool,
    deposit: bool,
}

async fn read(provider: &dyn BitcoinProvider, address: &Address) -> Result<History> {
    let summary = provider.address_summary(address).await?;
    let mut txs: Vec<UtxoTx> = Vec::new();
    for _ in 0..MAX_PAGES {
        if txs.len() as u64 >= summary.tx_count {
            break;
        }
        let after = txs.last().map(|t| t.txid.clone());
        let page = provider.address_txs(address, after.as_deref()).await?;
        if page.is_empty() {
            break;
        }
        txs.extend(page);
    }
    let whole = txs.len() as u64 >= summary.tx_count;
    let page = &txs[..txs
        .len()
        .min(ct_heuristics::btc::deposit::DEPOSIT_PAGE_FULL)];
    Ok(History {
        tx_count: summary.tx_count,
        busy: service_from_summary(&summary).is_some(),
        deposit: deposit_forwarding(address, page).is_some(),
        txs,
        whole,
    })
}

/// The person's Stop, and where the progress goes.
struct Run<'a> {
    stop: &'a AtomicBool,
    progress: &'a mut (dyn FnMut(Progress) + Send),
    /// Addresses read so far.
    done: u32,
}

impl Run<'_> {
    /// Said before each address is read: how many are done and how many are known to be left.
    /// A comparison cut short has no answer, so Stop ends it without one.
    fn next(&mut self, left: usize) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(ServiceError::new(
                ErrorKind::Cancelled,
                "Stopped. Nothing was compared.",
            ));
        }
        (self.progress)(Progress {
            txs_examined: self.done,
            pending: left,
            ..Progress::default()
        });
        self.done += 1;
        Ok(())
    }
}

async fn read_all(
    provider: &dyn BitcoinProvider,
    addresses: &[Address],
    run: &mut Run<'_>,
) -> Result<Vec<(Address, History)>> {
    let mut out = Vec::new();
    for (n, a) in addresses.iter().enumerate() {
        run.next(addresses.len() - n)?;
        out.push((a.clone(), read(provider, a).await?));
    }
    Ok(out)
}

/// What is wrong with the texts that are no address of `chain`: all of them named, up to five.
fn not_addresses(chain: Chain, wrong: &[&str]) -> String {
    let named: Vec<String> = wrong
        .iter()
        .take(5)
        .map(|t| format!("\"{}\"", t.chars().take(100).collect::<String>()))
        .collect();
    let more = match wrong.len() - named.len() {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    // Written as one is, but its check fails.
    let typed = |t: &&str| {
        let t = t.to_ascii_lowercase();
        match chain {
            Chain::Bitcoin => {}
            Chain::Tron => return t.len() == 34 && t.starts_with('t'),
            _ => return t.starts_with("0x") && (40..=44).contains(&t.len()),
        }
        (26..=62).contains(&t.len())
            && (t.starts_with("bc1") || t.starts_with('1') || t.starts_with('3'))
    };
    format!(
        "Not {} {} address: {}{more}. {}",
        if chain.display_name().starts_with(['E', 'A', 'O']) {
            "an"
        } else {
            "a"
        },
        chain.display_name(),
        named.join(", "),
        if wrong.iter().all(typed) {
            "It looks like one, but a character is wrong or missing: copy it again."
        } else {
            "Compare addresses of one chain at a time."
        }
    )
}

fn parse(chain: Chain, addresses: &[String]) -> Result<Vec<Address>> {
    let (mut out, mut wrong): (Vec<Address>, Vec<&str>) = (Vec::new(), Vec::new());
    for text in addresses.iter().map(|a| a.trim()).filter(|a| !a.is_empty()) {
        match Address::parse(chain, text) {
            Ok(address) if !out.contains(&address) => out.push(address),
            Ok(_) => {}
            Err(_) => wrong.push(text),
        }
    }
    if !wrong.is_empty() {
        return Err(ServiceError::invalid(not_addresses(chain, &wrong)));
    }
    if out.len() < 2 {
        return Err(ServiceError::invalid(
            "Give at least two different addresses to compare.",
        ));
    }
    if out.len() > MAX_ADDRESSES {
        return Err(ServiceError::invalid(format!(
            "At most {MAX_ADDRESSES} addresses can be compared at once; {} were given.",
            out.len()
        )));
    }
    Ok(out)
}

/// Every address two or more of `histories` dealt with: who did, and how.
type Shared = BTreeMap<Address, BTreeMap<Address, BTreeSet<Met>>>;

fn shared(asked: &[Address], histories: &[(Address, History)]) -> Shared {
    let mut out: Shared = BTreeMap::new();
    for (a, h) in histories {
        for (other, met) in h.txs.iter().flat_map(|t| connect::counterparties(a, t)) {
            if !asked.contains(&other) {
                let users = out.entry(other).or_default();
                users.entry(a.clone()).or_default().insert(met);
            }
        }
    }
    out.retain(|_, users| users.len() > 1);
    out
}

fn names(addresses: impl IntoIterator<Item = impl ToString>) -> Vec<String> {
    addresses.into_iter().map(|a| a.to_string()).collect()
}

/// Transactions two or more of the addresses signed that several parties built, those of the
/// same addresses together.
fn joint_transactions(
    asked: &[Address],
    txs: &BTreeMap<&str, &UtxoTx>,
) -> Vec<ConnectSetAsideView> {
    type Shape<'a> = (JointKind, Vec<&'a Address>);
    let mut found: BTreeMap<Shape<'_>, Vec<(u64, &str)>> = BTreeMap::new();
    for (id, tx) in txs {
        let mut used_by = tx.input_addresses();
        used_by.retain(|a| asked.contains(a));
        if used_by.len() < 2 {
            continue;
        }
        if let Some(kind) = connect::joint(tx) {
            used_by.sort();
            let time = tx.block.as_ref().map_or(0, |b| b.time);
            found.entry((kind, used_by)).or_default().push((time, id));
        }
    }
    found
        .into_iter()
        .map(|((kind, used_by), mut txs)| {
            txs.sort_unstable();
            let (tx_count, used_by) = (txs.len() as u32, names(used_by));
            let txids = names(txs.into_iter().take(MAX_TXIDS).map(|t| t.1));
            match kind {
                JointKind::CoinJoin => ConnectSetAsideView::CoinJoin {
                    txids,
                    tx_count,
                    used_by,
                },
                JointKind::Trade => ConnectSetAsideView::Trade {
                    txids,
                    tx_count,
                    used_by,
                },
                JointKind::Deposit => ConnectSetAsideView::Deposit {
                    txids,
                    tx_count,
                    used_by,
                },
            }
        })
        .collect()
}

/// The quiet addresses between those asked about, and those that say nothing, with why.
struct Between {
    quiet: Vec<Address>,
    set_aside: Vec<ConnectSetAsideView>,
    not_looked_at: u32,
}

async fn between(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    shared: &Shared,
    run: &mut Run<'_>,
) -> Result<Between> {
    let mut order: Vec<(&Address, &BTreeMap<Address, BTreeSet<Met>>)> = shared.iter().collect();
    // Used by most first; then those spent together with one of them, or paid by them.
    order.sort_by_key(|(a, users)| {
        let met = users.values().flatten().min().copied();
        (std::cmp::Reverse(users.len()), met, *a)
    });
    let mut out = Between {
        quiet: Vec::new(),
        set_aside: Vec::new(),
        not_looked_at: 0,
    };
    let mut looked = 0;
    for (a, users) in order {
        let (address, used_by) = (a.to_string(), names(users.keys()));
        if let Some(entity) = labels.shown_name(a) {
            out.set_aside.push(ConnectSetAsideView::Named {
                address,
                entity,
                used_by,
            });
            continue;
        }
        if looked == MAX_BETWEEN_LOOKED || out.quiet.len() == MAX_BETWEEN_READ {
            out.not_looked_at += 1;
            continue;
        }
        looked += 1;
        run.next(1)?;
        let tx_count = provider.address_activity(a).await?.tx_count;
        if tx_count > CONNECT_QUIET_MAX_TXS {
            out.set_aside.push(ConnectSetAsideView::Busy {
                address,
                tx_count,
                at_least: false,
                used_by,
            });
        } else {
            out.quiet.push(a.clone());
        }
    }
    Ok(out)
}

fn wave_views(asked: &[Address], known: &Known<'_>) -> Vec<ConnectWaveView> {
    let mut out: Vec<ConnectWaveView> = known
        .quiet
        .iter()
        .flat_map(|to| connect::waves(to, known.txs.values().copied()))
        .filter_map(|w| {
            let ours: Vec<&Address> = w
                .from
                .iter()
                .map(|e| &e.from)
                .filter(|a| asked.contains(a))
                .collect();
            (!ours.is_empty()).then(|| ConnectWaveView {
                to: w.to.to_string(),
                from_time: w.from[0].time,
                to_time: w.from[w.from.len() - 1].time,
                count: w.from.len() as u32,
                asked: names(ours),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        (b.asked.len(), b.count, a.from_time).cmp(&(a.asked.len(), a.count, b.from_time))
    });
    out
}

fn answer(
    asked: &[Address],
    groups: &[ConnectGroupView],
    links: &[ConnectLinkView],
) -> ConnectAnswer {
    if groups.iter().any(|g| g.members.len() == asked.len()) {
        return ConnectAnswer::All;
    }
    if !groups.is_empty() {
        return ConnectAnswer::Some;
    }
    let ours = names(asked);
    let weak = links
        .iter()
        .any(|l| l.wallets.iter().filter(|w| ours.contains(w)).count() > 1);
    if weak {
        ConnectAnswer::Weak
    } else {
        ConnectAnswer::NoneFound
    }
}

/// What the rules are asked about: `addresses`, by everything read of them and of `others`.
fn known_of<'a>(
    addresses: &BTreeSet<Address>,
    histories: &'a [(Address, History)],
    others: &'a [(Address, History)],
    labels: &LabelIndex,
) -> Known<'a> {
    let all = || histories.iter().chain(others);
    Known {
        addresses: addresses.clone(),
        // An address asked about can be the quiet one the others share, too.
        quiet: all()
            .filter(|(a, h)| h.tx_count <= CONNECT_QUIET_MAX_TXS && labels.lookup(a).is_none())
            .map(|(a, _)| a.clone())
            .collect(),
        whole: all()
            .filter(|(_, h)| h.whole)
            .map(|(a, _)| a.clone())
            .collect(),
        change: BTreeMap::new(),
        txs: all()
            .flat_map(|(_, h)| &h.txs)
            .map(|t| (t.txid.as_str(), t))
            .collect(),
    }
}

/// One group holds all of `asked`.
fn all_joined(asked: &[Address], known: &Known<'_>) -> bool {
    connect::groups(&known.addresses, &connect::links(known))
        .iter()
        .any(|(set, _)| asked.iter().all(|a| set.contains(a)))
}

/// Compare `addresses` through `provider`, with the labels known.
pub async fn compare(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    addresses: &[String],
    limits: ConnectLimits,
    progress: &mut (dyn FnMut(Progress) + Send),
    stop: &AtomicBool,
) -> Result<ConnectView> {
    let mut run = Run {
        stop,
        progress,
        done: 0,
    };
    let asked = parse(Chain::Bitcoin, addresses)?;
    let mut histories = read_all(provider, &asked, &mut run).await?;
    let shared = shared(&asked, &histories);
    let mut found = between(provider, labels, &shared, &mut run).await?;
    histories.extend(read_all(provider, &found.quiet, &mut run).await?);

    // Where not all are joined by what they did, the wallets joined to them are read.
    let near: BTreeSet<Address> = histories.iter().map(|(a, _)| a.clone()).collect();
    let mut searched = Vec::new();
    let mut search = None;
    let mut on_the_way = BTreeSet::new();
    let mut far = BTreeSet::new();
    let mut unsure = BTreeSet::new();
    let mut change = BTreeMap::new();
    if !all_joined(&asked, &known_of(&near, &histories, &[], labels)) {
        let out = outward::outward(provider, labels, &asked, &histories, limits, &mut run).await;
        on_the_way = &out.on_the_way - &near;
        far = &out.far - &near;
        unsure = out.unsure;
        change = out.change;
        searched = out.histories;
        search = Some(out.view);
        let (on, off): (Vec<_>, Vec<_>) = searched
            .into_iter()
            .partition(|(a, _)| on_the_way.contains(a));
        histories.extend(on);
        searched = off;
    }

    let known = Known {
        change,
        ..known_of(&(&near | &on_the_way), &histories, &searched, labels)
    };
    let links = connect::links(&known);
    let mut groups: Vec<ConnectGroupView> = Vec::new();
    for (set, level) in connect::groups(&known.addresses, &links) {
        let members: Vec<&Address> = asked.iter().filter(|a| set.contains(a)).collect();
        if members.len() < 2 {
            continue;
        }
        // Each step through wallets nobody asked about adds its own chance of being wrong.
        let level = if !set.is_disjoint(&far) || !set.is_disjoint(&unsure) {
            Confidence::Low
        } else if !set.is_disjoint(&on_the_way) {
            level.min(Confidence::Medium)
        } else {
            level
        };
        let of: Vec<&(Address, History)> =
            histories.iter().filter(|(a, _)| set.contains(a)).collect();
        groups.push(ConnectGroupView {
            swept_into: swept_into(provider, labels, &set, &links, &known.txs, stop).await,
            emptied_among: emptied_among(&set, &links, &known.txs),
            between: names(set.iter().filter(|a| !asked.contains(a))),
            claim: group_claim(level, &set, &links, &on_the_way, &far, &unsure),
            maybe_service: of.iter().any(|(a, h)| {
                h.busy || h.deposit || labels.lookup(a).is_some_and(|l| l.category.is_endpoint())
            }),
            members: names(members),
        });
    }

    let grouped: BTreeSet<&String> = groups.iter().flat_map(|g| &g.between).collect();
    for a in &found.quiet {
        let users = &shared[a];
        let paid: Vec<&Address> = users
            .iter()
            .filter(|(_, met)| met.contains(&Met::Payer))
            .map(|(u, _)| u)
            .collect();
        if paid.len() > 1 && !grouped.contains(&a.to_string()) {
            found.set_aside.push(ConnectSetAsideView::Payer {
                address: a.to_string(),
                used_by: names(paid),
            });
        }
    }
    found
        .set_aside
        .extend(joint_transactions(&asked, &known.txs));

    // Who paid them or was paid by them is told above; here only what is said of them and of
    // the addresses in their groups.
    let told: BTreeSet<Address> = asked
        .iter()
        .cloned()
        .chain(
            known
                .addresses
                .iter()
                .filter(|a| grouped.contains(&a.to_string()))
                .cloned(),
        )
        .collect();
    let links = signs::signs(
        links
            .into_iter()
            .filter(|l| told.contains(&l.a) && told.contains(&l.b)),
        &known.txs,
    );
    Ok(ConnectView {
        chain: Chain::Bitcoin,
        answer: answer(&asked, &groups, &links),
        waves: wave_views(&asked, &known),
        groups,
        controls: Vec::new(),
        links,
        set_aside: found.set_aside,
        not_looked_at: found.not_looked_at,
        search,
        source: provider.name().to_string(),
        addresses: histories
            .iter()
            .map(|(a, h)| ConnectAddressView {
                address: a.to_string(),
                asked: asked.contains(a),
                labels: labels.all(a).iter().map(|r| label_view(r)).collect(),
                tx_count: h.tx_count,
                at_least: false,
                read: h.txs.len() as u32,
                whole: h.whole,
                busy: h.busy,
                deposit: h.deposit,
            })
            .collect(),
    })
}

/// The busy address coins of several of `set` were sent on to whole, spent together. A lookup
/// that fails is left out: the page says of every group that a service can be behind it.
async fn swept_into(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    set: &BTreeSet<Address>,
    links: &[Link],
    txs: &BTreeMap<&str, &UtxoTx>,
    stop: &AtomicBool,
) -> Option<ConnectSweptView> {
    let mut to: Vec<&Address> = Vec::new();
    for id in links
        .iter()
        .filter(|l| l.kind == LinkKind::SpentTogether && set.contains(&l.a) && set.contains(&l.b))
        .flat_map(|l| &l.txids)
    {
        if let [out] = txs[id.as_str()].outputs.as_slice()
            && let Some(a) = &out.address
            && !set.contains(a)
            && !to.contains(&a)
        {
            to.push(a);
        }
    }
    for a in to.into_iter().take(MAX_SWEPT_LOOKED) {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let Ok(seen) = provider.address_activity(a).await else {
            continue;
        };
        if seen.tx_count > CONNECT_QUIET_MAX_TXS
            || labels.lookup(a).is_some_and(|l| l.category.is_endpoint())
        {
            return Some(ConnectSweptView {
                address: a.to_string(),
                tx_count: seen.tx_count,
            });
        }
    }
    None
}

/// The wallets of the largest wave that joins two of `set`, where they are many.
fn emptied_among(
    set: &BTreeSet<Address>,
    links: &[Link],
    txs: &BTreeMap<&str, &UtxoTx>,
) -> Option<u32> {
    let joins: Vec<&Link> = links
        .iter()
        .filter(|l| {
            l.kind == LinkKind::EmptiedTogether
                && l.confidence() >= Confidence::Medium
                && set.contains(&l.a)
                && set.contains(&l.b)
        })
        .collect();
    let to: BTreeSet<&Address> = joins.iter().filter_map(|l| l.via.as_ref()).collect();
    to.into_iter()
        .flat_map(|to| connect::waves(to, txs.values().copied()))
        .filter(|w| {
            let has = |a: &Address| w.from.iter().any(|e| e.from == *a);
            joins
                .iter()
                .any(|l| l.via.as_ref() == Some(&w.to) && has(&l.a) && has(&l.b))
        })
        .map(|w| w.from.len())
        .max()
        .filter(|n| *n >= CONNECT_MANY_EMPTIED)
        .map(|n| n as u32)
}

/// "One owner" for a group: as sure as the weakest link it needs, under that link's rule.
fn group_claim(
    level: Confidence,
    set: &BTreeSet<Address>,
    links: &[Link],
    on_the_way: &BTreeSet<Address>,
    far: &BTreeSet<Address>,
    unsure: &BTreeSet<Address>,
) -> Claim {
    let used: Vec<&Link> = links
        .iter()
        .filter(|l| {
            l.confidence() >= Confidence::Medium && set.contains(&l.a) && set.contains(&l.b)
        })
        .collect();
    let count = |k: LinkKind| used.iter().filter(|l| l.kind == k).count();
    let mut evidence = Vec::new();
    match count(LinkKind::OneKey) {
        0 => {}
        1 => evidence.push(format!("1 pair: {}", signs::ONE_KEY_MADE)),
        n => evidence.push(format!("{n} pairs: {}", signs::ONE_KEY_MADE)),
    }
    let shared: BTreeSet<&String> = used
        .iter()
        .filter(|l| l.kind == LinkKind::SpentTogether)
        .flat_map(|l| &l.txids)
        .collect();
    match shared.len() {
        0 => {}
        1 => evidence.push("coins of several of them spent together in 1 transaction".into()),
        n => evidence.push(format!(
            "coins of several of them spent together in {n} transactions"
        )),
    }
    let paid: BTreeSet<&String> = used
        .iter()
        .filter(|l| l.kind == LinkKind::Change)
        .flat_map(|l| &l.txids)
        .collect();
    match paid.len() {
        0 => {}
        1 => evidence.push("one of them took the change of a payment by another".into()),
        n => evidence.push(format!(
            "the change of {n} payments by some of them went to others of them"
        )),
    }
    for (kind, words) in [
        (
            LinkKind::EmptiedTogether,
            "emptied into one address within the hour, and another sign agrees",
        ),
        (
            LinkKind::PassThrough,
            "one used only to pass the other's coins back",
        ),
    ] {
        match count(kind) {
            0 => {}
            1 => evidence.push(format!("1 pair: {words}")),
            n => evidence.push(format!("{n} pairs: {words}")),
        }
    }
    match set.intersection(on_the_way).count() {
        0 => {}
        1 => evidence.push("joined through 1 wallet nobody asked about, found further out".into()),
        n => evidence.push(format!(
            "joined through {n} wallets nobody asked about, found further out"
        )),
    }
    if !set.is_disjoint(far) {
        evidence.push(format!(
            "some of those are more than {} steps out, further than this search was tried on wallets with known owners",
            outward::TRIED_STEPS
        ));
    }
    if !set.is_disjoint(unsure) {
        evidence.push(outward::UNSURE.into());
    }
    evidence.push("who the owner is, the chain does not say".into());
    let weakest = used
        .iter()
        .filter(|l| l.confidence() == level)
        .map(|l| l.kind)
        .min()
        .or_else(|| used.iter().map(|l| l.kind).max())
        .unwrap_or(LinkKind::EmptiedTogether);
    Claim::Inference {
        heuristic: weakest.heuristic().into(),
        confidence: level,
        evidence,
    }
}

impl AppService {
    /// Whether and how a handful of Bitcoin addresses are connected (ADR-0115).
    /// `progress` counts addresses read; setting `stop` ends it without an answer.
    pub async fn btc_connect(
        &self,
        req: ConnectRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &AtomicBool,
    ) -> Result<ConnectView> {
        let _work = self.work();
        let limits = req.limits()?;
        let labels = self.labels();
        compare(
            self.provider.as_ref(),
            &labels,
            &req.addresses,
            limits,
            progress,
            stop,
        )
        .await
    }
}

#[cfg(test)]
mod tests;

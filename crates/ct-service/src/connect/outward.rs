//! "Looking further out" (TRACING.md §3.5, ADR-0115): where the wallets asked about are not all
//! joined by what they did themselves, the wallets joined to each of them are read, then the
//! wallets joined to those, until the ways meet or the limit is reached. Only strong signs are
//! followed, and never through a service's or a busy wallet.

use ct_core::TxHabits;
use ct_heuristics::btc::change_card::{Facts, decide, facts, readable};
use ct_heuristics::btc::connect::web::{
    CONNECT_CHANGE_MAX_GROUP, CONNECT_WAY_MAX_COST, Event, Web, between, events,
};

use super::*;

/// How far the search goes: the person's own choice, within `MAX_WALLETS` and `MAX_STEPS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectLimits {
    /// Wallets read or looked at on the way out, of all those asked about together.
    pub wallets: u32,
    /// How many steps from a wallet asked about the wallets read may be.
    pub steps: u32,
}

impl Default for ConnectLimits {
    fn default() -> Self {
        Self {
            wallets: 60,
            steps: TRIED_STEPS,
        }
    }
}

/// The most wallets a person can ask for.
pub const MAX_WALLETS: u32 = 5_000;
/// The most steps a person can ask for.
pub const MAX_STEPS: u32 = 50;
/// As far as the search was tried on wallets with known owners (TRACING.md §3.5): a group that
/// needs a wallet further out is Low.
pub(super) const TRIED_STEPS: u32 = 3;
/// After this many wallets of one event were read, its others wait as if a step further away.
const READ_AT_ONCE: u32 = 4;
/// After the change of this many payments of one wallet was looked for, its other payments wait
/// the same way.
const PAYMENTS_AT_ONCE: u32 = 8;

/// How the search further out ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectSearchEnd {
    /// All of them were joined.
    Joined,
    /// The limit of wallets was reached.
    Limit,
    /// Every wallet within the limit of steps was read, and strong signs lead further.
    StepLimit,
    /// Every wallet strong signs lead to was read.
    NothingLeft,
    /// The person stopped it.
    Stopped,
    /// The data source stopped answering.
    Refused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectSearchView {
    /// Wallets nobody asked about that were read or looked at.
    pub read: u32,
    /// The limits it ran with.
    pub max_wallets: u32,
    pub max_steps: u32,
    pub end: ConnectSearchEnd,
    /// The other wallets strong signs lead to, for each set of wallets asked about that are
    /// joined.
    pub others: Vec<ConnectOthersView>,
}

/// Wallets that probably have the same owner as some asked about.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectOthersView {
    /// Those asked about, joined to each other.
    pub of: Vec<String>,
    pub count: u32,
    /// The nearest of them, the first 50.
    pub others: Vec<String>,
    /// The signs they were reached by.
    pub kinds: Vec<LinkKind>,
    /// That they have one owner with `of`.
    pub claim: Claim,
}

/// What the search found: the wallets on the ways between those asked about, and everything
/// read on the way.
pub(super) struct Outward {
    pub on_the_way: BTreeSet<Address>,
    /// Those of them more than `TRIED_STEPS` from every wallet asked about.
    pub far: BTreeSet<Address>,
    /// Wallets asked about that are joined only by a way whose steps together are too unsure.
    pub unsure: BTreeSet<Address>,
    /// The addresses that took a payment's change, by its id.
    pub change: BTreeMap<String, Address>,
    pub histories: Vec<(Address, History)>,
    pub view: ConnectSearchView,
}

/// A payment whose change is looked for.
struct Payment {
    tx: UtxoTx,
    /// The facts about each output, once its address was read.
    facts: [Option<Facts>; 2],
    /// Its address is a service's: then it is where the money went.
    service: [bool; 2],
    settled: bool,
}

struct Search<'a> {
    provider: &'a dyn BitcoinProvider,
    labels: &'a LabelIndex,
    asked: &'a [Address],
    limits: ConnectLimits,
    web: Web,
    /// Read or looked at: it may stand on a way.
    known: BTreeSet<Address>,
    histories: Vec<(Address, History)>,
    read: u32,
    payments: BTreeMap<String, Payment>,
    /// The payments each wallet made, or may have taken the change of.
    of: BTreeMap<Address, Vec<String>>,
    change: BTreeMap<String, Address>,
}

impl Search<'_> {
    fn named(&self, a: &Address) -> bool {
        let label = self.labels.lookup(a);
        label.is_some_and(|l| l.category.is_endpoint())
    }

    /// Takes up the payments with two outputs that `address` made or was paid by, and what its
    /// history says of the outputs it took.
    fn take_payments(&mut self, address: &Address, h: &History) {
        for tx in &h.txs {
            let payers = tx.input_addresses();
            if !readable(tx)
                || payers.len() > CONNECT_CHANGE_MAX_GROUP
                || payers.iter().any(|a| self.named(a))
                || connect::joint(tx).is_some()
            {
                continue;
            }
            let height = |t: &UtxoTx| t.block.as_ref().map_or(u64::MAX, |b| b.height);
            let spends = |t: &UtxoTx, n: Option<u32>| {
                t.inputs.iter().any(|i| {
                    i.prev_txid.as_ref() == Some(&tx.txid) && n.is_none_or(|n| i.prev_vout == n)
                })
            };
            let mut ours = payers.contains(&address);
            let service = [0, 1].map(|n| {
                let to = tx.outputs[n].address.as_ref().expect("readable");
                self.named(to)
            });
            let p = self
                .payments
                .entry(tx.txid.clone())
                .or_insert_with(|| Payment {
                    tx: tx.clone(),
                    facts: [0, 1].map(|n| service[n].then(|| facts(tx, n, false, None))),
                    service,
                    settled: false,
                });
            for (n, out) in tx.outputs.iter().enumerate() {
                if out.address.as_ref() != Some(address) || p.service[n] {
                    continue;
                }
                let before = |t: &&UtxoTx| {
                    t.txid != tx.txid
                        && (height(t) < height(tx) || height(t) == height(tx) && !spends(t, None))
                };
                let new = h.whole && !h.txs.iter().any(|t| before(&t));
                let spender = h.txs.iter().find(|t| spends(t, Some(out.index)));
                p.facts[n] = Some(facts(tx, n, new, spender.map(TxHabits::from).as_ref()));
                p.service[n] = h.busy || h.deposit;
                ours |= new;
            }
            if ours {
                self.of
                    .entry(address.clone())
                    .or_default()
                    .push(tx.txid.clone());
            }
            self.settle(&tx.txid.clone());
        }
    }

    /// Says which output is the change, once both addresses were read.
    fn settle(&mut self, txid: &str) {
        let p = self.payments.get_mut(txid).expect("taken up");
        let [Some(first), Some(last)] = p.facts else {
            return;
        };
        if std::mem::replace(&mut p.settled, true) {
            return;
        }
        let Some(n) = decide([first, last]).filter(|n| !p.service[*n]) else {
            return;
        };
        let change = p.tx.outputs[n].address.clone().expect("readable");
        let mut members: BTreeSet<Address> = p.tx.input_addresses().into_iter().cloned().collect();
        members.insert(change.clone());
        self.web.add(Event {
            kind: LinkKind::Change,
            members,
            txids: vec![txid.to_string()],
        });
        self.change.insert(txid.to_string(), change);
    }

    /// `address` is too busy to be read: no payment's change was new there.
    fn too_busy(&mut self, address: &Address) {
        let open: Vec<String> = self
            .payments
            .iter_mut()
            .filter(|(_, p)| !p.settled)
            .filter_map(|(id, p)| {
                let n =
                    p.tx.outputs
                        .iter()
                        .position(|o| o.address.as_ref() == Some(address))?;
                p.facts[n] = Some(facts(&p.tx, n, false, None));
                Some(id.clone())
            })
            .collect();
        for id in open {
            self.settle(&id);
        }
    }

    /// Takes up what `address` did.
    fn take(&mut self, address: &Address, h: &History) {
        self.known.insert(address.clone());
        let labels = self.labels;
        let named = |a: &Address| labels.lookup(a).is_some_and(|l| l.category.is_endpoint());
        if h.busy || h.deposit || h.tx_count > CONNECT_QUIET_MAX_TXS || named(address) {
            self.web.close(address);
        }
        for e in events(address, &h.txs, h.whole) {
            // Spent together with a service's wallet: that is the service at work,
            // and the others are its customers'.
            if !e.members.iter().any(named) {
                self.web.add(e);
            }
        }
        self.take_payments(address, h);
    }

    /// Reads an address, or only looks at it where it turns out to be busy.
    async fn look(&mut self, address: &Address, run: &mut Run<'_>) -> Result<()> {
        run.next((self.limits.wallets - self.read) as usize)?;
        self.read += 1;
        let tx_count = self.provider.address_activity(address).await?.tx_count;
        if tx_count > CONNECT_QUIET_MAX_TXS {
            self.known.insert(address.clone());
            self.web.close(address);
            self.too_busy(address);
            return Ok(());
        }
        let h = read(self.provider, address).await?;
        self.take(address, &h);
        self.histories.push((address.clone(), h));
        Ok(())
    }

    /// The wallets asked about, in sets joined so far, with the wallets on the ways; and the
    /// first wallet on a way nobody has looked at yet, which has to be before the way counts:
    /// the other ways count without it.
    fn joined(&self) -> (Vec<BTreeSet<Address>>, Option<Address>) {
        let mut sets: Vec<BTreeSet<Address>> = Vec::new();
        let mut unknown = None;
        for a in self.asked {
            if sets.iter().any(|s| s.contains(a)) {
                continue;
            }
            let reach = self.web.reach(a);
            let mut set = BTreeSet::from([a.clone()]);
            for b in self.asked.iter().filter(|b| *b != a) {
                let Some(way) = between(&reach, b) else {
                    continue;
                };
                if let Some(new) = way.iter().find(|w| !self.known.contains(w)) {
                    unknown.get_or_insert_with(|| new.clone());
                    continue;
                }
                set.insert(b.clone());
                set.extend(way);
            }
            // A closed wallet starts no way, but one from another can end there.
            let (same, other) = sets.into_iter().partition(|s| !s.is_disjoint(&set));
            sets = other;
            let same: Vec<BTreeSet<Address>> = same;
            set.extend(same.into_iter().flatten());
            sets.push(set);
        }
        (sets, unknown)
    }

    /// The next wallet to read for the set of wallets asked about in `set`, at most `steps`
    /// from one of them: the nearest.
    fn next(&self, set: &BTreeSet<Address>, steps: u32) -> Option<Address> {
        // By distance, then the wallets of a strong sign, then the outputs of a payment half
        // read, then of others.
        let mut best: Option<(u32, u8, Address)> = None;
        for a in self.asked.iter().filter(|a| set.contains(a)) {
            let reach = self.web.reach(a);
            let mut read_of: BTreeMap<usize, u32> = BTreeMap::new();
            for (m, s) in &reach {
                if let Some((n, _)) = s.by
                    && self.known.contains(m)
                {
                    *read_of.entry(n).or_default() += 1;
                }
            }
            let mut offer = |far: u32, turn: u8, address: &Address| {
                if best
                    .as_ref()
                    .is_none_or(|(f, t, b)| (far, turn, address) < (*f, *t, b))
                {
                    best = Some((far, turn, address.clone()));
                }
            };
            for (m, s) in &reach {
                if self.web.is_closed(m) {
                    continue;
                }
                if !self.known.contains(m) {
                    let turn = s.by.as_ref().map_or(0, |(n, _)| {
                        read_of.get(n).copied().unwrap_or(0) / READ_AT_ONCE
                    });
                    if s.steps + turn <= steps {
                        offer(s.steps + turn, 0, m);
                    }
                    continue;
                }
                let payments = self.of.get(m).into_iter().flatten();
                let (settled, open): (Vec<_>, Vec<_>) = payments
                    .map(|id| &self.payments[id])
                    .partition(|p| p.settled);
                let far = s.steps + 1 + settled.len() as u32 / PAYMENTS_AT_ONCE;
                if far > steps {
                    continue;
                }
                for p in open {
                    let half = p.facts.iter().any(Option::is_some);
                    for (o, facts) in p.tx.outputs.iter().zip(&p.facts) {
                        if facts.is_none() {
                            offer(
                                far,
                                if half { 1 } else { 2 },
                                o.address.as_ref().expect("readable"),
                            );
                        }
                    }
                }
            }
        }
        best.map(|(_, _, a)| a)
    }

    async fn go(&mut self, run: &mut Run<'_>) -> Result<ConnectSearchEnd> {
        // How many were read for each set, by the first wallet asked about in it.
        let mut spent: BTreeMap<Address, u32> = BTreeMap::new();
        loop {
            let (sets, unknown) = self.joined();
            if unknown.is_none() && sets.len() == 1 {
                return Ok(ConnectSearchEnd::Joined);
            }
            if self.read >= self.limits.wallets {
                return Ok(ConnectSearchEnd::Limit);
            }
            if let Some(a) = unknown {
                self.look(&a, run).await?;
                continue;
            }
            // The set that had fewest turns goes first, so one large wallet does not use up
            // the limit of the others.
            let first = |s: &BTreeSet<Address>| {
                let a = self.asked.iter().find(|a| s.contains(a));
                a.expect("a set holds one asked about").clone()
            };
            let next = sets
                .iter()
                .filter_map(|s| self.next(s, self.limits.steps).map(|n| (first(s), n)))
                .min_by_key(|(a, _)| spent.get(a).copied().unwrap_or(0));
            let Some((of, a)) = next else {
                let further = sets.iter().any(|s| self.next(s, u32::MAX).is_some());
                return Ok(if further {
                    ConnectSearchEnd::StepLimit
                } else {
                    ConnectSearchEnd::NothingLeft
                });
            };
            *spent.entry(of).or_default() += 1;
            self.look(&a, run).await?;
        }
    }

    fn others(&self, sets: &[BTreeSet<Address>]) -> Vec<ConnectOthersView> {
        let of_set = |set: &BTreeSet<Address>| {
            let ours: Vec<&Address> = self.asked.iter().filter(|a| set.contains(a)).collect();
            let mut near: BTreeMap<Address, u32> = BTreeMap::new();
            let mut unsure = false;
            let mut kinds: BTreeSet<LinkKind> = BTreeSet::new();
            for (m, s) in ours.iter().flat_map(|a| self.web.reach(a)) {
                if !self.asked.contains(&m) && !self.web.is_closed(&m) {
                    unsure |= s.cost > CONNECT_WAY_MAX_COST;
                    let steps = near.entry(m).or_insert(s.steps);
                    *steps = s.steps.min(*steps);
                    kinds.extend(s.by.map(|(n, _)| self.web.kind(n)));
                }
            }
            let mut near: Vec<(u32, Address)> = near.into_iter().map(|(a, s)| (s, a)).collect();
            near.sort();
            let (furthest, _) = near.last()?;
            Some(ConnectOthersView {
                claim: others_claim(&kinds, *furthest > TRIED_STEPS, unsure),
                kinds: kinds.into_iter().collect(),
                of: names(ours),
                count: near.len() as u32,
                others: names(near.into_iter().map(|(_, m)| m).take(MAX_OTHERS)),
            })
        };
        sets.iter().filter_map(of_set).collect()
    }
}

/// "The same owner" for wallets nobody asked about, as sure as the signs that lead to them.
fn others_claim(kinds: &BTreeSet<LinkKind>, far: bool, unsure: bool) -> Claim {
    let mut evidence: Vec<String> = kinds
        .iter()
        .map(|k| match k {
            LinkKind::SpentTogether => "coins spent together in one transaction, step by step",
            LinkKind::Change => "the change of a payment, step by step",
            _ => "one used only to pass the other's coins back",
        })
        .map(Into::into)
        .collect();
    if far {
        evidence.push(format!(
            "some are more than {TRIED_STEPS} steps out, further than this search was tried on wallets with known owners"
        ));
    }
    if unsure {
        evidence.push(UNSURE.into());
    }
    evidence.push("nobody asked about them; who the owner is, the chain does not say".into());
    Claim::Inference {
        heuristic: kinds
            .first()
            .unwrap_or(&LinkKind::SpentTogether)
            .heuristic()
            .into(),
        confidence: if far || unsure {
            Confidence::Low
        } else {
            Confidence::Medium
        },
        evidence,
    }
}

/// Why a way of several steps is Low.
pub(super) const UNSURE: &str =
    "some rest on several steps in a row that can each be wrong, together more often than 1 in 20";

/// Those of `set` that no way of [`CONNECT_WAY_MAX_COST`] joins to its first.
fn unsure(web: &Web, asked: &[Address], set: &BTreeSet<Address>) -> BTreeSet<Address> {
    let mut left: BTreeSet<Address> = asked.iter().filter(|a| set.contains(a)).cloned().collect();
    let mut next: Vec<Address> = left.pop_first().into_iter().collect();
    while let Some(a) = next.pop() {
        let sure: Vec<Address> = web
            .reach(&a)
            .into_iter()
            .filter(|(b, s)| s.cost <= CONNECT_WAY_MAX_COST && left.contains(b))
            .map(|(b, _)| b)
            .collect();
        left.retain(|b| !sure.contains(b));
        next.extend(sure);
    }
    left
}

/// Looks further out from `asked`, starting with what was read already.
pub(super) async fn outward(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    asked: &[Address],
    histories: &[(Address, History)],
    limits: ConnectLimits,
    run: &mut Run<'_>,
) -> Outward {
    let mut search = Search {
        provider,
        labels,
        asked,
        limits,
        web: Web::default(),
        known: BTreeSet::new(),
        histories: Vec::new(),
        read: 0,
        payments: BTreeMap::new(),
        of: BTreeMap::new(),
        change: BTreeMap::new(),
    };
    for (a, h) in histories {
        search.take(a, h);
    }
    // What the wallets did themselves is the answer already: a failure further out ends the
    // search and is said, it does not take the answer away.
    let end = match search.go(run).await {
        Ok(end) => end,
        Err(e) if e.kind == ErrorKind::Cancelled => ConnectSearchEnd::Stopped,
        Err(_) => ConnectSearchEnd::Refused,
    };
    let (sets, _) = search.joined();
    let others = search.others(&sets);
    let unsure = sets
        .iter()
        .flat_map(|s| unsure(&search.web, asked, s))
        .collect();
    let on_the_way: BTreeSet<Address> = sets
        .into_iter()
        .flatten()
        .filter(|a| !asked.contains(a))
        .collect();
    let near: BTreeSet<Address> = asked
        .iter()
        .flat_map(|a| search.web.reach(a))
        .filter(|(_, s)| s.steps <= TRIED_STEPS)
        .map(|(a, _)| a)
        .collect();
    // Only the links the web uses: a change link never makes a large group.
    let mut change = search.change;
    change.retain(|id, to| {
        let payers = search.payments[id].tx.input_addresses();
        payers.iter().any(|a| search.web.reach(a).contains_key(to))
    });
    Outward {
        unsure,
        change,
        far: &on_the_way - &near,
        on_the_way,
        view: ConnectSearchView {
            read: search.read,
            max_wallets: limits.wallets,
            max_steps: limits.steps,
            end,
            others,
        },
        histories: search.histories,
    }
}

//! "Looking further out" (TRACING.md §3.5, ADR-0115): where the wallets asked about are not all
//! joined by what they did themselves, the wallets joined to each of them are read, then the
//! wallets joined to those, until the ways meet or the limit is reached. Only strong signs are
//! followed, and never through a service's or a busy wallet.

use ct_heuristics::btc::connect::emptied;
use ct_heuristics::btc::connect::web::{Web, between, events};

use super::*;

/// Wallets read or looked at on the way out, of all those asked about together.
pub const MAX_OUTWARD: u32 = 60;
/// How many steps from a wallet asked about the wallets read may be.
const OUTWARD_STEPS: u32 = 3;
/// After this many wallets of one event were read, its others wait as if a step further away.
const READ_AT_ONCE: u32 = 4;

/// How the search further out ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectSearchEnd {
    /// All of them were joined.
    Joined,
    /// The limit of wallets was reached.
    Limit,
    /// Every wallet strong signs lead to was read, as far out as is looked.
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
}

/// What the search found: the wallets on the ways between those asked about, and everything
/// read on the way.
pub(super) struct Outward {
    pub on_the_way: BTreeSet<Address>,
    pub histories: Vec<(Address, History)>,
    pub view: ConnectSearchView,
}

struct Search<'a> {
    provider: &'a dyn BitcoinProvider,
    labels: &'a LabelIndex,
    asked: &'a [Address],
    web: Web,
    /// Read or looked at: it may stand on a way.
    known: BTreeSet<Address>,
    /// Quiet addresses a wallet was emptied into, by that wallet: others may have been, too.
    receivers: BTreeMap<Address, BTreeSet<Address>>,
    histories: Vec<(Address, History)>,
    read: u32,
}

impl Search<'_> {
    /// Takes up what `address` did.
    fn take(&mut self, address: &Address, h: &History) {
        self.known.insert(address.clone());
        let labels = self.labels;
        let named = |a: &Address| labels.lookup(a).is_some_and(|l| l.category.is_endpoint());
        if h.busy || h.deposit || h.tx_count > CONNECT_QUIET_MAX_TXS || named(address) {
            self.web.close(address);
        }
        let quiet = !self.web.is_closed(address) && labels.lookup(address).is_none();
        for e in events(address, &h.txs, quiet, h.whole) {
            // Spent or emptied together with a service's wallet: that is the service at work,
            // and the others are its customers'.
            if !e.members.iter().any(named) {
                self.web.add(e);
            }
        }
        for e in h.txs.iter().filter_map(emptied) {
            if e.from == *address && self.labels.lookup(&e.to).is_none() {
                let to = self.receivers.entry(address.clone()).or_default();
                to.insert(e.to);
            }
        }
    }

    /// Reads an address, or only looks at it where it turns out to be busy.
    async fn look(&mut self, address: &Address, run: &mut Run<'_>) -> Result<()> {
        run.next((MAX_OUTWARD - self.read) as usize)?;
        self.read += 1;
        let tx_count = self.provider.address_activity(address).await?.tx_count;
        if tx_count > CONNECT_QUIET_MAX_TXS {
            self.known.insert(address.clone());
            self.web.close(address);
            return Ok(());
        }
        let h = read(self.provider, address).await?;
        self.take(address, &h);
        self.histories.push((address.clone(), h));
        Ok(())
    }

    /// The wallets asked about, in sets joined so far, with the wallets on the ways; and the
    /// first wallet on a way nobody has looked at yet, which has to be before the way counts.
    fn joined(&self) -> (Vec<BTreeSet<Address>>, Option<Address>) {
        let mut sets: Vec<BTreeSet<Address>> = Vec::new();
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
                    return (sets, Some(new.clone()));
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
        (sets, None)
    }

    /// The next wallet to read for the set of wallets asked about in `set`: the nearest.
    fn next(&self, set: &BTreeSet<Address>) -> Option<Address> {
        let mut best: Option<(u32, Address)> = None;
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
            let mut offer = |far: u32, address: &Address| {
                if best.as_ref().is_none_or(|(f, b)| (far, address) < (*f, b)) {
                    best = Some((far, address.clone()));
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
                    if s.steps + turn <= OUTWARD_STEPS {
                        offer(s.steps + turn, m);
                    }
                }
                for (n, to) in self.receivers.get(m).into_iter().flatten().enumerate() {
                    let far = s.steps + 1 + n as u32 / READ_AT_ONCE;
                    if !self.known.contains(to) && far <= OUTWARD_STEPS {
                        offer(far, to);
                    }
                }
            }
        }
        best.map(|(_, a)| a)
    }

    async fn go(&mut self, run: &mut Run<'_>) -> Result<ConnectSearchEnd> {
        // How many were read for each set, by the first wallet asked about in it.
        let mut spent: BTreeMap<Address, u32> = BTreeMap::new();
        loop {
            let (sets, unknown) = self.joined();
            if self.read >= MAX_OUTWARD {
                return Ok(ConnectSearchEnd::Limit);
            }
            if let Some(a) = unknown {
                self.look(&a, run).await?;
                continue;
            }
            if sets.len() == 1 {
                return Ok(ConnectSearchEnd::Joined);
            }
            // The set that had fewest turns goes first, so one large wallet does not use up
            // the limit of the others.
            let first = |s: &BTreeSet<Address>| {
                let a = self.asked.iter().find(|a| s.contains(a));
                a.expect("a set holds one asked about").clone()
            };
            let next = sets
                .iter()
                .filter_map(|s| self.next(s).map(|n| (first(s), n)))
                .min_by_key(|(a, _)| spent.get(a).copied().unwrap_or(0));
            let Some((of, a)) = next else {
                return Ok(ConnectSearchEnd::NothingLeft);
            };
            *spent.entry(of).or_default() += 1;
            self.look(&a, run).await?;
        }
    }

    fn others(&self, sets: &[BTreeSet<Address>]) -> Vec<ConnectOthersView> {
        let of_set = |set: &BTreeSet<Address>| {
            let ours: Vec<&Address> = self.asked.iter().filter(|a| set.contains(a)).collect();
            let mut near: BTreeMap<Address, u32> = BTreeMap::new();
            for (m, s) in ours.iter().flat_map(|a| self.web.reach(a)) {
                if !self.asked.contains(&m) && !self.web.is_closed(&m) {
                    let steps = near.entry(m).or_insert(s.steps);
                    *steps = s.steps.min(*steps);
                }
            }
            let mut near: Vec<(u32, Address)> = near.into_iter().map(|(a, s)| (s, a)).collect();
            near.sort();
            (!near.is_empty()).then(|| ConnectOthersView {
                of: names(ours),
                count: near.len() as u32,
                others: names(near.into_iter().map(|(_, m)| m).take(MAX_OTHERS)),
            })
        };
        sets.iter().filter_map(of_set).collect()
    }
}

/// Looks further out from `asked`, starting with what was read already.
pub(super) async fn outward(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    asked: &[Address],
    histories: &[(Address, History)],
    run: &mut Run<'_>,
) -> Outward {
    let mut search = Search {
        provider,
        labels,
        asked,
        web: Web::default(),
        known: BTreeSet::new(),
        receivers: BTreeMap::new(),
        histories: Vec::new(),
        read: 0,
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
    let on_the_way = sets
        .into_iter()
        .flatten()
        .filter(|a| !asked.contains(a))
        .collect();
    Outward {
        on_the_way,
        view: ConnectSearchView {
            read: search.read,
            end,
            others,
        },
        histories: search.histories,
    }
}

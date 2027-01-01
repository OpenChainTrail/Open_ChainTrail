//! The reference Bitcoin trace (ADR-0035 A.8), written from `docs/TRACING.md` §2 "Exact
//! rules for a Bitcoin trace", §3, §5 and §6 alone. Input: the seed, the settings and the data
//! (a recording, or a synthetic graph); output: the report the trace must give.
//!
//! It calls no engine function: only the seed, settings and report types are shared, so the
//! comparison with the engine's report is a check of the engine against the document.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ct_core::{
    Address, AddressSummary, Claim, Confidence, EntityCategory, Label, OutputSpend, ScriptType,
    TxOutput, UtxoTx,
};
use ct_trace::{
    Direction, Flow, FlowRole, Lead, LeadKind, Seed, SeedOutput, SmallBranch, StopReason,
    TraceConfig, TraceReport, TraceStats,
};

use super::label_rules::{self, Labels};
use super::rules::{self, Kind, Muts, Shape};

/// A boundary's coverage key and the mutation that turns it around.
type Alt = (&'static str, fn(&mut Muts));

/// What the trace reads. Each answer is the data, or the data source's error message as the
/// trace would give it.
pub trait Data {
    fn name(&self) -> String;
    fn tx(&self, txid: &str) -> Result<UtxoTx, String>;
    fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>, String>;
    fn summary(&self, address: &Address) -> Result<AddressSummary, String>;
    /// §3.3a deposit forwarding: the first page of the address's confirmed history, newest
    /// first (25 transactions).
    fn history(&self, address: &Address) -> Result<Vec<UtxoTx>, String>;
    /// The next 25 of it, after the last transaction of a full first page.
    fn history_next(&self, address: &Address, after: &str) -> Result<Vec<UtxoTx>, String>;
    /// §3.2: what spent one output, and an address's counts, asked for the score card. An answer
    /// the data lacks leaves the card's fact unread; nothing else.
    fn card_spend(&self, txid: &str, vout: usize) -> Result<Option<OutputSpend>, String> {
        Ok(self.outspends(txid)?.get(vout).cloned())
    }
    fn card_counts(&self, address: &Address) -> Result<AddressSummary, String> {
        self.summary(address)
    }
    /// §3.2 "What spent an output", read only to compare it: all that is asked of it is its
    /// version, lock time, block, and its inputs' sequence numbers and first signatures.
    fn compared(&self, txid: &str) -> Result<UtxoTx, String> {
        self.tx(txid)
    }
    /// §3.2 "Its first history page decides": all that is asked of a transaction there is its id
    /// and its block.
    fn used(&self, address: &Address) -> Result<Vec<UtxoTx>, String> {
        self.history(address)
    }
}

/// How often each rule was reached (the synthetic corpus asserts every one is).
pub type Coverage = BTreeMap<&'static str, u32>;

/// Why a trace is refused: the rule of §2 that refuses it. TRACING.md gives no refusal texts,
/// so only the rule is compared, and when several refuse the same trace it does not say which
/// is reported: every rule that applies is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The seed transaction could not be read (the data source's error).
    SeedUnreadable,
    /// "As of a block, the seed transaction must be confirmed at or below it."
    AsOf,
    /// The chosen output does not exist, or no output pays the address.
    NoSeedOutput,
    /// "A continuation follows `seed_share` sats (0, or more than the amount, is refused)".
    Share,
    /// "A minimum larger than the traced amount ... is refused".
    Minimum,
    /// §2 "Several starts": fewer than 2 or more than 200 starts, a start that is not one
    /// output or one payment, backward, a continuation, an output named by two starts.
    Starts,
}

#[derive(Debug, Clone)]
pub struct Refused {
    pub kinds: Vec<Refusal>,
    pub text: String,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {:?}", self.text, self.kinds)
    }
}

/// A flow note the comparison checks is there (§2 "Flows": an ordinary transaction's edges
/// carry "the channel close, else the verdict's note, else its shape"); the text is not given.
pub const NOTE: &str = "\u{1}a note";
/// A flow whose note TRACING.md does not describe: not compared.
pub const NOTE_ANY: &str = "\u{1}not compared";
/// After a txid in a lead's evidence: a naming TRACING.md counts (§2 "Two passes at the end":
/// an unconfirmed coin's own transaction, the first not confirmed, is named "once"). The
/// reference writes the txid so marked once per naming; the comparison counts how often the
/// engine's evidence text holds the txid.
pub const COUNTED: &str = " \u{1}counted";

/// `MAX_CHAIN_TXS` (§3.4).
const MAX_CHAIN_TXS: u32 = 250;
/// `SMALL_BRANCHES_LISTED` (§2 "Small branches").
const SMALL_LISTED: usize = 200;
/// §2 "Past 200 parts cut by the budget".
const BUDGET_PARTS_LISTED: u32 = 200;
/// §3.3a dormancy.
const DORMANT_AFTER_DAYS: u64 = 90;

/// §3.3b: the title of its lead, no label naming the wallet.
const OWN_WALLET: &str = "Likely service: spent from the same wallet as a busy address";

/// §2 "How tracing proceeds": the default minimum.
pub fn default_min(traced: u64, m: &Muts) -> u64 {
    let min = if traced < 100_000 {
        (traced / 100).max(1)
    } else {
        (traced / 1_000).max(1_000)
    };
    min + u64::from(m.default_min_up)
}

#[derive(Debug, Clone, PartialEq)]
struct Route {
    path: Vec<String>,
    counted: u32,
}

impl Route {
    fn hops(&self) -> usize {
        self.path.len() - 1
    }

    fn then(&self, txid: &str, counted: u32) -> Route {
        let mut path = self.path.clone();
        path.push(txid.to_string());
        Route { path, counted }
    }
}

/// A forward queue entry: one coin.
#[derive(Debug, Clone)]
struct Coin {
    txid: String,
    vout: u32,
    amount: u64,
    route: Route,
    mixed: Option<String>,
    peel: bool,
    /// §5 "The lower bound on Bitcoin": the coin's `certain` part, at most its amount.
    certain: u64,
}

impl Coin {
    fn key(&self) -> String {
        format!("{}:{}", self.txid, self.vout)
    }
}

#[derive(Debug, Clone)]
struct Out {
    /// `None`: the whole transaction (a whole-transaction seed traced back).
    vout: Option<u32>,
    address: Option<Address>,
    amount: u64,
}

/// A backward queue entry: a transaction with its traced outputs.
#[derive(Debug, Clone)]
struct Branch {
    txid: String,
    outs: Vec<Out>,
    route: Route,
    mixed: Option<String>,
    peel: bool,
}

#[derive(Debug, Clone)]
enum Check {
    Busy(Confidence),
    /// §3.3a deposit forwarding held at the address; the label its spends name it by.
    Deposit(Option<Box<Label>>),
    /// §3.8: a swap network's vault, and which network's where its payments say so.
    Vault(Option<&'static str>),
    /// §2 "Labels during a trace": the address has a label the trace stops at.
    Label(Box<Label>),
    Plain,
    /// The whole error text ("address check failed: …" or "address history could not be
    /// read: …").
    Failed(String),
}

enum Fail {
    Budget,
    Error(String),
}

/// One part of a lead before merging.
struct Part {
    kind: LeadKind,
    title: String,
    category: Option<EntityCategory>,
    address: Option<Address>,
    via: Option<Address>,
    txid: String,
    vout: Option<u32>,
    mixed: Option<String>,
    amount: u64,
    /// §5 "The lower bound on Bitcoin": this part's `certain`.
    certain: u64,
    time: Option<u64>,
    path: Vec<String>,
    claim: Claim,
}

/// The place a lead stands for when it ends at a coin (forward) or an input / traced output
/// (backward): everything but kind, title, category and claim.
#[derive(Clone)]
struct At {
    address: Option<Address>,
    via: Option<Address>,
    txid: String,
    vout: Option<u32>,
    mixed: Option<String>,
    time: Option<u64>,
    path: Vec<String>,
    /// Forward, the coin's (amount, certain): a part of *a* sats gets *a* − (amount −
    /// certain), at least 0. Backward none: all of an unmixed part, none of a mixed one.
    sure: Option<(u64, u64)>,
}

/// §2 "The report": the seed as text.
fn seed_text(seed: &Seed) -> String {
    match seed {
        Seed::Output { txid, vout } => format!("{txid}:{vout}"),
        Seed::Payment { txid, address } => format!("{txid} → {address}"),
        Seed::Tx { txid } => txid.clone(),
        Seed::Several { starts } => format!(
            "{} starts: {}",
            starts.len(),
            starts.iter().map(seed_text).collect::<Vec<_>>().join("; ")
        ),
    }
}

fn inference(heuristic: &str, confidence: Confidence) -> Claim {
    Claim::Inference {
        heuristic: heuristic.to_string(),
        confidence,
        evidence: Vec::new(),
    }
}

/// What the score card (§3.2) knows of a payment's two outputs: the points of the payment
/// itself, and of each fact every value it could have (one, once read).
struct Open {
    own: [i32; 2],
    habits: [Vec<i32>; 2],
    new: [Vec<bool>; 2],
}

impl Open {
    /// Every answer the card can give, with each value the facts not read could have.
    fn answers(&self, m: &Muts) -> Vec<rules::Card> {
        let mut all = Vec::new();
        for &a in &self.habits[0] {
            for &b in &self.habits[1] {
                for &new_a in &self.new[0] {
                    for &new_b in &self.new[1] {
                        let points = [self.own[0] + a, self.own[1] + b];
                        all.push(rules::card(points, [new_a, new_b], m));
                    }
                }
            }
        }
        all
    }
}

/// Step 10's verdict that a transaction is a service: its shape's level, the label that names it
/// with the level that gives.
#[derive(Debug, Clone)]
struct Service {
    level: Confidence,
    name: Option<(Label, Confidence)>,
}

/// §3.3b: the level, and the label where one names the wallet.
type OwnWallet = Option<(Confidence, Option<Label>)>;

struct St<'a> {
    data: &'a dyn Data,
    /// Empty with labels off.
    labels: &'a Labels,
    /// The same, as they speak of whoever spends the coins there.
    spenders: &'a Labels,
    labels_seen: BTreeMap<Address, Label>,
    m: &'a Muts,
    cov: Coverage,
    dir: Direction,
    min: u64,
    /// The minimum is the default one (none given).
    default_min: bool,
    max_hops: u32,
    max_txs: u32,
    max_chain: u32,
    as_of: Option<u64>,
    stop: Confidence,
    checks_on: bool,
    /// §3.2: the trace asks the score card beside the signals.
    card_on: bool,
    /// Seed outputs that are exempt (a trace from one output or a payment, or from several
    /// starts, which is "as from one output or a payment").
    exempt_coins: HashSet<(String, u32)>,
    /// Seed outputs, for "wholly traced funds never mixed" (§6).
    seed_coins: HashSet<(String, u32)>,
    /// A trace from several starts (§2 "Several starts"): a part that reaches a seed output is
    /// not queued (§2 "Order of work").
    several: bool,
    /// Seed outputs a part has reached (coverage only).
    at_start_seen: HashSet<String>,
    start_mixed: Option<String>,
    start_addrs: HashSet<Address>,
    fetched: HashMap<String, UtxoTx>,
    txs_examined: u32,
    chain_txs: u32,
    sampled: HashMap<String, UtxoTx>,
    /// §3.4c "Reading": what that rule read, an allowance of its own.
    home_read: HashMap<String, UtxoTx>,
    spends: HashMap<String, Vec<OutputSpend>>,
    /// The guess used per transaction, where the card was asked (§3.2).
    guesses: HashMap<String, rules::Guess>,
    checks: HashMap<Address, Check>,
    /// Busy addresses known from §3.3b alone: no page of theirs was asked for yet.
    only_busy: BTreeSet<Address>,
    /// Activities read (§3.3b reads one without the rest of an address check).
    activities: HashMap<Address, Result<AddressSummary, String>>,
    addresses_checked: u32,
    checks_failed: u32,
    checks_skipped: u32,
    start_failed: u32,
    routes: HashMap<String, Route>,
    /// Pro-rata state per transaction (§5): T, what each part received, the loss.
    t_in: HashMap<String, u64>,
    got: HashMap<String, Vec<u64>>,
    /// §5 lower bound per transaction: S, and what each part's coins got as bound.
    s_in: HashMap<String, u64>,
    bound_got: HashMap<String, Vec<u64>>,
    loss: HashMap<String, i128>,
    /// A forward CoinJoin's matched change per input: T and what the change received.
    cj_in: HashMap<(String, usize), (u64, u64)>,
    /// Forward verdicts (`Some`: a service stop).
    verdicts: HashMap<String, Option<Service>>,
    /// Forward verdicts of §3.3b.
    own_verdicts: HashMap<String, OwnWallet>,
    /// Whether §3.4b is asked, and what it said of each payment asked about.
    runs_on: bool,
    /// Whether §3.4c is asked, and what it said per first payment and address type.
    homes_on: bool,
    homes: HashMap<(String, ScriptType), Option<Label>>,
    past: bool,
    runs: HashMap<String, Option<Option<Label>>>,
    /// Transactions §3.3b leaves alone as a perpetrator's own: that verdict is the edges' note.
    own_noted: HashSet<String>,
    clean_through: HashSet<String>,
    passed1: HashSet<String>,
    sample_failed_at: HashSet<String>,
    failed_fetches: u32,
    fq: Vec<Coin>,
    bq: Vec<Branch>,
    fheld: Vec<Coin>,
    bheld: Vec<Branch>,
    leads: Vec<Lead>,
    lead_index: HashMap<String, usize>,
    flows: Vec<Flow>,
    flow_index: HashMap<String, usize>,
    small: Vec<SmallBranch>,
    below: u64,
    budget_parts: u32,
    peel_steps: u32,
}

/// Run the reference. `Err` when the trace is refused (or the seed cannot be read).
pub fn trace(
    seed: &Seed,
    cfg: &TraceConfig,
    data: &dyn Data,
    labels: &Labels,
    m: &Muts,
) -> (Result<TraceReport, Refused>, Coverage) {
    let spenders = &label_rules::spenders(labels, m);
    let mut st = St {
        data,
        labels,
        spenders,
        labels_seen: BTreeMap::new(),
        m,
        cov: Coverage::new(),
        dir: cfg.direction,
        min: 0,
        default_min: cfg.min_amount.is_none(),
        max_hops: cfg.max_hops,
        max_txs: cfg.max_txs,
        max_chain: cfg.max_chain_steps.unwrap_or(MAX_CHAIN_TXS),
        as_of: cfg.as_of_height,
        stop: cfg.stop_confidence,
        checks_on: cfg.check_addresses,
        card_on: cfg.change_card,
        exempt_coins: HashSet::new(),
        seed_coins: HashSet::new(),
        several: false,
        at_start_seen: HashSet::new(),
        start_mixed: None,
        start_addrs: HashSet::new(),
        fetched: HashMap::new(),
        txs_examined: 0,
        chain_txs: 0,
        sampled: HashMap::new(),
        home_read: HashMap::new(),
        spends: HashMap::new(),
        guesses: HashMap::new(),
        checks: HashMap::new(),
        only_busy: BTreeSet::new(),
        activities: HashMap::new(),
        addresses_checked: 0,
        checks_failed: 0,
        checks_skipped: 0,
        start_failed: 0,
        routes: HashMap::new(),
        t_in: HashMap::new(),
        got: HashMap::new(),
        s_in: HashMap::new(),
        bound_got: HashMap::new(),
        loss: HashMap::new(),
        cj_in: HashMap::new(),
        verdicts: HashMap::new(),
        own_verdicts: HashMap::new(),
        runs_on: cfg.batch_runs,
        homes_on: cfg.change_home,
        homes: HashMap::new(),
        past: cfg.past_start,
        runs: HashMap::new(),
        own_noted: HashSet::new(),
        clean_through: HashSet::new(),
        passed1: HashSet::new(),
        sample_failed_at: HashSet::new(),
        failed_fetches: 0,
        fq: Vec::new(),
        bq: Vec::new(),
        fheld: Vec::new(),
        bheld: Vec::new(),
        leads: Vec::new(),
        lead_index: HashMap::new(),
        flows: Vec::new(),
        flow_index: HashMap::new(),
        small: Vec::new(),
        below: 0,
        budget_parts: 0,
        peel_steps: 0,
    };
    let r = st.run(seed, cfg);
    (r, st.cov)
}

impl St<'_> {
    fn hit(&mut self, rule: &'static str) {
        *self.cov.entry(rule).or_default() += 1;
    }

    // ---- §3.2 the change guess used, with the score card ----

    /// §3.2: the change guess the trace uses. The table's rows are counted.
    fn change_used(&mut self, tx: &UtxoTx) -> rules::Guess {
        if !self.card_on {
            return rules::change(tx, self.m);
        }
        if !rules::card_asked(tx, self.m) {
            self.hit("card: not asked");
            let spendable = rules::spendable(tx).len();
            if spendable == 2 && tx.outputs.len() == 3 {
                self.hit("card: not asked, an OP_RETURN beside two outputs");
            }
            if spendable == 1 && tx.outputs.len() == 2 {
                self.hit("card: not asked, an OP_RETURN as one of two outputs");
            }
            let mut m = *self.m;
            m.card_several ^= true;
            if rules::card_asked(tx, &m)
                && let Some(why) = rules::several_parties(tx, self.m)
            {
                self.hit(why);
            }
            return rules::change(tx, self.m);
        }
        if let Some(g) = self.guesses.get(&tx.txid) {
            return *g;
        }
        let signals = rules::change_guess(tx, self.m).map(|g| (g.0, g.1));
        let card = self.ask_card(tx, signals);
        let used = rules::guess_used(signals, card, self.m);
        self.hit("card: asked");
        let same = |p: usize| signals.is_some_and(|s| s.0 == p);
        let level = signals.map(|s| s.1);
        self.hit(match (card, level) {
            (rules::Card::Names(p), Some(Confidence::High)) if same(p) => {
                "card names the signals' output (High)"
            }
            (rules::Card::Names(p), Some(Confidence::Medium)) if same(p) => {
                "card names the signals' output (Medium)"
            }
            (rules::Card::Names(p), _) if same(p) => "card names the signals' output (Low)",
            (rules::Card::Names(_), Some(_)) => "card names the other output",
            (rules::Card::Names(_), None) => "card names, the signals silent",
            (rules::Card::Leans(p), Some(Confidence::High)) if same(p) => {
                "card leans to the signals' output (High)"
            }
            (rules::Card::Leans(p), Some(Confidence::Medium)) if same(p) => {
                "card leans to the signals' output (Medium)"
            }
            (rules::Card::Leans(p), _) if same(p) => "card leans to the signals' output (Low)",
            (rules::Card::Leans(_), _) => "card leans to an output the signals do not name",
            (rules::Card::Silent, Some(Confidence::High)) => "card silent, the signals High",
            (rules::Card::Silent, Some(Confidence::Medium)) => "card silent, the signals Medium",
            (rules::Card::Silent, _) => "card silent, the signals Low or none",
        });
        let peel = |g: rules::Guess| rules::peel_step_of(tx, g.map(|g| g.0), self.m);
        match (peel(rules::change(tx, self.m)), peel(used)) {
            (Some(_), None) => self.hit("card: a peel step no longer one"),
            (None, Some(_)) => self.hit("card: a peel step made one"),
            _ => {}
        }
        self.guesses.insert(tx.txid.clone(), used);
        used
    }

    /// §3.2: "Where something cannot be read, the card is still used if the facts that can be
    /// read settle that, whatever the others are; if they do not, it is silent and leans to
    /// nothing." "that": the guess used. Every fact is read here; one that cannot be is
    /// kept as the list of its values.
    fn ask_card(&mut self, tx: &UtxoTx, signals: rules::Guess) -> rules::Card {
        let any = rules::possible_habit_points(tx, self.m);
        let mut open = Open {
            own: [0, 1].map(|p| rules::card_payment_points(tx, p, self.m)),
            habits: [any.clone(), any],
            new: [vec![false, true], vec![false, true]],
        };
        self.read_card(tx, &mut open);
        let whole = (0..2).all(|p| open.habits[p].len() == 1 && open.new[p].len() == 1);
        if !whole && self.m.card_unreadable_plain {
            open.habits = open.habits.map(|h| if h.len() == 1 { h } else { vec![0] });
            open.new = open.new.map(|n| if n.len() == 1 { n } else { vec![true] });
        } else if !whole {
            let m = self.m;
            let said = |c: &rules::Card| rules::guess_used(signals, *c, m);
            let answers = open.answers(m);
            let settled = answers.iter().all(|c| said(c) == said(&answers[0]));
            if !settled || m.card_reads_all {
                self.hit("card: silent for a fact that could not be read");
                return rules::Card::Silent;
            }
            self.hit("card: settled without a fact that could not be read");
            return answers[0];
        }
        let points = [0, 1].map(|p| open.own[p] + open.habits[p][0]);
        let new = [0, 1].map(|p| open.new[p][0]);
        if let Some((p, lead)) = rules::card_lead(points, new, self.m) {
            let key = match (new[p], lead) {
                (true, 24) => Some("card: a lead of 24"),
                (true, 25) => Some("card: a lead of 25"),
                (true, 45) => Some("card: a lead of 45"),
                (true, 46) => Some("card: a lead of 46"),
                (false, 46..) => Some("card: a lead of 46 or more at a used address"),
                _ => None,
            };
            if let Some(k) = key {
                self.hit(k);
            }
        }
        rules::card(points, new, self.m)
    }

    /// Reads the facts of `tx`'s two outputs into `open`, each that can be read.
    fn read_card(&mut self, tx: &UtxoTx, open: &mut Open) {
        // "A spend the card read does not count as known to the trace".
        if self.m.card_spends_known {
            let _ = self.read_spends(&tx.txid);
        }
        // What spent each output: `Ok(None)` nothing (that counts), `Err` not told.
        let by: [Result<Option<String>, ()>; 2] =
            [0, 1].map(|p| match self.data.card_spend(&tx.txid, p) {
                Ok(s) => self.card_spender(s.as_ref()),
                Err(_) => {
                    self.hit("card: spends not readable");
                    Err(())
                }
            });
        let one = matches!(&by, [Ok(Some(a)), Ok(Some(b))] if a == b);
        if one {
            // The same points for both outputs: no lead depends on them.
            self.hit("card: one transaction spent both outputs");
        }
        for p in 0..2 {
            open.habits[p] = match &by[p] {
                _ if one => vec![0],
                Ok(None) => vec![0],
                Ok(Some(id)) => match self.data.compared(id) {
                    Ok(t) => {
                        self.count_habits(tx, &t);
                        let rows = rules::other_habits(tx, &t, self.m);
                        vec![rules::habit_points(rows, self.m)]
                    }
                    Err(_) => {
                        self.hit("card: spending transaction not readable");
                        continue;
                    }
                },
                Err(()) => continue,
            };
        }
        for p in 0..2 {
            let Some(a) = tx.outputs[p].address.clone() else {
                continue;
            };
            if let Some(new) = self.new_address(tx, &a, &by) {
                open.new[p] = vec![new];
            }
        }
    }

    /// §3.2 "What spent an output": the spending transaction's id; `None` when it is not seen
    /// spent ("in a trace as of a block, a later spend had not happened. An unconfirmed spend
    /// counts as none").
    fn card_spender(&mut self, s: Option<&OutputSpend>) -> Result<Option<String>, ()> {
        let Some(s) = s else {
            self.hit("card: no spend record for an output");
            return Err(());
        };
        if !s.spent {
            return Ok(None);
        }
        if s.block.is_none() && !self.m.card_unconfirmed_seen {
            self.hit("card: an unconfirmed spend counts as none");
            return Ok(None);
        }
        if !self.made(s) && !self.m.card_asof_ignored {
            self.hit("card: a spend after the as-of block counts as none");
            return Ok(None);
        }
        if s.spending_txid.is_none() {
            self.hit("card: spent without the spending transaction");
        }
        s.spending_txid.clone().map(Some).ok_or(())
    }

    fn count_habits(&mut self, pay: &UtxoTx, by: &UtxoTx) {
        let rows = rules::other_habits(pay, by, self.m);
        let keys = [
            "card: spent by another version",
            "card: spent with another lock-time habit",
            "card: spent with another sequence habit",
            "card: spent with another signature habit",
        ];
        for (on, k) in rows.into_iter().zip(keys) {
            if on {
                self.hit(k);
            }
        }
        for t in [pay, by] {
            let below = t
                .block
                .as_ref()
                .map(|b| b.height.saturating_sub(t.locktime.into()));
            if t.locktime != 0 && below == Some(101) {
                self.hit("card: a lock time 101 below the block");
            }
            if t.locktime != 0 && below == Some(102) {
                self.hit("card: a lock time 102 below the block");
            }
        }
    }

    /// §3.2: "*Its address is new* when it was paid exactly once in its whole history (that
    /// payment is this one). With 25 or more transactions it is not new. Otherwise its first
    /// history page decides".
    /// `by` is what spent the payment's two outputs, which tells which transaction of its own
    /// block came after it. `None`: what can be read does not tell.
    fn new_address(
        &mut self,
        pay: &UtxoTx,
        a: &Address,
        by: &[Result<Option<String>, ()>; 2],
    ) -> Option<bool> {
        let counts = self.data.card_counts(a);
        if counts.is_err() {
            self.hit("card: an address not readable");
        }
        // Where the counts cannot be read, the page alone can still tell.
        let (paid, txs) = counts.map_or((0, 0), |s| (s.received_outputs, s.tx_count));
        if paid == 1 && !self.m.card_once_page {
            self.hit("card: address paid exactly once");
            return Some(true);
        }
        let too_many = if self.m.card_busy_24 {
            24
        } else if self.m.card_busy_26 {
            26
        } else {
            25
        };
        if txs == 24 {
            self.hit("card: address with 24 transactions");
        }
        if txs == 25 {
            self.hit("card: address with 25 transactions");
        }
        if txs >= too_many {
            self.hit("card: address with 25 or more transactions");
            return Some(false);
        }
        let Ok(page) = self.data.used(a) else {
            self.hit("card: an address history not readable");
            return None;
        };
        if page.len() as u64 >= too_many {
            self.hit("card: a full page, the counts not readable");
            return Some(false);
        }
        let new = rules::page_says_new(pay, &page, by, self.m)?;
        let earlier =
            |t: &UtxoTx| t.block.as_ref().map(|b| b.height) < pay.block.as_ref().map(|b| b.height);
        let same = |t: &UtxoTx| {
            t.txid != pay.txid
                && t.block.as_ref().map(|b| b.height) == pay.block.as_ref().map(|b| b.height)
        };
        self.hit(match (new, page.iter().any(earlier)) {
            (true, _) if page.iter().any(same) => {
                "card: new, spent on from this payment in the same block"
            }
            (true, _) => "card: new by its history page",
            (false, true) => "card: used in an earlier block",
            (false, false) => "card: used in the same block",
        });
        Some(new)
    }

    // ---- limits ----

    /// §2 step 1: "under the minimum".
    fn small_amount(&mut self, amount: u64) -> bool {
        if amount == self.min && self.default_min && self.min >= 100_000 {
            self.hit("part exactly at a default minimum of 0.1%");
        }
        if self.m.min_le {
            amount <= self.min
        } else {
            amount < self.min
        }
    }

    /// "Counted hops at least `max-hops`".
    fn at_limit(&self, counted: u32) -> bool {
        if self.m.hop_off {
            counted > self.max_hops
        } else {
            counted >= self.max_hops
        }
    }

    fn chain_left(&self) -> bool {
        if self.m.peel_allowance {
            self.chain_txs <= self.max_chain
        } else {
            self.chain_txs < self.max_chain
        }
    }

    /// Transactions fetched to follow funds, the seed included, peel-chain steps not.
    fn budget_used(&mut self) -> u32 {
        let used = self.txs_examined - self.chain_txs;
        if used < self.max_txs && used + self.failed_fetches >= self.max_txs {
            self.hit("budget decided with a failed fetch not counted");
        }
        used
    }

    /// §2 step 4: "As of a block, a spend in a later block, or not confirmed, is not made."
    fn made(&self, s: &OutputSpend) -> bool {
        if !s.spent {
            return false;
        }
        match self.as_of {
            None => true,
            Some(h) => s.block.as_ref().is_some_and(|b| {
                if self.m.asof_strict {
                    b.height < h
                } else {
                    b.height <= h
                }
            }),
        }
    }

    // ---- reads ----

    /// Fetch to follow funds (`chain`: as a peel-chain step).
    fn fetch(&mut self, txid: &str, chain: bool) -> Result<(), String> {
        let t = self
            .data
            .tx(txid)
            .inspect_err(|_| self.failed_fetches += 1)?;
        self.fetched.insert(txid.to_string(), t);
        self.txs_examined += 1;
        if chain {
            self.chain_txs += 1;
            self.hit("chain step fetched");
        }
        Ok(())
    }

    /// §2 "Transactions fetched only to look at".
    fn sample(&mut self, txid: &str) -> Result<UtxoTx, Fail> {
        if let Some(t) = self.fetched.get(txid) {
            return Ok(t.clone());
        }
        if let Some(t) = self.sampled.get(txid) {
            return Ok(t.clone());
        }
        if self.sampled.len() as u32 >= self.max_txs {
            self.hit("sample past the allowance");
            return Err(Fail::Budget);
        }
        match self.data.tx(txid) {
            Ok(t) => {
                self.sampled.insert(txid.to_string(), t.clone());
                Ok(t)
            }
            Err(e) => {
                self.hit("sample data error");
                Err(Fail::Error(format!(
                    "could not check this transaction's inputs: {e}"
                )))
            }
        }
    }

    fn read_spends(&mut self, txid: &str) -> Result<Vec<OutputSpend>, String> {
        if let Some(s) = self.spends.get(txid) {
            return Ok(s.clone());
        }
        let s = self.data.outspends(txid)?;
        self.spends.insert(txid.to_string(), s.clone());
        Ok(s)
    }

    /// As [`Self::read_spends`], for a rule that only looks: past the budget these are not known (§2,
    /// "Limits limit requests too").
    fn look_at_spends(&mut self, txid: &str) -> Result<Vec<OutputSpend>, String> {
        match self.spends.get(txid) {
            Some(s) => Ok(s.clone()),
            None => self.data.outspends(txid),
        }
    }

    /// §2 step 3: an address check, with its budget. `None`: not an endpoint.
    fn check(&mut self, a: &Address) -> Check {
        // "only labels apply" with address checks off, so a label comes first.
        if let Some(l) = self.labels.get(a).cloned() {
            if label_rules::stops(&l, self.stop, self.m) {
                return Check::Label(Box::new(l));
            }
            self.see(&l);
            if label_rules::through(&l, self.m) && !self.m.label_through_checked {
                self.hit("label followed through");
                return Check::Plain;
            }
            self.hit("label below the stop level");
        }
        if !self.checks_on {
            return Check::Plain;
        }
        let whole = !self.only_busy.remove(a);
        if let Some(c) = self.checks.get(a).cloned().filter(|_| whole) {
            self.hit("address check reused");
            return self.endpoint_at_stop(c);
        }
        let Some(read) = self.activity(a) else {
            return Check::Plain;
        };
        let c = match read {
            Ok(s) => match rules::busy(&s) {
                Some(level) => {
                    self.hit(if level == Confidence::High {
                        "busy address High"
                    } else {
                        "busy address Medium"
                    });
                    self.handed_on(a, &s).unwrap_or(Check::Busy(level))
                }
                None => self.deposit_check(a, &s),
            },
            Err(e) => Check::Failed(format!("address check failed: {e}")),
        };
        self.checks.insert(a.clone(), c.clone());
        self.endpoint_at_stop(c)
    }

    /// §2: "listed as \"labelled addresses passed through\"", once an address. A label that ends
    /// a part is its lead, and is not listed.
    fn see(&mut self, l: &Label) {
        self.labels_seen
            .entry(l.address.clone())
            .or_insert_with(|| l.clone());
    }

    /// §2, of the seed address: "Its label, if any, is listed." Of a whole transaction forward the
    /// outputs are checked like any other address, so nothing is listed here; backward they are
    /// the addresses the trace starts from, each that got something.
    fn see_starts(&mut self, whole: Option<&UtxoTx>) {
        let at: Vec<Address> = match whole {
            Some(_) if self.dir == Direction::Forward => Vec::new(),
            Some(tx) => {
                let paid = tx.outputs.iter().filter(|o| o.value > 0);
                paid.filter_map(|o| o.address.clone()).collect()
            }
            None => self.start_addrs.iter().cloned().collect(),
        };
        for a in at {
            if let Some(l) = self.labels.get(&a).cloned() {
                self.hit("label of a start address listed");
                self.see(&l);
            }
        }
    }

    /// §2: "the edge says which label decided it", and a label passed through is listed: of
    /// several the most certain, of equally certain ones the first in input order.
    fn see_holder(&mut self, tx: &UtxoTx) {
        let held = label_rules::deciding_holder(tx, self.labels, self.stop, self.m);
        if let Some(l) = held {
            self.see(&l);
        }
    }

    /// An address's activity, read once; `None` past the address-check budget.
    fn activity(&mut self, a: &Address) -> Option<Result<AddressSummary, String>> {
        if let Some(r) = self.activities.get(a) {
            return Some(r.clone());
        }
        let budget = (3 * self.max_txs).max(50);
        if self.addresses_checked >= budget {
            self.checks_skipped += 1;
            self.hit("address check skipped (budget)");
            return None;
        }
        self.addresses_checked += 1;
        let r = self.data.summary(a);
        if r.is_err() {
            self.checks_failed += 1;
            self.hit("address check failed");
        }
        self.activities.insert(a.clone(), r.clone());
        Some(r)
    }

    /// §3.3b "The wallet that spent the coin": the level at which it stops and the label that
    /// names it, `None` where it does not; `Err` where an address it needs could not be read.
    fn own_wallet(&mut self, tx: &UtxoTx) -> Result<OwnWallet, String> {
        let (labels, stop, m) = (self.spenders, self.stop, self.m);
        let spent: BTreeSet<&Address> = tx
            .inputs
            .iter()
            .filter_map(|i| i.address.as_ref())
            .collect();
        if spent.len() < 2 || (!self.checks_on && labels.is_empty()) {
            return Ok(None);
        }
        // "no sign of §3.5 shows that several parties built it, but for ... gets back more".
        let several = rules::built_by_several(tx, m);
        let paid: Vec<&Address> = tx
            .outputs
            .iter()
            .filter_map(|o| o.address.as_ref())
            .collect();
        let returns = paid.iter().any(|a| spent.contains(a));
        if let Some(why) = several.filter(|_| returns && self.checks_on) {
            self.hit(why);
        }
        let mut look: Vec<&Address> = Vec::new();
        for a in &paid {
            if spent.contains(a) && !look.contains(a) {
                look.push(a);
            }
        }
        let labelled = |a: &Address| {
            let l = labels.get(a);
            l.filter(|l| label_rules::stops(l, stop, m))
                .filter(|l| l.category != EntityCategory::Sanctioned || m.own_label_sanction)
        };
        let named_back = look.iter().any(|a| labelled(a).is_some());
        if several.is_some() && !m.own_several {
            if named_back {
                self.hit("own wallet: named, in a transaction several parties built");
            }
            return Ok(None);
        }
        if !named_back && spent.iter().any(|a| labelled(a).is_some()) {
            self.hit("own wallet: a labelled address not paid back to");
        }
        if m.own_any_input {
            look.extend(spent.iter().filter(|a| !paid.contains(a)));
        } else if m.own_label_no_back {
            let more = spent.iter().filter(|a| !paid.contains(a));
            look.extend(more.filter(|a| labelled(a).is_some()));
        }
        // "nothing stops where labels the trace stops at name two services among the inputs".
        if !look.is_empty() {
            let two = |m: &Muts| label_rules::two_services(tx, labels, stop, m);
            let mut other = *m;
            other.label_letter_case ^= true;
            if two(m) != two(&other) {
                self.hit("own wallet: one name in two letter cases");
            }
            if two(m) && !m.own_two_names {
                self.hit("own wallet: two services named");
                return Ok(None);
            }
        }
        for a in look {
            let Some(v) = self.own_look(a)? else {
                continue;
            };
            // "or where a perpetrator's labelled addresses are at least half of the input addresses
            // (their own wallet: followed)". Where it would have stopped, that verdict is the edge's note (DISAGREEMENTS.md,
            // "Labels", 46).
            if label_rules::holders_own(tx, labels, stop, m) && !m.own_label_half {
                self.hit("own wallet: a perpetrator's own");
                self.see_holder(tx);
                self.own_noted.insert(tx.txid.clone());
                return Ok(None);
            }
            return Ok(Some(v));
        }
        Ok(None)
    }

    /// One address the transaction pays back to (§3.3b).
    fn own_look(&mut self, a: &Address) -> Result<OwnWallet, String> {
        let label = self.labels.get(a).cloned();
        if let Some(l) = label {
            if label_rules::through(&l, self.m) {
                self.hit("own wallet: a followed address passed over");
                return Ok(None);
            }
            if label_rules::stops(&l, self.stop, self.m) {
                if l.category != EntityCategory::Sanctioned || self.m.own_label_sanction {
                    let level = l.claim.confidence();
                    let level = if self.m.own_label_high {
                        level
                    } else {
                        level.min(Confidence::Medium)
                    };
                    if level < self.stop && !self.m.label_any_confidence {
                        self.hit("own wallet: a label, below the stop level");
                        return Ok(None);
                    }
                    self.hit("own wallet: named by a label");
                    return Ok(Some((level, Some(l))));
                }
                self.hit("own wallet: a sanctions label names nobody");
            } else {
                self.hit("own wallet: a low label names nobody");
            }
        }
        if !self.checks_on {
            return Ok(None);
        }
        let level = match self.activity(a) {
            None => return Ok(None),
            Some(Err(e)) => {
                let e = format!("address check failed: {e}");
                self.checks.insert(a.clone(), Check::Failed(e.clone()));
                self.hit("own wallet: an address could not be read");
                return Err(e);
            }
            Some(Ok(s)) => rules::busy(&s),
        };
        let Some(level) = level else {
            self.hit("own wallet: paid back to a quiet address");
            return Ok(None);
        };
        // Known from here on, as from any check.
        if !self.checks.contains_key(a) {
            self.only_busy.insert(a.clone());
        }
        (self.checks.entry(a.clone())).or_insert(Check::Busy(level));
        let level = if self.m.own_high {
            level
        } else {
            level.min(Confidence::Medium)
        };
        if level >= self.stop {
            self.hit("own wallet: paid back to a busy address");
            return Ok(Some((level, None)));
        }
        self.hit("own wallet: below the stop level");
        Ok(None)
    }

    /// The title, category and claim of §3.3b's lead.
    fn own_end(&mut self, level: Confidence, l: Option<Label>) -> (String, EntityCategory, Claim) {
        match l.map(|l| self.spenders.get(&l.address).cloned().unwrap_or(l)) {
            Some(l) => (
                format!(
                    "Likely {}: spent from the same wallet",
                    label_rules::shown(&l)
                ),
                l.category,
                inference("label.same_wallet", level),
            ),
            None => (
                OWN_WALLET.into(),
                EntityCategory::UnknownService,
                inference("service.same_wallet", level),
            ),
        }
    }

    /// §3.3a deposit forwarding, where the busy-address rule did not stop: "forward only, …
    /// the stop level is Medium or lower, the trace is not run as of a block, … at least 6
    /// transactions". One page read, counted against the address-check budget.
    fn deposit_check(&mut self, a: &Address, s: &AddressSummary) -> Check {
        if self.dir != Direction::Forward
            || self.stop > Confidence::Medium
            || self.as_of.is_some()
            || s.tx_count < 6
        {
            return Check::Plain;
        }
        let budget = (3 * self.max_txs).max(50);
        if self.addresses_checked >= budget {
            self.checks_skipped += 1;
            self.hit("deposit history skipped (budget)");
            return Check::Plain;
        }
        self.addresses_checked += 1;
        self.hit("deposit rule tried");
        let page = match self.data.history(a) {
            Ok(p) => p,
            Err(e) => {
                self.checks_failed += 1;
                self.hit("deposit history could not be read");
                return Check::Failed(format!("address history could not be read: {e}"));
            }
        };
        // "It is asked before the deposit rule, of the same page."
        let listed = |x: &Address| self.labels.get(x).map(|l| l.entity.clone());
        if let Some(network) = rules::vault(a, &page, listed, self.m) {
            self.hit(match network {
                Some(_) => "a swap network's vault, named",
                None => "a swap network's vault without a name",
            });
            return Check::Vault(network);
        }
        let found = rules::deposit(a, &page, self.m);
        let real = found.is_some();
        let alts: [Alt; 4] = [
            ("deposit: a sweep at exactly 14 days decided", |m| {
                m.deposit_days_lt ^= true
            }),
            ("deposit: 3 receipts against 4 decided", |m| {
                m.deposit_receipts_four ^= true
            }),
            ("deposit: a full page's oldest block decided", |m| {
                m.deposit_full_keep ^= true
            }),
            ("deposit: exactly 80% co-spent decided", |m| {
                m.deposit_co_gt ^= true
            }),
        ];
        for (key, flip) in alts {
            let mut m = *self.m;
            flip(&mut m);
            if rules::deposit(a, &page, &m).is_some() != real {
                self.hit(key);
            }
        }
        let Some(found) = found else {
            return Check::Plain;
        };
        self.hit("deposit rule holds");
        let name = label_rules::deposit_name(&found.paid, self.labels, self.stop, self.m)
            .inspect(|_| self.hit("deposit named by the wallet every sweep paid"))
            .or_else(|| self.deposit_named_elsewhere(a, &found.swept))
            .or_else(|| self.deposit_named_by_two_pages(a, page, budget));
        Check::Deposit(name.map(Box::new))
    }

    /// §3.3a "A busy address that hands everything on": its deposit address's lead, with a name; `None`
    /// leaves it a busy wallet. A page not read says nothing.
    fn handed_on(&mut self, a: &Address, s: &AddressSummary) -> Option<Check> {
        let asked = self.dir == Direction::Forward
            && self.as_of.is_none()
            && self.stop <= Confidence::Medium;
        if !asked {
            return None;
        }
        if self.addresses_checked >= (3 * self.max_txs).max(50) {
            self.checks_skipped += 1;
            return None;
        }
        self.addresses_checked += 1;
        self.hit("busy address: page read");
        let Ok(page) = self.data.history(a) else {
            self.checks_failed += 1;
            return None;
        };
        let spends = rules::spends_read(a, &page);
        let half =
            s.spent_outputs * 100 >= s.tx_count * 45 && s.spent_outputs * 100 <= s.tx_count * 55;
        if half
            && !self.m.handed_on_never
            && let Some(l) = label_rules::handed_on(a, &spends, self.labels, self.stop, self.m)
        {
            self.hit("busy address named by accounts elsewhere");
            return Some(Check::Deposit(Some(Box::new(l))));
        }
        self.busy_swept(a, &spends)
    }

    /// §3.3a "A busy address swept with others".
    fn busy_swept(&mut self, a: &Address, spends: &[UtxoTx]) -> Option<Check> {
        if self.m.busy_swept_never || !label_rules::busy_swept(a, spends, self.m) {
            return None;
        }
        let l = if let Some(l) = self.deposit_named_beside(a, spends) {
            self.hit("busy address named by what was spent with it");
            l
        } else {
            let others = spends.iter().flat_map(label_rules::input_addresses);
            if others
                .into_iter()
                .any(|x| x != a && self.labels.contains_key(x))
                && !self.m.busy_swept_named
            {
                self.hit("busy address: names beside it fall short");
                return None;
            }
            let l = label_rules::deposit_some(spends, self.labels, self.stop, self.m)?;
            self.hit("busy address named by a wallet some sweeps paid");
            l
        };
        Some(Check::Deposit(Some(Box::new(l))))
    }

    /// §3.3a deposit forwarding, "Nobody named, and the page full": one more page, counted against
    /// the same budget, and the third place asked over the spends of both. Not read, no name.
    fn deposit_named_by_two_pages(
        &mut self,
        a: &Address,
        mut page: Vec<UtxoTx>,
        budget: u32,
    ) -> Option<Label> {
        if page.len() < 25 || self.m.deposit_one_page {
            return None;
        }
        if self.addresses_checked >= budget {
            self.checks_skipped += 1;
            return None;
        }
        self.addresses_checked += 1;
        self.hit("deposit: a second page read");
        let after = page.last()?.txid.clone();
        match self.data.history_next(a, &after) {
            Ok(next) => page.extend(next),
            Err(_) => {
                self.checks_failed += 1;
                return None;
            }
        }
        let swept = rules::spends_read(a, &page);
        let l = label_rules::deposit_some(&swept, self.labels, self.stop, self.m)?;
        self.hit("deposit named over two pages");
        Some(l)
    }

    /// §3.3a deposit forwarding, places 2 to 4 of the service that sweeps the address.
    fn deposit_named_elsewhere(&mut self, a: &Address, swept: &[UtxoTx]) -> Option<Label> {
        let (labels, stop, m) = (self.labels, self.stop, self.m);
        if let Some(l) = label_rules::deposit_wallets(swept, labels, stop, m) {
            self.hit("deposit named by several wallets of one service");
            return Some(l);
        }
        if let Some(l) = label_rules::deposit_some(swept, labels, stop, m) {
            self.hit("deposit named by a wallet some sweeps paid");
            return Some(l);
        }
        let l = self.deposit_named_beside(a, swept)?;
        self.hit("deposit named by what was spent with it");
        Some(l)
    }

    /// §3.3a deposit forwarding, 4.
    fn deposit_named_beside(&self, a: &Address, swept: &[UtxoTx]) -> Option<Label> {
        let (labels, stop, past, m) = (self.labels, self.stop, self.past, self.m);
        let starts = |x: &Address| self.start_addrs.contains(x);
        let beside = |t: &UtxoTx| {
            // "its transaction is no CoinJoin and no Whirlpool Tx0", "any sign of §3.5 …"
            let several = matches!(rules::kind(t, m), Kind::CoinJoin(_) | Kind::Tx0(_))
                || rules::built_by_several(t, m).is_some()
                || rules::gets_back_more(t);
            (!several)
                .then(|| label_rules::spent_with(t, a, starts, self.spenders, stop, past, m))
                .flatten()
        };
        label_rules::deposit_beside(a, swept, beside, labels, stop, m)
    }

    /// The lead for an endpoint an address check found (busy wallet or deposit address).
    fn end_lead(&mut self, at: &At, amount: u64, c: Check) {
        match c {
            Check::Busy(level) => self.busy_lead(at, amount, level),
            Check::Deposit(l) => self.deposit_lead(at, amount, l.map(|l| *l)),
            Check::Vault(network) => self.vault_lead(at, amount, network),
            Check::Label(l) => self.label_lead(at, amount, &l),
            _ => unreachable!("not an endpoint"),
        }
    }

    fn vault_lead(&mut self, at: &At, amount: u64, network: Option<&str>) {
        let mut at = at.clone();
        at.vout = None;
        let title = match network {
            Some(n) => format!("Likely {n} (bridge): vault"),
            None => "Likely a swap network's vault, built like THORChain".into(),
        };
        self.at_lead(
            &at,
            amount,
            LeadKind::Endpoint,
            title,
            Some(EntityCategory::Bridge),
            inference("service.swap_vault", Confidence::Medium),
        );
    }

    fn deposit_lead(&mut self, at: &At, amount: u64, l: Option<Label>) {
        self.hit("lead deposit address");
        let mut at = at.clone();
        at.vout = None;
        let (title, category, level) = match l {
            Some(l) => {
                self.hit("lead deposit address named by a label");
                let level = l.claim.confidence();
                let level = if self.m.label_deposit_high {
                    level
                } else {
                    level.min(Confidence::Medium)
                };
                let title = format!("Likely {}: deposit address", label_rules::title(&l));
                (title, l.category, level)
            }
            None => (
                "Likely service: deposit address".into(),
                EntityCategory::UnknownService,
                Confidence::Medium,
            ),
        };
        self.at_lead(
            &at,
            amount,
            LeadKind::Endpoint,
            title,
            Some(category),
            inference("service.deposit_address", level),
        );
    }

    /// "a label that stops makes an endpoint wherever an address is checked below, titled by the
    /// label and with its claim".
    fn label_lead(&mut self, at: &At, amount: u64, l: &Label) {
        self.hit(match self.dir {
            Direction::Forward => "lead at a label (forward)",
            Direction::Backward => "lead at a label (backward)",
        });
        if l.entity.is_empty() {
            self.hit("lead at a label without a name");
        }
        let mut at = at.clone();
        at.vout = None;
        self.at_lead(
            &at,
            amount,
            LeadKind::Endpoint,
            label_rules::shown(l),
            Some(l.category),
            label_rules::attribution(l),
        );
    }

    fn endpoint_at_stop(&mut self, c: Check) -> Check {
        match c {
            Check::Busy(level) if level >= self.stop => Check::Busy(level),
            Check::Busy(_) => {
                self.hit("busy address below the stop level");
                Check::Plain
            }
            other => other,
        }
    }

    /// "What is already known": an earlier address check that found a busy wallet or a
    /// deposit address.
    fn known_endpoint(&self, a: &Address) -> Option<Check> {
        if let Some(l) = self.labels.get(a) {
            if label_rules::stops(l, self.stop, self.m) && !self.m.label_small_ignored {
                return Some(Check::Label(Box::new(l.clone())));
            }
            if label_rules::through(l, self.m) {
                return None;
            }
        }
        if !self.checks_on {
            return None;
        }
        match self.checks.get(a) {
            Some(Check::Busy(level)) if *level >= self.stop => Some(Check::Busy(*level)),
            Some(Check::Deposit(l)) => Some(Check::Deposit(l.clone())),
            Some(Check::Vault(n)) => Some(Check::Vault(*n)),
            _ => None,
        }
    }

    // ---- leads, flows, small branches ----

    fn lead(&mut self, mut p: Part) {
        if matches!(
            p.kind,
            LeadKind::Unexplored {
                stop: StopReason::Budget
            }
        ) {
            self.budget_parts += 1;
            if self.budget_parts > BUDGET_PARTS_LISTED {
                self.hit("budget part past 200");
                p.address = None;
                p.vout = None;
            }
        }
        let coin_keyed = matches!(p.kind, LeadKind::AtRest | LeadKind::Unexplored { .. });
        let place = p
            .address
            .as_ref()
            .map(|a| format!("a:{a}"))
            .unwrap_or_else(|| format!("t:{}", p.txid));
        let coin = if coin_keyed {
            format!("{}:{:?}", p.txid, p.vout)
        } else {
            String::new()
        };
        let key = format!(
            "{}|{place}|{}|{coin}",
            serde_json::to_string(&p.kind).unwrap(),
            p.title
        );
        let hops = (p.path.len() - 1) as u32;
        if let Some(&i) = self.lead_index.get(&key) {
            self.hit("lead parts merged");
            if hops < self.leads[i].hops {
                self.hit("lead takes a shorter route");
            }
            let l = &mut self.leads[i];
            l.amount += p.amount;
            l.certain = (l.certain + p.certain).min(l.amount);
            if hops < l.hops {
                l.hops = hops;
                l.path = p.path;
                l.txid = Some(p.txid);
                l.via = p.via;
            }
            if l.mixed_in.is_none() && p.mixed.is_some() {
                l.mixed_in = p.mixed;
            }
            l.first_time = match (l.first_time, p.time) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            return;
        }
        self.lead_index.insert(key, self.leads.len());
        self.leads.push(Lead {
            kind: p.kind,
            title: p.title,
            category: p.category,
            address: p.address,
            via: p.via,
            txid: Some(p.txid),
            vout: p.vout,
            mixed_in: p.mixed,
            amount: p.amount,
            certain: p.certain.min(p.amount),
            first_time: p.time,
            hops,
            confidence: p.claim.confidence(),
            claim: p.claim,
            path: p.path,
        });
    }

    fn at_lead(
        &mut self,
        at: &At,
        amount: u64,
        kind: LeadKind,
        title: String,
        category: Option<EntityCategory>,
        claim: Claim,
    ) {
        self.lead(Part {
            kind,
            title,
            category,
            address: at.address.clone(),
            via: at.via.clone(),
            txid: at.txid.clone(),
            vout: at.vout,
            mixed: at.mixed.clone(),
            amount,
            certain: Self::part_certain(at, amount),
            time: at.time,
            path: at.path.clone(),
            claim,
        });
    }

    /// §5 "The lower bound on Bitcoin": a part of `amount` at `at`.
    fn part_certain(at: &At, amount: u64) -> u64 {
        match at.sure {
            Some((a, c)) => amount.saturating_sub(a.saturating_sub(c.min(a))),
            None if at.mixed.is_none() => amount,
            None => 0,
        }
    }

    fn busy_lead(&mut self, at: &At, amount: u64, level: Confidence) {
        self.hit("lead busy wallet");
        let mut at = at.clone();
        at.vout = None;
        self.at_lead(
            &at,
            amount,
            LeadKind::Endpoint,
            "Likely service (busy wallet)".into(),
            Some(EntityCategory::UnknownService),
            inference("service.busy_address", level),
        );
    }

    fn unexplored(&mut self, at: &At, amount: u64, stop: StopReason) {
        let title = match &stop {
            StopReason::HopLimit => {
                self.hit("lead not followed: hop limit");
                "Not followed: hop limit reached".to_string()
            }
            StopReason::Budget => {
                self.hit("lead not followed: budget");
                "Not followed: transaction budget used up".to_string()
            }
            StopReason::Error(e) => {
                self.hit("lead not followed: data error");
                format!("Not followed: data error ({e})")
            }
            StopReason::Stopped => "Not followed: trace stopped by you".to_string(),
            StopReason::Unlisted(e) => format!("Not followed: {e}"),
            StopReason::AtStart => {
                self.hit("lead at a start of the trace");
                "Not followed twice: this is a start of the trace, followed from there".to_string()
            }
        };
        self.at_lead(
            at,
            amount,
            LeadKind::Unexplored { stop },
            title,
            None,
            Claim::Fact,
        );
    }

    fn fail_lead(&mut self, at: &At, amount: u64, f: Fail) {
        match f {
            Fail::Budget => self.unexplored(at, amount, StopReason::Budget),
            Fail::Error(e) => self.unexplored(at, amount, StopReason::Error(e)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn flow(
        &mut self,
        txid: &str,
        hop: usize,
        from: (Option<Address>, String),
        to: (Option<Address>, String),
        mixed: Option<String>,
        amount: u64,
        role: FlowRole,
        peel: bool,
        note: Option<&str>,
    ) {
        let key = format!(
            "{txid}|{:?}|{}|{:?}|{}|{hop}|{:?}",
            from.0, from.1, to.0, to.1, mixed
        );
        if let Some(&i) = self.flow_index.get(&key) {
            self.hit("flow parts merged");
            self.flows[i].amount += amount;
            return;
        }
        let time = self
            .fetched
            .get(txid)
            .and_then(|t| t.block.as_ref().map(|b| b.time));
        self.flow_index.insert(key, self.flows.len());
        self.flows.push(Flow {
            txid: txid.to_string(),
            hop: hop as u32,
            time,
            from: from.0,
            to: to.0,
            from_coin: Some(from.1),
            to_coin: Some(to.1),
            mixed_in: mixed,
            amount,
            role,
            peel,
            note: note.map(str::to_string),
        });
    }

    // ---- §5 pro rata ----

    /// Add `amount` to the transaction's T and give each part what it is owed now less what it
    /// already received. `weights`: the parts' values in order. Returns each part's increase.
    fn share(&mut self, txid: &str, weights: &[u64], total_in: u64, amount: u64) -> Vec<u64> {
        let w_total = total_in.max(1) as u128;
        let t = {
            let t = self.t_in.entry(txid.to_string()).or_default();
            *t += amount;
            *t
        };
        let base = if self.m.uncapped {
            t as u128
        } else {
            (t as u128).min(w_total)
        };
        let mut owed: Vec<u128> = weights
            .iter()
            .map(|&w| base * w as u128 / w_total)
            .collect();
        if self.m.remainder_largest && !owed.is_empty() {
            let all: u128 = base * weights.iter().map(|&w| w as u128).sum::<u128>() / w_total;
            let rem = all - owed.iter().sum::<u128>();
            let mut largest = 0;
            for (i, &w) in weights.iter().enumerate() {
                if w > weights[largest] {
                    largest = i;
                }
            }
            owed[largest] += rem;
        }
        let got = self
            .got
            .entry(txid.to_string())
            .or_insert_with(|| vec![0; weights.len()]);
        let mut incs = Vec::with_capacity(weights.len());
        for (g, &o) in got.iter_mut().zip(&owed) {
            let o = o.min(u64::MAX as u128) as u64;
            incs.push(o.saturating_sub(*g));
            *g = (*g).max(o);
        }
        let new_loss = t as i128 - owed.iter().map(|&o| o as i128).sum::<i128>();
        let old = self.loss.insert(txid.to_string(), new_loss).unwrap_or(0);
        if new_loss != old {
            self.hit("fees change with the loss");
        }
        incs
    }

    /// §5 "The lower bound on Bitcoin": `sure` more sure funds enter; each part's bound is
    /// its value less the other funds (W − min(S, W)), at least 0, at most what the part has
    /// received; returns what each part's coin gets now (the bound less what it got before).
    /// Call after `share` for the same coin.
    fn bound(&mut self, txid: &str, weights: &[u64], total_in: u64, sure: u64) -> Vec<u64> {
        let w = total_in.max(1);
        let s_in = {
            let e = self.s_in.entry(txid.to_string()).or_default();
            *e += sure;
            *e
        };
        let mut other = w - s_in.min(w);
        if self.m.bound_other_off {
            other = other.saturating_sub(1);
        }
        let got = self.got[txid].clone();
        let bg = self
            .bound_got
            .entry(txid.to_string())
            .or_insert_with(|| vec![0; weights.len()]);
        let mut out = Vec::with_capacity(weights.len());
        for ((b, &v), g) in bg.iter_mut().zip(weights).zip(got) {
            let now = v.saturating_sub(other).min(g);
            out.push(now.saturating_sub(*b));
            *b = (*b).max(now);
        }
        out
    }

    fn fees(&self) -> u64 {
        self.loss.values().sum::<i128>().max(0) as u64
    }

    // ---- the run ----

    fn run(&mut self, seed: &Seed, cfg: &TraceConfig) -> Result<TraceReport, Refused> {
        let seed_txid = match seed {
            Seed::Output { txid, .. } | Seed::Payment { txid, .. } | Seed::Tx { txid } => {
                txid.clone()
            }
            Seed::Several { starts } => return self.run_several(seed, starts, cfg),
        };
        let stx = self.data.tx(&seed_txid).map_err(|e| Refused {
            kinds: vec![Refusal::SeedUnreadable],
            text: format!("the seed transaction: {e}"),
        })?;
        let mut refused = Vec::new();
        if let Some(h) = self.as_of
            && !stx.block.as_ref().is_some_and(|b| b.height <= h)
        {
            self.hit("refused: seed not confirmed as of the block");
            refused.push(Refusal::AsOf);
        }
        let whole = matches!(seed, Seed::Tx { .. });
        let outs: Vec<ct_core::TxOutput> = match seed {
            Seed::Output { vout, .. } => stx
                .outputs
                .iter()
                .filter(|o| o.index == *vout)
                .cloned()
                .collect(),
            Seed::Payment { address, .. } => stx
                .outputs
                .iter()
                .filter(|o| o.address.as_ref() == Some(address))
                .cloned()
                .collect(),
            // "every output that is not an OP_RETURN and holds more than 0 sats"
            Seed::Tx { .. } => stx
                .outputs
                .iter()
                .filter(|o| {
                    o.script_type != ct_core::ScriptType::OpReturn
                        && (o.value > 0 || self.m.whole_zero)
                })
                .cloned()
                .collect(),
            Seed::Several { .. } => unreachable!("several starts are run apart"),
        };
        if whole
            && stx
                .outputs
                .iter()
                .any(|o| o.script_type != ct_core::ScriptType::OpReturn && o.value == 0)
        {
            self.hit("whole transaction: a 0-sat output left out");
        }
        // The chosen output, or an output paying the address, must exist: TRACING.md names
        // no seed without one but the whole transaction (DISAGREEMENTS.md, Interpretations).
        match seed {
            Seed::Output { .. } if outs.is_empty() => {
                self.hit("refused: no such output");
                refused.push(Refusal::NoSeedOutput);
            }
            Seed::Payment { .. } if outs.is_empty() => {
                self.hit("refused: no output to the address");
                refused.push(Refusal::NoSeedOutput);
            }
            _ => {}
        }
        // "Backward from a whole transaction: the sum of all its outputs (an OP_RETURN's value
        // included)"; a burn "is traced back with that amount like any whole transaction".
        let amount: u64 =
            if whole && self.dir == Direction::Backward && !(self.m.burn_zero && outs.is_empty()) {
                stx.total_out()
            } else {
                outs.iter().map(|o| o.value).sum()
            };
        let share_bad = match cfg.seed_share {
            Some(0) => {
                self.hit("refused: share 0");
                true
            }
            Some(s) if s > amount => {
                self.hit("refused: share over the amount");
                true
            }
            _ => false,
        };
        if share_bad {
            refused.push(Refusal::Share);
        }
        let traced = cfg.seed_share.unwrap_or(amount);
        self.min = cfg
            .min_amount
            .unwrap_or_else(|| default_min(traced, self.m));
        // With a share refused the traced amount is not settled: the minimum refuses too when
        // it is larger than the seed's amount.
        let min_of_amount = cfg
            .min_amount
            .unwrap_or_else(|| default_min(amount, self.m));
        if self.min > traced || (share_bad && min_of_amount > amount) {
            self.hit("refused: minimum over the amount");
            if amount == 0 {
                self.hit("refused: an amount of 0");
            }
            refused.push(Refusal::Minimum);
        }
        if !refused.is_empty() {
            return Err(Refused {
                kinds: refused,
                text: "refused".into(),
            });
        }
        if cfg.seed_share.is_some() {
            self.hit("continuation share");
        }
        if whole
            && self.dir == Direction::Backward
            && stx
                .outputs
                .iter()
                .any(|o| o.script_type == ct_core::ScriptType::OpReturn && o.value > 0)
        {
            self.hit("whole transaction back with an OP_RETURN value");
        }
        if whole && outs.is_empty() {
            // §2 "The start": no seed outputs; forward the amount is 0, backward all outputs'.
            self.hit(match self.dir {
                Direction::Forward => "whole transaction without seed outputs (forward)",
                Direction::Backward => "whole transaction without seed outputs (backward)",
            });
            if traced > 0 {
                self.hit("a burn traced back");
            }
        }
        let mut parts: Vec<u64> = outs
            .iter()
            .map(|o| (o.value as u128 * traced as u128 / amount.max(1) as u128) as u64)
            .collect();
        let left = traced - parts.iter().sum::<u64>();
        // "what that leaves goes to the first" (with no seed output, it has nowhere to go).
        if let Some(first) = parts.first_mut() {
            *first += left;
        }
        if parts.contains(&0) {
            self.hit("seed output with a part of 0");
        }
        if let (Some(p), Some(o)) = (parts.first(), outs.first())
            && *p > o.value
        {
            self.hit("first seed output's part above its value");
        }
        self.start_mixed = cfg.mixed_in.clone().or_else(|| {
            (traced < amount).then(|| {
                self.hit("start mixed by a share");
                seed_txid.clone()
            })
        });
        if cfg.mixed_in.is_some() {
            self.hit("start mixed by the settings");
        }
        if whole {
            self.start_addrs = stx
                .inputs
                .iter()
                .filter_map(|i| i.address.clone())
                .collect();
        } else {
            self.start_addrs = outs.iter().filter_map(|o| o.address.clone()).collect();
            self.exempt_coins = outs.iter().map(|o| (seed_txid.clone(), o.index)).collect();
        }
        self.seed_coins = outs.iter().map(|o| (seed_txid.clone(), o.index)).collect();
        self.see_starts(whole.then_some(&stx));
        let time = stx.block.as_ref().map(|b| b.time);
        let seed_outputs: Vec<SeedOutput> = outs
            .iter()
            .zip(&parts)
            .map(|(o, &p)| SeedOutput {
                txid: seed_txid.clone(),
                vout: o.index,
                address: o.address.clone(),
                amount: o.value,
                time,
                traced: p,
            })
            .collect();
        self.fetched.insert(seed_txid.clone(), stx.clone());
        self.txs_examined = 1;
        let route = Route {
            path: vec![seed_txid.clone()],
            counted: 0,
        };
        match self.dir {
            Direction::Forward => {
                self.hit(match seed {
                    Seed::Output { .. } => "forward from an output",
                    Seed::Payment { .. } => "forward from a payment",
                    Seed::Tx { .. } => "forward from a whole transaction",
                    Seed::Several { .. } => unreachable!(),
                });
                for (o, &p) in outs.iter().zip(&parts) {
                    self.queue_coin(Coin {
                        txid: seed_txid.clone(),
                        vout: o.index,
                        amount: p,
                        route: route.clone(),
                        mixed: self.start_mixed.clone(),
                        peel: false,
                        // A continuation (mixed from the start) carries no bound.
                        certain: if self.start_mixed.is_none() { p } else { 0 },
                    });
                }
                self.run_forward();
            }
            Direction::Backward => {
                self.hit(match seed {
                    Seed::Output { .. } => "backward from an output",
                    Seed::Payment { .. } => "backward from a payment",
                    Seed::Tx { .. } => "backward from a whole transaction",
                    Seed::Several { .. } => unreachable!(),
                });
                let touts: Vec<Out> = if whole {
                    vec![Out {
                        vout: None,
                        address: None,
                        amount: traced,
                    }]
                } else {
                    outs.iter()
                        .zip(&parts)
                        .map(|(o, &p)| Out {
                            vout: Some(o.index),
                            address: o.address.clone(),
                            amount: p,
                        })
                        .collect()
                };
                self.routes.insert(seed_txid.clone(), route.clone());
                self.bq.push(Branch {
                    txid: seed_txid.clone(),
                    outs: touts,
                    route,
                    mixed: self.start_mixed.clone(),
                    peel: false,
                });
                self.run_backward();
            }
        }
        if self.as_of.is_some() {
            self.hit("as of a block");
        }
        Ok(self.report(seed, cfg, traced, seed_outputs))
    }

    /// §2 "The start", "Several starts" (ADR-0095).
    fn run_several(
        &mut self,
        seed: &Seed,
        starts: &[Seed],
        cfg: &TraceConfig,
    ) -> Result<TraceReport, Refused> {
        let mut refused = Vec::new();
        // "2 to 200 starts, each one output or the payment to one address (never a whole
        // transaction), forward only, never a continuation (no `seed_share`, no `mixed_in`);
        // anything else is refused."
        if starts.len() < 2 {
            self.hit("refused: fewer than 2 starts");
            refused.push(Refusal::Starts);
        }
        if starts.len() > 200 {
            self.hit("refused: more than 200 starts");
            refused.push(Refusal::Starts);
        }
        if starts
            .iter()
            .any(|s| matches!(s, Seed::Tx { .. } | Seed::Several { .. }))
        {
            self.hit("refused: a start that is a whole transaction");
            refused.push(Refusal::Starts);
        }
        if self.dir == Direction::Backward {
            self.hit("refused: several starts backward");
            refused.push(Refusal::Starts);
        }
        if cfg.seed_share.is_some() || cfg.mixed_in.is_some() {
            self.hit("refused: several starts as a continuation");
            refused.push(Refusal::Starts);
        }
        // "The starts' transactions are read in the order given (each once) and each must be
        // confirmed as of the block".
        let mut order: Vec<String> = Vec::new();
        let mut txs: HashMap<String, UtxoTx> = HashMap::new();
        for s in starts {
            let (Seed::Output { txid, .. } | Seed::Payment { txid, .. } | Seed::Tx { txid }) = s
            else {
                continue;
            };
            if order.contains(txid) {
                continue;
            }
            order.push(txid.clone());
            match self.data.tx(txid) {
                Ok(t) => {
                    if let Some(h) = self.as_of
                        && !t.block.as_ref().is_some_and(|b| b.height <= h)
                    {
                        self.hit("refused: a start not confirmed as of the block");
                        refused.push(Refusal::AsOf);
                    }
                    txs.insert(txid.clone(), t);
                }
                Err(_) => {
                    self.hit("refused: a start's transaction unreadable");
                    refused.push(Refusal::SeedUnreadable);
                }
            }
        }
        // "The seed outputs are each start's outputs, in the order of the starts (a payment's
        // in output order); an output named by two starts is refused."
        let mut outs: Vec<(String, ct_core::TxOutput)> = Vec::new();
        let mut of_first = 0;
        let mut named: HashSet<(String, u32)> = HashSet::new();
        let mut twice = false;
        for s in starts {
            let (txid, of): (&String, Vec<ct_core::TxOutput>) = match s {
                Seed::Output { txid, vout } => {
                    // Named twice whether or not the transaction has it.
                    let Some(t) = txs.get(txid) else {
                        twice |= !named.insert((txid.clone(), *vout));
                        continue;
                    };
                    let v: Vec<_> = t
                        .outputs
                        .iter()
                        .filter(|o| o.index == *vout)
                        .cloned()
                        .collect();
                    if v.is_empty() {
                        self.hit("refused: no such output");
                        refused.push(Refusal::NoSeedOutput);
                        twice |= !named.insert((txid.clone(), *vout));
                    }
                    (txid, v)
                }
                Seed::Payment { txid, address } => {
                    let Some(t) = txs.get(txid) else { continue };
                    let v: Vec<_> = t
                        .outputs
                        .iter()
                        .filter(|o| o.address.as_ref() == Some(address))
                        .cloned()
                        .collect();
                    if v.is_empty() {
                        self.hit("refused: no output to the address");
                        refused.push(Refusal::NoSeedOutput);
                    }
                    (txid, v)
                }
                Seed::Tx { .. } | Seed::Several { .. } => continue,
            };
            for o in of {
                twice |= !named.insert((txid.clone(), o.index));
                outs.push((txid.clone(), o));
            }
            if std::ptr::eq(s, &starts[0]) {
                of_first = outs.len();
            }
        }
        if twice {
            self.hit("refused: an output named by two starts");
            refused.push(Refusal::Starts);
        }
        // "The amount is the sum of all seed outputs ... and the default minimum branch is
        // taken from the whole amount."
        let amount: u64 = outs.iter().map(|(_, o)| o.value).sum();
        let first_amount: u64 = starts
            .first()
            .map(|s| match s {
                Seed::Output { txid, vout } => outs
                    .iter()
                    .filter(|(t, o)| t == txid && o.index == *vout)
                    .map(|(_, o)| o.value)
                    .sum(),
                Seed::Payment { txid, address } => outs
                    .iter()
                    .filter(|(t, o)| t == txid && o.address.as_ref() == Some(address))
                    .map(|(_, o)| o.value)
                    .sum(),
                _ => 0,
            })
            .unwrap_or(0);
        self.min = cfg.min_amount.unwrap_or_else(|| {
            default_min(
                if self.m.starts_min_first {
                    first_amount
                } else {
                    amount
                },
                self.m,
            )
        });
        if self.min > amount {
            self.hit("refused: minimum over the amount");
            refused.push(Refusal::Minimum);
        }
        if !refused.is_empty() {
            return Err(Refused {
                kinds: refused,
                text: "refused".into(),
            });
        }
        self.hit("forward from several starts");
        if order.len() < starts.len() {
            self.hit("several starts: two starts in one transaction");
        }
        {
            let addrs: Vec<&Address> = outs
                .iter()
                .filter_map(|(_, o)| o.address.as_ref())
                .collect();
            let distinct: HashSet<&Address> = addrs.iter().copied().collect();
            if distinct.len() < addrs.len() {
                self.hit("several starts: two seed outputs at one address");
            }
        }
        self.several = true;
        self.start_mixed = None;
        // "the start addresses are the addresses of all seed outputs".
        let exempt = if self.m.starts_first_addresses {
            &outs[..of_first]
        } else {
            &outs[..]
        };
        self.start_addrs = exempt
            .iter()
            .filter_map(|(_, o)| o.address.clone())
            .collect();
        self.exempt_coins = exempt.iter().map(|(t, o)| (t.clone(), o.index)).collect();
        self.seed_coins = outs.iter().map(|(t, o)| (t.clone(), o.index)).collect();
        self.see_starts(None);
        let seed_outputs: Vec<SeedOutput> = outs
            .iter()
            .map(|(t, o)| SeedOutput {
                txid: t.clone(),
                vout: o.index,
                address: o.address.clone(),
                amount: o.value,
                time: txs[t].block.as_ref().map(|b| b.time),
                traced: o.value,
            })
            .collect();
        for t in &order {
            self.fetched.insert(t.clone(), txs[t].clone());
        }
        self.txs_examined = order.len() as u32;
        // "each seed output is a coin of its own at hop 0 with path [its own transaction]".
        for (t, o) in &outs {
            self.queue_coin(Coin {
                txid: t.clone(),
                vout: o.index,
                amount: o.value,
                route: Route {
                    path: vec![t.clone()],
                    counted: 0,
                },
                mixed: None,
                peel: false,
                certain: o.value,
            });
        }
        self.run_forward();
        if self.as_of.is_some() {
            self.hit("as of a block");
        }
        Ok(self.report(seed, cfg, amount, seed_outputs))
    }

    fn report(
        &mut self,
        seed: &Seed,
        cfg: &TraceConfig,
        traced: u64,
        seed_outputs: Vec<SeedOutput>,
    ) -> TraceReport {
        // Claims: mixing, then the two passes at the end (§2 "Two passes at the end", §6). An
        // inference's evidence here holds only the transactions TRACING.md says it names: the
        // mixing transaction (§6, "whose evidence names the transaction"; an inference "adds
        // that evidence") and the first unconfirmed transaction on the path ("the first such
        // on the path is named"); for funds at rest in an unconfirmed coin also the coin's own
        // transaction ("the evidence names that earlier one as well as the coin's own"), and,
        // when that is the first not confirmed, exactly once ("names it, once"). The
        // comparison checks the engine's evidence names them (and counts the counted one).
        let unconfirmed: HashSet<String> = self
            .fetched
            .iter()
            .filter(|(_, t)| t.block.is_none())
            .map(|(id, _)| id.clone())
            .collect();
        let mut leads: Vec<Lead> = Vec::new();
        for mut l in std::mem::take(&mut self.leads) {
            let mut names: Vec<String> = Vec::new();
            if let Some(m) = &l.mixed_in {
                names.push(m.clone());
                if l.claim.is_fact() {
                    self.hit("fact made an allocation by mixing");
                    l.claim = inference("allocation.pro_rata", Confidence::Medium);
                }
            }
            // §5 "The lower bound on Bitcoin": all of it certain makes funds at rest and branches
            // not followed facts again, before the pass for unconfirmed transactions.
            l.certain = l.certain.min(l.amount);
            if l.amount > 0
                && l.certain == l.amount
                && matches!(l.kind, LeadKind::AtRest | LeadKind::Unexplored { .. })
                && matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic == "allocation.pro_rata")
            {
                self.hit("allocation all certain: a fact again");
                l.claim = Claim::Fact;
                l.confidence = Confidence::Certain;
            }
            // Funds at rest in an unconfirmed coin: the coin's own transaction, which §2 puts on
            // its path, last.
            let own = match (&l.kind, &l.txid) {
                (LeadKind::AtRest, Some(t)) if unconfirmed.contains(t) => {
                    assert_eq!(
                        l.path.last(),
                        Some(t),
                        "reference: an unconfirmed coin's path does not end in its transaction"
                    );
                    Some(t.clone())
                }
                _ => None,
            };
            let on_path: Vec<String> = l
                .path
                .iter()
                .filter(|t| unconfirmed.contains(*t))
                .cloned()
                .collect();
            if let Some(first) = on_path.first().cloned() {
                if on_path.len() >= 2 {
                    self.hit("lead behind two unconfirmed transactions");
                }
                let mut named = if self.m.unconf_every {
                    on_path.clone()
                } else if self.m.unconf_last {
                    on_path[on_path.len() - 1..].to_vec()
                } else {
                    vec![first.clone()]
                };
                if let Some(own) = own {
                    named.retain(|t| *t != own);
                    if first == own {
                        self.hit("at rest unconfirmed: its own transaction the first unconfirmed");
                        if l.mixed_in.as_ref() == Some(&own) {
                            // §6 names it too, as the mixing transaction: the count is not
                            // the text's.
                            self.hit("at rest unconfirmed, mixed in its own transaction");
                            named.push(own);
                        } else {
                            named.push(format!("{own}{COUNTED}"));
                            if self.m.own_twice {
                                named.push(format!("{own}{COUNTED}"));
                            }
                        }
                    } else {
                        self.hit("at rest unconfirmed behind an earlier unconfirmed transaction");
                        named.push(own);
                    }
                }
                names.extend(named);
                self.hit("lead through an unconfirmed transaction");
                l.claim = match l.claim {
                    Claim::Fact => inference("unconfirmed", Confidence::Medium),
                    Claim::Inference {
                        heuristic,
                        confidence,
                        evidence,
                    } => {
                        if confidence > Confidence::Medium {
                            self.hit("unconfirmed route lowers an inference");
                        }
                        Claim::Inference {
                            heuristic,
                            confidence: confidence.min(Confidence::Medium),
                            evidence,
                        }
                    }
                    other => {
                        // "a label's title says ...; the lead's confidence is at most Medium".
                        if !self.m.label_unconfirmed {
                            self.hit("lead at a label behind an unconfirmed transaction");
                            l.title
                                .push_str(" (reached through an unconfirmed transaction)");
                            l.confidence = l.confidence.min(Confidence::Medium);
                        }
                        other
                    }
                };
            }
            if let Claim::Inference { evidence, .. } = &mut l.claim {
                *evidence = names;
            }
            l.confidence = l.confidence.min(l.claim.confidence());
            leads.push(l);
        }
        leads.sort_by(|a, b| b.amount.cmp(&a.amount).then(a.hops.cmp(&b.hops)));
        let mut small = std::mem::take(&mut self.small);
        small.sort_by(|a, b| b.amount.cmp(&a.amount).then(a.hop.cmp(&b.hop)));
        if small.len() > SMALL_LISTED {
            self.hit("more than 200 small branches");
        }
        small.truncate(SMALL_LISTED);
        let budget_exhausted = leads.iter().any(|l| {
            matches!(
                l.kind,
                LeadKind::Unexplored {
                    stop: StopReason::Budget
                }
            )
        });
        let seed_text = seed_text(seed);
        let report = TraceReport {
            direction: self.dir,
            seed: seed_text,
            seed_amount: traced,
            seed_outputs,
            allocation: "pro_rata".into(),
            min_amount: self.min,
            config: cfg.clone(),
            leads,
            flows: std::mem::take(&mut self.flows),
            labels_seen: self.seen_list(),
            stats: TraceStats {
                txs_examined: self.txs_examined,
                addresses_checked: self.addresses_checked,
                fees: self.fees(),
                below_threshold: self.below,
                peel_steps: self.peel_steps,
                budget_exhausted,
                address_checks_failed: self.checks_failed,
                address_checks_skipped: self.checks_skipped,
                start_input_checks_failed: self.start_failed,
                chain_txs: self.chain_txs,
            },
            small_branches: small,
        };
        if report.accounted() != report.seed_amount {
            self.hit("REFERENCE ACCOUNTING DOES NOT BALANCE");
        }
        report
    }

    // ---- forward ----

    /// §2 "Order of work": a part reaching a coin. "A part that reaches a seed output ... is
    /// not queued": it goes into the `at_start` lead at the seed output, "with the part's
    /// amount, hops, path, time (the block time of the transaction that paid it) and mixing".
    /// Its flow was recorded by the step that made the part.
    fn arrive_coin(&mut self, c: Coin) {
        if self.several
            && self.seed_coins.contains(&(c.txid.clone(), c.vout))
            && !self.m.at_start_queued
        {
            self.hit("part reaches a seed output");
            if c.mixed.is_some() {
                self.hit("part reaches a seed output: mixed");
            }
            if !self.at_start_seen.insert(c.key()) {
                self.hit("part reaches a seed output: again");
            }
            let mut c = c;
            if self.m.at_start_remembered
                && let Some(r) = self.routes.get(&c.key())
            {
                c.route = r.clone();
            }
            let at = self.coin_at(&c);
            self.unexplored(&at, c.amount, StopReason::AtStart);
            return;
        }
        self.queue_coin(c);
    }

    /// §2 "Order of work" and "Routes": a part queued at a coin.
    fn queue_coin(&mut self, mut c: Coin) {
        let key = c.key();
        match self.routes.get(&key).cloned() {
            Some(r) if r.hops() <= c.route.hops() => {
                if r.path != c.route.path || r.counted != c.route.counted {
                    self.hit("part takes the remembered route");
                }
                c.route = r;
            }
            Some(_) => {
                self.hit("part brings a shorter route");
                self.routes.insert(key.clone(), c.route.clone());
            }
            None => {
                self.routes.insert(key.clone(), c.route.clone());
            }
        }
        if let Some(e) = self.fq.iter_mut().find(|e| e.key() == key) {
            *self.cov.entry("part joins a queued coin").or_default() += 1;
            e.amount += c.amount;
            e.certain = (e.certain + c.certain).min(e.amount);
            if e.mixed.is_none() && c.mixed.is_some() {
                e.mixed = c.mixed;
            }
            if c.route.hops() < e.route.hops() {
                e.route = c.route;
            }
            return;
        }
        self.fq.push(c);
    }

    fn run_forward(&mut self) {
        loop {
            while !self.fq.is_empty() {
                let mut best = 0;
                for i in 1..self.fq.len() {
                    let (a, b) = (&self.fq[i], &self.fq[best]);
                    if a.amount > b.amount || (a.amount == b.amount && a.key() < b.key()) {
                        best = i;
                    }
                }
                let c = self.fq.remove(best);
                self.fwd_coin(c);
            }
            if self.fheld.is_empty() {
                break;
            }
            let held = std::mem::take(&mut self.fheld);
            let mut again = false;
            for c in held {
                let r = self.routes.get(&c.key()).cloned();
                match r {
                    Some(r) if r.hops() < c.route.hops() && !self.at_limit(r.counted) => {
                        self.hit("held part queued again by a shorter route");
                        self.hit("held part queued again (forward)");
                        again = true;
                        let mut c = c;
                        c.route = r;
                        self.queue_coin(c);
                    }
                    _ => {
                        let at = self.coin_at(&c);
                        self.unexplored(&at, c.amount, StopReason::HopLimit);
                    }
                }
            }
            if !again {
                break;
            }
        }
    }

    fn coin_at(&self, c: &Coin) -> At {
        let tx = &self.fetched[&c.txid];
        let addr = tx
            .outputs
            .iter()
            .find(|o| o.index == c.vout)
            .and_then(|o| o.address.clone());
        At {
            address: addr.clone(),
            via: addr,
            txid: c.txid.clone(),
            vout: Some(c.vout),
            mixed: c.mixed.clone(),
            time: tx.block.as_ref().map(|b| b.time),
            path: c.route.path.clone(),
            sure: Some((c.amount, c.certain.min(c.amount))),
        }
    }

    fn coin_exempt(&self, c: &Coin, addr: Option<&Address>) -> bool {
        let named = |a: &Address| {
            let l = self.labels.get(a);
            l.is_some_and(|l| label_rules::stops(l, self.stop, self.m))
        };
        if self.m.label_start_ends && addr.is_some_and(named) {
            return false;
        }
        self.exempt_coins.contains(&(c.txid.clone(), c.vout))
            || addr.is_some_and(|a| self.start_addrs.contains(a))
    }

    /// "Where it went is known" (§2 "Limits limit requests too").
    fn where_known(&self, c: &Coin) -> bool {
        let Some(sp) = self.spends.get(&c.txid) else {
            return false;
        };
        let Some(s) = sp.get(c.vout as usize) else {
            return false;
        };
        if !self.made(s) {
            return true;
        }
        s.spending_txid
            .as_ref()
            .is_some_and(|t| self.fetched.contains_key(t))
    }

    fn fwd_coin(&mut self, c: Coin) {
        let key = c.key();
        let at = self.coin_at(&c);
        let addr = at.address.clone();
        let exempt = self.coin_exempt(&c, addr.as_ref());
        // 1. Small.
        if self.small_amount(c.amount) && !self.passed1.contains(&key) {
            if !exempt
                && let Some(a) = &addr
                && matches!(self.checks.get(a), Some(Check::Failed(_)))
            {
                self.hit("small part to an address whose check failed");
            }
            if !exempt && let Some(k) = addr.as_ref().and_then(|a| self.known_endpoint(a)) {
                self.hit("small part to a known endpoint");
                self.end_lead(&at, c.amount, k);
                return;
            }
            self.hit("small branch (forward)");
            self.below += c.amount;
            self.small.push(SmallBranch {
                txid: c.txid.clone(),
                vout: Some(c.vout),
                address: addr,
                amount: c.amount,
                hop: c.route.hops() as u32,
                mixed_in: c.mixed.clone(),
            });
            return;
        }
        if self.passed1.contains(&key) {
            self.hit("later part of a coin goes on");
        }
        self.passed1.insert(key);
        // 2. Budget used up.
        if self.budget_used() >= self.max_txs
            && !self.at_limit(c.route.counted)
            && !(c.peel && self.chain_left())
            && !self.where_known(&c)
        {
            if !exempt && let Some(k) = addr.as_ref().and_then(|a| self.known_endpoint(a)) {
                self.hit("budget used up: known endpoint");
                self.end_lead(&at, c.amount, k);
                return;
            }
            self.hit("budget used up at a coin");
            self.unexplored(&at, c.amount, StopReason::Budget);
            return;
        }
        if self.budget_used() >= self.max_txs {
            self.hit("budget used up but the coin goes on");
        }
        // 3. Address.
        if exempt {
            self.hit("exempt coin not checked");
        } else if let Some(a) = &addr {
            match self.check(a) {
                k @ (Check::Busy(_) | Check::Deposit(_) | Check::Vault(_) | Check::Label(_)) => {
                    self.end_lead(&at, c.amount, k);
                    return;
                }
                Check::Failed(e) => {
                    self.unexplored(&at, c.amount, StopReason::Error(e));
                    return;
                }
                Check::Plain => {}
            }
        } else {
            self.hit("coin without an address");
        }
        // 4. Spend.
        let spends = match self.read_spends(&c.txid) {
            Ok(s) => s,
            Err(e) => {
                self.hit("spends could not be read");
                self.unexplored(&at, c.amount, StopReason::Error(e));
                return;
            }
        };
        let Some(sp) = spends.get(c.vout as usize) else {
            self.hit("no spend record for the output");
            let reason = format!(
                "unexpected response from {}: no spend record for {}:{}",
                self.data.name(),
                c.txid,
                c.vout
            );
            self.unexplored(&at, c.amount, StopReason::Error(reason));
            return;
        };
        if sp.spent && !self.made(sp) {
            self.hit("spend after the as-of block not made");
            if sp.spending_txid.is_none() {
                self.hit("spent without its transaction, after the as-of block");
            }
        }
        // 5. Unspent.
        if !self.made(sp) {
            let unconfirmed = self.fetched[&c.txid].block.is_none();
            let (title, claim) = if unconfirmed {
                self.hit("at rest unconfirmed");
                (
                    "Funds at rest (unconfirmed)".to_string(),
                    inference("unconfirmed", Confidence::Medium),
                )
            } else if let Some(h) = self.as_of {
                self.hit("at rest as of a block");
                (
                    format!("Funds at rest (unspent as of block {h})"),
                    Claim::Fact,
                )
            } else {
                self.hit("at rest");
                ("Funds at rest (unspent)".to_string(), Claim::Fact)
            };
            self.at_lead(&at, c.amount, LeadKind::AtRest, title, None, claim);
            return;
        }
        let Some(s) = sp.spending_txid.clone() else {
            self.hit("spent without the spending transaction");
            self.unexplored(
                &at,
                c.amount,
                StopReason::Error(
                    "the data source reports this coin spent without the spending transaction"
                        .into(),
                ),
            );
            return;
        };
        if self.as_of.is_some() && sp.block.as_ref().map(|b| b.height) == self.as_of {
            self.hit("spend at the as-of block made");
        }
        if sp.block.is_none() {
            self.hit("unconfirmed spend followed");
        }
        // 6. Hop limit.
        if self.at_limit(c.route.counted) {
            self.hit("held at the hop limit");
            self.fheld.push(c);
            return;
        }
        // 7. Fetch.
        if !self.fetched.contains_key(&s) {
            let chain = c.peel && self.chain_left();
            if !chain && self.budget_used() >= self.max_txs {
                self.hit("fetch without the budget");
                self.unexplored(&at, c.amount, StopReason::Budget);
                return;
            }
            if c.peel && !chain {
                self.hit("peel chain past its allowance");
            }
            if self.sampled.contains_key(&s) {
                self.hit("sampled transaction fetched again");
            }
            if let Err(e) = self.fetch(&s, chain) {
                self.hit("fetch failed");
                self.unexplored(&at, c.amount, StopReason::Error(e));
                return;
            }
        } else {
            self.hit("spending transaction already fetched");
        }
        let tx = self.fetched[&s].clone();
        // 8. Inconsistent.
        if !tx.is_coinbase() && tx.total_out() > tx.total_in() {
            self.hit("inconsistent transaction");
            self.unexplored(
                &at,
                c.amount,
                StopReason::Error(format!(
                    "transaction {s} pays out more than its inputs: inconsistent data"
                )),
            );
            return;
        }
        self.boundaries(&tx);
        let kind = rules::kind(&tx, self.m);
        if !matches!(kind, Kind::CoinJoin(_)) && self.fwd_home(&c, &at, &tx, exempt) {
            return;
        }
        match kind {
            Kind::CoinJoin(cj) => self.fwd_coinjoin(c, &at, &tx, cj),
            Kind::Shape(sh) => {
                if self.fwd_service(&c, &at, &tx, sh, exempt)
                    || self.fwd_own_wallet(&c, &at, &tx, exempt)
                    || self.fwd_spent_with(&c, &at, &tx)
                    || self.fwd_batches(&c, &at, &tx, exempt)
                {
                    return;
                }
                self.fwd_ordinary(c, &at, &tx, kind);
            }
            Kind::Tx0(t) => {
                self.hit(if t.high { "Tx0 High" } else { "Tx0 Medium" });
                if rules::coinjoin(&tx, self.m).is_some() {
                    self.hit("Tx0 that also meets a CoinJoin rule");
                }
                self.fwd_ordinary(c, &at, &tx, kind);
            }
            Kind::Mined | Kind::Ordinary => {
                if !self.fwd_own_wallet(&c, &at, &tx, exempt)
                    && !self.fwd_spent_with(&c, &at, &tx)
                    && !self.fwd_batches(&c, &at, &tx, exempt)
                {
                    self.fwd_ordinary(c, &at, &tx, kind);
                }
            }
        }
    }

    /// §3.3b, no payment back: the coin was spent with a labelled address. `true`: it ended here.
    fn fwd_spent_with(&mut self, c: &Coin, at: &At, tx: &UtxoTx) -> bool {
        let Some(own) = at.address.as_ref() else {
            return false;
        };
        let (labels, stop, m) = (self.spenders, self.stop, self.m);
        let starts = |a: &Address| self.start_addrs.contains(a);
        let Some((label, level)) =
            label_rules::spent_with(tx, own, starts, labels, stop, self.past, m)
        else {
            return false;
        };
        if (rules::built_by_several(tx, m).is_some() && !m.spent_several)
            || (rules::gets_back_more(tx) && !m.spent_price)
        {
            self.hit("spent with a labelled address, by several parties");
            return false;
        }
        self.hit("lead spent with a labelled address");
        self.own_lead(c, at, tx, level, Some(label));
        true
    }

    /// §3.4c: the change of the payment that spent the coin came home. `true`: it ended here.
    fn fwd_home(&mut self, c: &Coin, at: &At, f: &UtxoTx, exempt: bool) -> bool {
        let m = self.m;
        if !self.homes_on || exempt || self.stop > Confidence::Medium || m.home_none {
            return false;
        }
        let own = f.inputs.iter().find(|i| i.address == at.address);
        let Some(kind) = own
            .filter(|_| at.address.is_some())
            .and_then(|i| i.script_type.clone())
        else {
            return false;
        };
        let ins = label_rules::input_addresses(f);
        let Some(start) = rules::home_begins(f, &kind, m) else {
            return false;
        };
        if ins.iter().any(|a| self.start_addrs.contains(*a)) {
            return false;
        }
        if ins.iter().any(|a| self.labels.contains_key(*a)) && !m.home_labelled {
            self.hit("home: a label on the deposit");
            return false;
        }
        let key = (f.txid.clone(), kind);
        let found = match self.homes.get(&key) {
            Some(l) => l.clone(),
            None => match self.home(f, start, &key.1) {
                Ok(l) => {
                    self.homes.insert(key, l.clone());
                    l
                }
                Err(e) => {
                    self.hit("home: an answer could not be read");
                    self.unexplored(at, c.amount, StopReason::Error(e));
                    return true;
                }
            },
        };
        let Some(l) = found else {
            return false;
        };
        self.hit("lead change home");
        let level = l.claim.confidence().min(Confidence::Medium);
        let title = format!(
            "Likely {}: the change went to its wallet",
            label_rules::shown(&l)
        );
        let claim = inference("label.change_home", level);
        self.spent_lead(c, at, f, title, l.category, claim);
        true
    }

    /// §3.4c "Reading": a transaction, `None` past an allowance.
    fn home_tx(&mut self, id: &str, left: &mut u32) -> Result<Option<UtxoTx>, String> {
        if *left == 0 {
            self.hit("home: 120 answers read");
            return Ok(None);
        }
        *left -= 1;
        if let Some(t) = (self.fetched.get(id).or_else(|| self.sampled.get(id)))
            .or_else(|| self.home_read.get(id))
        {
            return Ok(Some(t.clone()));
        }
        if self.home_read.len() as u32 >= self.max_txs.saturating_mul(3) {
            self.hit("home: past the allowance");
            *left = 0;
            return Ok(None);
        }
        let t = self.data.tx(id).map_err(|e| {
            format!("could not read the next payments of the wallet that spent this: {e}")
        })?;
        self.home_read.insert(id.into(), t.clone());
        Ok(Some(t))
    }

    /// §3.4c: "whose activity counts exactly one received output, ever".
    fn home_new(&mut self, a: &Address) -> Result<bool, String> {
        match self.activity(a) {
            None => Ok(false),
            Some(Ok(s)) => Ok(s.received_outputs == 1),
            Some(Err(e)) => Err(format!("address check failed: {e}")),
        }
    }

    /// §3.4c "The run.": the label of the company the change came home to.
    fn home(
        &mut self,
        f: &UtxoTx,
        start: rules::HomeStart,
        deposit: &ScriptType,
    ) -> Result<Option<Label>, String> {
        struct Asked {
            txs: Vec<UtxoTx>,
            changes: Vec<TxOutput>,
        }
        let m = self.m;
        let mut left = if m.home_reads { 1_000 } else { 120 };
        if start == rules::HomeStart::Rounds
            && let Some(l) = self.home_rounds(f, deposit, &mut left)?
        {
            return Ok(Some(l));
        }
        if matches!(start, rules::HomeStart::Rounds | rules::HomeStart::Rates) {
            if m.home_rate_none {
                return Ok(None);
            }
            return self.home_rates(f, deposit, &mut left);
        }
        let Some(first) = self.home_first(f, start, deposit, &mut left)? else {
            return Ok(None);
        };
        // "The run's own addresses are also those F spent from and the one it paid."
        let mut also: Vec<Address> =
            (label_rules::input_addresses(f).into_iter().cloned()).collect();
        if start == rules::HomeStart::Moves {
            also.extend(f.outputs[0].address.clone());
        }
        let mut asked = vec![Asked {
            txs: vec![first],
            changes: Vec::new(),
        }];
        let mut k = 0;
        while k < asked.len() {
            let (txs, changes) = (asked[k].txs.clone(), asked[k].changes.clone());
            k += 1;
            let t = txs.last().expect("one");
            if left == 0 {
                self.hit("home: 120 answers read");
                return Ok(None);
            }
            left -= 1;
            let spends = self.look_at_spends(&t.txid).map_err(|e| {
                format!("could not read the next payments of the wallet that spent this: {e}")
            })?;
            let made = t.block.as_ref().expect("confirmed").time;
            let from: BTreeSet<Address> = (txs.iter())
                .flat_map(|t| label_rules::input_addresses(t))
                .chain(&also)
                .cloned()
                .collect();
            // The outputs looked at: when spent, by what.
            let mut at: Vec<(u64, u32, TxOutput, String)> = Vec::new();
            for o in rules::spendable(t) {
                let (Some(a), Some(s)) = (&o.address, spends.get(o.index as usize)) else {
                    continue;
                };
                let kind = match changes.last() {
                    Some(c) if !m.home_type_way => o.script_type == c.script_type,
                    _ => rules::home_new_type(&o.script_type) || m.home_old_change,
                };
                if !kind || from.contains(a) || !self.made(s) {
                    continue;
                }
                let (Some(b), Some(by)) = (&s.block, &s.spending_txid) else {
                    continue;
                };
                if b.time <= made + 48 * 3_600 || m.home_late {
                    at.push((b.time, o.index, o.clone(), by.clone()));
                }
            }
            at.sort_by_key(|x| (if m.home_first { 0 } else { x.0 }, x.1));
            let mut seen = BTreeSet::new();
            for (_, _, c, by) in &at {
                if !seen.insert(by.clone()) {
                    continue;
                }
                let Some(n) = self.home_tx(by, &mut left)? else {
                    return Ok(None);
                };
                let ins = label_rules::input_addresses(&n);
                if n.total_out() > n.total_in()
                    || ins.iter().any(|a| self.start_addrs.contains(*a))
                    || label_rules::holders_own(&n, self.labels, self.stop, m)
                    || n.block.is_none()
                    || (!rules::home_alike(f, &n) && !m.home_habits)
                {
                    self.hit("home: another wallet's payment");
                    continue;
                }
                let a = c.address.clone().expect("has one");
                let mut all = changes.clone();
                all.push(c.clone());
                if rules::home_one_address(&n) {
                    if rules::home_pays_two(&n, m)
                        && txs.len() <= if m.home_thirteen { 13 } else { 12 }
                        && (self.home_new(&a)? || m.home_used_way)
                    {
                        self.hit("home: one payment further");
                        let mut on = txs.clone();
                        on.push(n);
                        asked.push(Asked {
                            txs: on,
                            changes: all,
                        });
                    }
                    continue;
                }
                let several = rules::built_by_several(&n, m).is_some() && !m.home_several;
                if several || (at.iter().filter(|x| x.3 == *by).count() > 1 && !m.home_two) {
                    self.hit("home: gathered by several or twice");
                    continue;
                }
                let named = self.home_name(&txs, &n, &from, c, deposit, &mut left)?;
                if named.is_some() {
                    return Ok(named);
                }
            }
        }
        Ok(None)
    }

    /// §3.4c "Where the run begins": its first transaction, `None` where it has none.
    fn home_first(
        &mut self,
        f: &UtxoTx,
        start: rules::HomeStart,
        deposit: &ScriptType,
        left: &mut u32,
    ) -> Result<Option<UtxoTx>, String> {
        let m = self.m;
        let time = |t: &UtxoTx| t.block.as_ref().map(|b| b.time);
        match start {
            rules::HomeStart::Pays => Ok(Some(f.clone())),
            rules::HomeStart::Rounds | rules::HomeStart::Rates => unreachable!("asked apart"),
            rules::HomeStart::Moves => {
                *left -= 1;
                let spends = self.look_at_spends(&f.txid).map_err(|e| {
                    format!("could not read the next payments of the wallet that spent this: {e}")
                })?;
                let Some(by) =
                    (spends.first().filter(|s| s.spent)).and_then(|s| s.spending_txid.clone())
                else {
                    return Ok(None);
                };
                let Some(p) = self.home_tx(&by, left)? else {
                    return Ok(None);
                };
                let least = if m.home_moves_four { 4 } else { 5 };
                let into = f.outputs[0].address.clone().expect("has one");
                let soon = time(&p)
                    .zip(time(f))
                    .is_some_and(|(p, f)| p <= f + 48 * 3_600);
                if p.total_out() > p.total_in()
                    || (label_rules::input_addresses(&p).iter())
                        .any(|a| self.start_addrs.contains(*a))
                    || label_rules::holders_own(&p, self.labels, self.stop, m)
                    || !rules::home_alike(f, &p)
                    || !rules::home_pays_several(&p, least, m)
                    || !soon
                    || !(self.home_new(&into)? || m.home_moves_used)
                {
                    self.hit("home: moved whole, and no run begins");
                    return Ok(None);
                }
                self.hit("home: moved whole, then paid out");
                Ok(Some(p))
            }
            rules::HomeStart::Gathers => {
                for i in &f.inputs {
                    let (Some(a), Some(from)) = (&i.address, &i.prev_txid) else {
                        continue;
                    };
                    if !i.script_type.as_ref().is_some_and(rules::home_new_type) {
                        continue;
                    }
                    let Some(b) = self.home_tx(from, left)? else {
                        return Ok(None);
                    };
                    let least = if m.home_gathers_four { 4 } else { 5 };
                    let soon = (time(&b).zip(time(f))).is_some_and(|(b, f)| b + 3 * 86_400 >= f);
                    let of_type = b
                        .inputs
                        .iter()
                        .all(|i| i.script_type.as_ref() == Some(deposit));
                    if b.total_out() <= b.total_in()
                        && (rules::home_alike(f, &b) || m.home_gathers_habits)
                        && rules::home_pays_several(&b, least, m)
                        && (soon || m.home_gathers_old)
                        && (of_type || m.home_gathers_type)
                        && (self.home_new(a)? || m.home_gathers_used)
                    {
                        self.hit("home: spent beside a change");
                        return Ok(Some(f.clone()));
                    }
                }
                self.hit("home: spent beside no change");
                Ok(None)
            }
        }
    }

    /// §3.4c "The name", 1 and 2: the label on the coins `n` spends beside the wallet's own.
    fn home_label(
        &mut self,
        n: &UtxoTx,
        from: &BTreeSet<Address>,
        a: &Address,
        deposit: &ScriptType,
    ) -> Option<Label> {
        use EntityCategory::{MiningPool, Mixer, Sanctioned};
        let (m, labels, stop) = (self.m, self.spenders, self.stop);
        let own = |x: &Address| from.contains(x) || x == a;
        let theirs = |x: &Address| {
            labels.get(x).filter(|l| {
                label_rules::stops(l, stop, m)
                    && !matches!(l.category, Mixer | MiningPool | Sanctioned)
            })
        };
        // 1.
        let beside: Vec<(&Label, bool)> = (n.inputs.iter())
            .filter_map(|i| Some((i.address.as_ref()?, i.script_type.as_ref() == Some(deposit))))
            .filter(|(x, _)| !own(x))
            .filter_map(|(x, t)| Some((theirs(x)?, t)))
            .collect();
        let sure = beside.iter().map(|(l, _)| l.claim.confidence()).max()?;
        let label = (beside.iter().find(|(l, _)| l.claim.confidence() == sure))
            .expect("one")
            .0
            .clone();
        if !beside.iter().any(|(_, t)| *t) && !m.home_any_type {
            self.hit("home: no name on the deposit's type");
            return None;
        }
        // 2.
        let name = label.entity.to_lowercase();
        let other = |x: &Address| {
            labels
                .get(x)
                .is_some_and(|l| l.entity.to_lowercase() != name)
        };
        let there = label_rules::input_addresses(n);
        if (there.into_iter().any(other) || from.iter().any(other) || other(a)) && !m.home_two_names
        {
            self.hit("home: another name");
            return None;
        }
        Some(label)
    }

    /// §3.4c "A round payment": the label of the company whose coins gather the rest.
    fn home_rounds(
        &mut self,
        f: &UtxoTx,
        deposit: &ScriptType,
        left: &mut u32,
    ) -> Result<Option<Label>, String> {
        let m = self.m;
        let most = if m.home_rounds_seven { 7 } else { 6 };
        let (mut t, mut from) = (f.clone(), BTreeSet::new());
        for _ in 0..most {
            from.extend(label_rules::input_addresses(&t).into_iter().cloned());
            let Some(c) = rules::home_rest(&t, m).cloned() else {
                self.hit("home: no round amount further on");
                return Ok(None);
            };
            let a = c.address.clone().expect("two addresses paid");
            let spends = self.look_at_spends(&t.txid).map_err(|e| {
                format!("could not read the next payments of the wallet that spent this: {e}")
            })?;
            let by = |k: usize| (spends.get(k).filter(|s| s.spent))?.spending_txid.clone();
            let Some(id) = by(c.index as usize) else {
                return Ok(None);
            };
            let paid_too = by(1 - c.index as usize).as_ref() == Some(&id) && !m.home_rounds_both;
            let Some(n) = self.home_tx(&id, left)? else {
                return Ok(None);
            };
            let soon = match (&n.block, &t.block) {
                (Some(n), Some(t)) => n.time <= t.time + 48 * 3_600 || m.home_late,
                _ => false,
            };
            if paid_too
                || !soon
                || n.total_out() > n.total_in()
                || (label_rules::input_addresses(&n).iter()).any(|a| self.start_addrs.contains(*a))
                || label_rules::holders_own(&n, self.labels, self.stop, m)
                || (!rules::home_alike(f, &n) && !m.home_habits)
            {
                self.hit("home: the rest is another wallet's");
                return Ok(None);
            }
            if n.inputs.len() == 1 {
                if !self.home_new(&a)? && !m.home_used_way {
                    return Ok(None);
                }
                self.hit("home: one more round amount");
                t = n;
                continue;
            }
            if rules::built_by_several(&n, m).is_some() && !m.home_several {
                return Ok(None);
            }
            let Some(label) = self.home_label(&n, &from, &a, deposit) else {
                return Ok(None);
            };
            if !self.home_new(&a)? && !m.home_used {
                return Ok(None);
            }
            self.hit("home: the rest of a round amount named it");
            return Ok(Some(label));
        }
        Ok(None)
    }

    /// §3.4c "The same fee rate": the label of the company whose coins gather the output that goes on
    /// like the wallet's change.
    fn home_rates(
        &mut self,
        f: &UtxoTx,
        deposit: &ScriptType,
        left: &mut u32,
    ) -> Result<Option<Label>, String> {
        let m = self.m;
        let (mut t, mut from) = (f.clone(), BTreeSet::new());
        for _ in 0..6 {
            from.extend(label_rules::input_addresses(&t).into_iter().cloned());
            if !rules::home_rate(&t, m) {
                self.hit("home: no fee rate to go by further on");
                return Ok(None);
            }
            let mut like: Vec<(Address, UtxoTx)> = Vec::new();
            for k in 0..2 {
                let o = &t.outputs[k];
                if Some(&o.script_type) != t.inputs[0].script_type.as_ref() {
                    continue;
                }
                let spends = self.look_at_spends(&t.txid).map_err(|e| {
                    format!("could not read the next payments of the wallet that spent this: {e}")
                })?;
                let by = |k: usize| (spends.get(k).filter(|s| s.spent))?.spending_txid.clone();
                let Some(id) = by(k) else { continue };
                let Some(n) = self.home_tx(&id, left)? else {
                    return Ok(None);
                };
                let a = o.address.clone().expect("two addresses paid");
                if by(1 - k).as_ref() != Some(&id)
                    && rules::home_alike(f, &n)
                    && rules::home_same_rate(&t, &n, m)
                    && self.home_new(&a)?
                {
                    like.push((a, n));
                }
            }
            if like.len() == 2 && !m.home_rate_two {
                self.hit("home: both outputs go on at the same fee rate");
                return Ok(None);
            }
            if like.is_empty() {
                self.hit("home: neither output goes on at the same fee rate");
                return Ok(None);
            }
            let (a, n) = like.remove(0);
            let soon =
                matches!((&n.block, &t.block), (Some(n), Some(t)) if n.time <= t.time + 48 * 3_600);
            if !soon
                || n.total_out() > n.total_in()
                || (label_rules::input_addresses(&n).iter()).any(|a| self.start_addrs.contains(*a))
                || label_rules::holders_own(&n, self.labels, self.stop, m)
            {
                return Ok(None);
            }
            if n.inputs.len() == 1 {
                self.hit("home: one more payment at the same fee rate");
                t = n;
                continue;
            }
            if n.inputs.len() > 100 && !m.home_rate_sweep {
                self.hit("home: a large gathering at the same fee rate");
                return Ok(None);
            }
            if rules::built_by_several(&n, m).is_some() {
                return Ok(None);
            }
            let Some(label) = self.home_label(&n, &from, &a, deposit) else {
                return Ok(None);
            };
            self.hit("home: the change at the same fee rate named it");
            return Ok(Some(label));
        }
        Ok(None)
    }

    /// §3.4c "The name": whom `n` names, which gathers the change `c`.
    fn home_name(
        &mut self,
        txs: &[UtxoTx],
        n: &UtxoTx,
        from: &BTreeSet<Address>,
        c: &TxOutput,
        deposit: &ScriptType,
        left: &mut u32,
    ) -> Result<Option<Label>, String> {
        let (m, labels) = (self.m, self.labels);
        let a = c.address.as_ref().expect("has one");
        let Some(label) = self.home_label(n, from, a, deposit) else {
            return Ok(None);
        };
        let own = |x: &Address| from.contains(x) || x == a;
        let name = label.entity.to_lowercase();
        let other = |x: &Address| (labels.get(x)).is_some_and(|l| l.entity.to_lowercase() != name);
        // 3.
        let mut made: Vec<&String> = Vec::new();
        for i in &n.inputs {
            let (Some(x), Some(p)) = (&i.address, &i.prev_txid) else {
                continue;
            };
            let of_run = txs.iter().any(|t| t.txid == *p);
            if i.script_type.as_ref() == Some(&c.script_type)
                && !own(x)
                && !of_run
                && !made.contains(&p)
            {
                made.push(p);
            }
        }
        let mut counted = m.home_alone;
        for p in made.into_iter().take(if m.home_nine_read { 9 } else { 8 }) {
            let Some(t) = self.home_tx(p, left)? else {
                return Ok(None);
            };
            let payers = label_rules::input_addresses(&t);
            if (!rules::home_alike(&txs[0], &t) && !m.home_other_habits)
                || (payers.iter().any(|x| other(x)) && !m.home_payer_name)
            {
                self.hit("home: a coin of another wallet");
                return Ok(None);
            }
            // 4.
            let near = match (&t.block, &n.block) {
                (Some(t), Some(n)) => t.time + 3 * 86_400 >= n.time || m.home_old_coins,
                _ => false,
            };
            counted |= near && !payers.is_empty() && !payers.iter().any(|x| own(x));
        }
        if !counted {
            self.hit("home: no other payer");
            return Ok(None);
        }
        // 5.
        if !self.home_new(a)? && !m.home_used {
            self.hit("home: the change at an address used before");
            return Ok(None);
        }
        Ok(Some(label))
    }

    /// §3.4b: the coin was spent by a wallet that pays many people, batch after batch. `true`: it
    /// ended here.
    fn fwd_batches(&mut self, c: &Coin, at: &At, tx: &UtxoTx, exempt: bool) -> bool {
        if !self.runs_on || exempt || self.stop > Confidence::Medium {
            return false;
        }
        let found = match self.runs.get(&tx.txid) {
            Some(v) => v.clone(),
            None => match self.batches(tx) {
                Ok(v) => {
                    self.runs.insert(tx.txid.clone(), v.clone());
                    v
                }
                Err(e) => {
                    self.hit("batches: a payment could not be read");
                    let why = "could not read the next payments of the wallet that spent this";
                    self.unexplored(at, c.amount, StopReason::Error(format!("{why}: {e}")));
                    return true;
                }
            },
        };
        let Some(label) = found else {
            return false;
        };
        let what = "wallet that pays many people in batches";
        let (title, category, claim) = match label {
            Some(l) => {
                self.hit("lead batches named");
                let level = l.claim.confidence().min(Confidence::Medium);
                let title = format!("Likely {}: {what}", label_rules::shown(&l));
                (title, l.category, inference("label.batch_run", level))
            }
            None => {
                self.hit("lead batches");
                let title = format!("Likely a {what}");
                let claim = inference("service.batch_run", Confidence::Medium);
                (title, EntityCategory::UnknownService, claim)
            }
        };
        self.spent_lead(c, at, tx, title, category, claim);
        true
    }

    /// §3.4b on the payment `tx`: `None` where it says nothing, else the label that names the
    /// wallet, if one does.
    fn batches(&mut self, tx: &UtxoTx) -> Result<Option<Option<Label>>, String> {
        let m = self.m;
        if !rules::run_payment(tx, m) {
            return Ok(None);
        }
        let mut run = vec![tx.clone()];
        loop {
            let last = run.last().expect("one").clone();
            let ins = label_rules::input_addresses(&last);
            if ins.iter().any(|a| self.start_addrs.contains(*a))
                || label_rules::holders_own(&last, self.labels, self.stop, m)
            {
                self.hit("batches: a start's or a perpetrator's payment");
                return Ok(None);
            }
            if rules::run_receivers(&run, m) >= 50 {
                break;
            }
            let Some(next) = self.next_batch(&run)? else {
                return Ok(None);
            };
            run.push(next);
        }
        if rules::run_one_holder(&run, m) {
            self.hit("batches: possibly one holder");
            return Ok(None);
        }
        // Nobody named yet: the next payments of the run are read for a name alone.
        loop {
            let named = label_rules::run_name(&run, self.spenders, self.stop, m);
            if named.is_some() || m.batches_name_near {
                return Ok(Some(named.flatten()));
            }
            let Some(next) = self.spender_of_change(&run)? else {
                return Ok(Some(None));
            };
            let ins = label_rules::input_addresses(&next);
            if ins.iter().any(|a| self.start_addrs.contains(*a))
                || label_rules::holders_own(&next, self.labels, self.stop, m)
            {
                return Ok(Some(None));
            }
            let last = run.last().expect("one");
            if !rules::run_next(last, &next, m) {
                if !rules::run_gathered(last, &next, m) {
                    self.hit("batches: the end names nobody");
                    return Ok(Some(None));
                }
                self.hit("batches: the end is asked for a name");
                let named = label_rules::run_name(&[next], self.spenders, self.stop, m);
                return Ok(Some(named.flatten()));
            }
            self.hit("batches: read on for a name");
            run.push(next);
        }
    }

    /// §3.4b step 4: the payment that joins the run next, if one does.
    fn next_batch(&mut self, run: &[UtxoTx]) -> Result<Option<UtxoTx>, String> {
        let last = run.last().expect("one");
        let next = self.spender_of_change(run)?;
        let next = next.filter(|n| rules::run_next(last, n, self.m));
        if next.is_none() {
            self.hit("batches: another wallet's payment");
        }
        Ok(next)
    }

    /// §3.4b step 4: the payment that spends the last one's change, if it can be told.
    fn spender_of_change(&mut self, run: &[UtxoTx]) -> Result<Option<UtxoTx>, String> {
        let m = self.m;
        let last = run.last().expect("one").clone();
        let Some(vout) = rules::run_goes_on(&last, m) else {
            self.hit("batches: change of another type");
            return Ok(None);
        };
        if run.len() > if m.batches_nine { 9 } else { 8 } || m.batches_alone {
            self.hit("batches: eight payments on");
            return Ok(None);
        }
        let spends = self.look_at_spends(&last.txid)?;
        let Some(s) = spends.get(vout as usize).cloned() else {
            return Err(format!(
                "unexpected response from {}: no spend record for {}:{vout}",
                self.data.name(),
                last.txid
            ));
        };
        let by = s.spending_txid.clone().filter(|_| self.made(&s));
        let Some(by) = by else {
            self.hit("batches: change unspent");
            return Ok(None);
        };
        let next = match (self.fetched.get(&by), self.sampled.get(&by)) {
            (Some(t), _) | (None, Some(t)) => t.clone(),
            _ if self.sampled.len() as u32 >= self.max_txs => {
                self.hit("batches: past the allowance");
                return Ok(None);
            }
            _ => {
                let t = self.data.tx(&by)?;
                self.sampled.insert(by, t.clone());
                t
            }
        };
        let sound = next.total_out() <= next.total_in();
        Ok(sound.then_some(next))
    }

    /// Step 10, §3.3b: the coin was spent by a busy wallet. `true`: it ended here.
    fn fwd_own_wallet(&mut self, c: &Coin, at: &At, tx: &UtxoTx, exempt: bool) -> bool {
        let s = tx.txid.clone();
        let level = match self.own_verdicts.get(&s) {
            Some(v) => v.clone(),
            None => {
                let mut ins = tx.inputs.iter().filter_map(|i| i.address.as_ref());
                let v = if exempt || ins.any(|a| self.start_addrs.contains(a)) {
                    None
                } else {
                    match self.own_wallet(tx) {
                        Ok(v) => v,
                        Err(e) => {
                            self.unexplored(at, c.amount, StopReason::Error(e));
                            return true;
                        }
                    }
                };
                self.own_verdicts.insert(s.clone(), v.clone());
                v
            }
        };
        let Some((level, label)) = level else {
            return false;
        };
        self.hit("lead own wallet (forward)");
        if label.is_some() {
            self.hit("lead own wallet named (forward)");
        }
        self.own_lead(c, at, tx, level, label);
        true
    }

    /// The lead of §3.3b, forward.
    fn own_lead(
        &mut self,
        c: &Coin,
        at: &At,
        tx: &UtxoTx,
        level: Confidence,
        label: Option<Label>,
    ) {
        let (title, category, claim) = self.own_end(level, label);
        self.spent_lead(c, at, tx, title, category, claim);
    }

    /// The whole coin as one end at its address, by the payment that spent it.
    fn spent_lead(
        &mut self,
        c: &Coin,
        at: &At,
        tx: &UtxoTx,
        title: String,
        category: EntityCategory,
        claim: Claim,
    ) {
        let s = tx.txid.clone();
        let mut path = c.route.path.clone();
        path.push(s.clone());
        self.lead(Part {
            kind: LeadKind::Endpoint,
            title,
            category: Some(category),
            address: at.address.clone(),
            via: at.address.clone(),
            txid: s,
            vout: None,
            mixed: c.mixed.clone(),
            amount: c.amount,
            certain: Self::part_certain(at, c.amount),
            time: tx.block.as_ref().map(|b| b.time),
            path,
            claim,
        });
    }

    /// Step 9.
    fn fwd_coinjoin(&mut self, c: Coin, at: &At, tx: &UtxoTx, cj: rules::Cj) {
        self.hit(match (cj.kind, cj.level) {
            (rules::CjKind::Whirlpool, _) => "CoinJoin Whirlpool",
            (rules::CjKind::WabiSabi, _) => "CoinJoin WabiSabi",
            (rules::CjKind::Chip, _) => "CoinJoin chip split",
            (rules::CjKind::Generic, Confidence::High) => "CoinJoin generic High",
            (rules::CjKind::Generic, _) => "CoinJoin generic Medium",
        });
        let s = tx.txid.clone();
        let hop = c.route.hops() + 1;
        let from = (at.address.clone(), c.key());
        let input = tx
            .inputs
            .iter()
            .position(|i| i.prev_txid.as_deref() == Some(&c.txid) && i.prev_vout == c.vout);
        let pairs = rules::coinjoin_change(tx, &cj, self.m);
        let mut rest = c.amount;
        if let Some(i) = input
            && let Some(p) = pairs[i]
        {
            self.hit("CoinJoin change matched (forward)");
            let v = tx.inputs[i].value.max(1) as u128;
            let w = tx.outputs[p].value as u128;
            let st = self.cj_in.entry((s.clone(), i)).or_default();
            st.0 += c.amount;
            let base = if self.m.uncapped {
                st.0 as u128
            } else {
                (st.0 as u128).min(v)
            };
            let owed = (base * w / v) as u64;
            let raised = owed.saturating_sub(st.1);
            // §3.3: "The matched change never counts for more than the coin it pairs with".
            let inc = raised.min(c.amount);
            let later = st.0 > c.amount;
            st.1 = st.1.max(owed);
            rest = c.amount.saturating_sub(inc);
            if inc == 0 {
                self.hit("CoinJoin change of 0 sats queued");
            }
            if later {
                self.hit("CoinJoin change: a later part");
            }
            let mixed = c.mixed.clone().or_else(|| Some(s.clone()));
            let out = &tx.outputs[p];
            self.flow(
                &s,
                hop,
                from.clone(),
                (out.address.clone(), format!("{s}:{}", out.index)),
                mixed.clone(),
                inc,
                FlowRole::Change {
                    confidence: Confidence::High,
                    evidence: Vec::new(),
                },
                false,
                Some(NOTE_ANY),
            );
            self.arrive_coin(Coin {
                txid: s.clone(),
                vout: out.index,
                amount: inc,
                route: c.route.then(&s, c.route.counted + 1),
                mixed,
                peel: false,
                certain: 0,
            });
        }
        if rest > 0 {
            self.flow(
                &s,
                hop,
                from,
                (None, s.clone()),
                c.mixed.clone(),
                rest,
                FlowRole::Payment,
                false,
                Some(NOTE_ANY),
            );
            self.hit("lead CoinJoin (forward)");
            let mut path = c.route.path.clone();
            path.push(s.clone());
            let title = self.coinjoin_title("Likely mixed in", tx, cj);
            self.lead(Part {
                kind: LeadKind::Endpoint,
                title,
                category: Some(EntityCategory::Mixer),
                address: None,
                via: at.address.clone(),
                txid: s.clone(),
                vout: None,
                mixed: c.mixed.clone(),
                amount: rest,
                certain: if rest < c.amount {
                    0
                } else {
                    Self::part_certain(at, rest)
                },
                time: tx.block.as_ref().map(|b| b.time),
                path,
                claim: inference("coinjoin", cj.level),
            });
        }
    }

    /// The one-owner rules (§3.3a) on a consolidation or service spend at or above the stop
    /// level: whether one holds, and the first sample that could not be read. Where a rule's
    /// boundary decides (the rule read one step the other way would decide otherwise), its
    /// coverage key is counted.
    fn one_owner(&mut self, tx: &UtxoTx) -> (bool, Option<Fail>) {
        let m = *self.m;
        let samples = rules::samples(tx);
        let mut first: Option<Fail> = None;
        // Post-mix.
        if rules::postmix_applies(tx) {
            self.hit("post-mix rule tried");
            let (mut read, mut cjs, mut tx0s) = (0usize, 0usize, 0usize);
            for s in &samples {
                match self.sample(s) {
                    Ok(t) => {
                        read += 1;
                        match rules::kind(&t, &m) {
                            // "of any kind" by §3.3's kind of a transaction
                            Kind::CoinJoin(_) => cjs += 1,
                            // "a Whirlpool Tx0 does not count, even one that also meets a
                            // CoinJoin kind's rule"
                            Kind::Tx0(_) if rules::coinjoin(&t, &m).is_some() => tx0s += 1,
                            _ => {}
                        }
                    }
                    Err(f) => {
                        first.get_or_insert(f);
                    }
                }
            }
            let holds = |one: bool, tx0: bool, gt: bool| {
                let c = cjs + if tx0 { tx0s } else { 0 };
                read >= if one { 1 } else { 2 }
                    && if gt {
                        c * 10 > read * 6
                    } else {
                        c * 10 >= read * 6
                    }
            };
            let real = holds(m.postmix_one, m.postmix_tx0, m.postmix_gt);
            if holds(!m.postmix_one, m.postmix_tx0, m.postmix_gt) != real {
                self.hit("post-mix: at least two read decided");
            }
            if holds(m.postmix_one, !m.postmix_tx0, m.postmix_gt) != real {
                self.hit("post-mix: a Tx0 sample decided");
            }
            if holds(m.postmix_one, m.postmix_tx0, !m.postmix_gt) != real {
                self.hit("post-mix: exactly 60% decided");
            }
            if real {
                self.hit("post-mix rule holds");
                return (true, first);
            }
        }
        // Dormancy.
        if let Some(b) = &tx.block {
            self.hit("dormancy rule tried");
            if first.is_some() {
                self.hit("sample failure then another rule tried");
            }
            let time = b.time;
            // Each sample read and confirmed gives an age, here in seconds (never below 0).
            let mut ages: Vec<u64> = Vec::new();
            for s in &samples {
                match self.sample(s) {
                    Ok(t) => {
                        if let Some(sb) = &t.block {
                            ages.push(time.saturating_sub(sb.time));
                        }
                    }
                    Err(f) => {
                        first.get_or_insert(f);
                    }
                }
            }
            let holds = |ge: bool, seconds: bool, half: bool| {
                let limit = DORMANT_AFTER_DAYS;
                let dormant = ages
                    .iter()
                    .filter(|&&a| {
                        // "in whole days rounded down ... more than 90 days"
                        let (age, limit) = if seconds {
                            (a, limit * 86_400)
                        } else {
                            (a / 86_400, limit)
                        };
                        if ge { age >= limit } else { age > limit }
                    })
                    .count();
                !ages.is_empty()
                    && if half {
                        dormant * 2 >= ages.len()
                    } else {
                        dormant * 2 > ages.len()
                    }
            };
            let real = holds(m.dormant_ge, m.dormant_seconds, m.dormant_half);
            if holds(!m.dormant_ge, m.dormant_seconds, m.dormant_half) != real {
                self.hit("dormancy: an age of 90 days decided");
            }
            if holds(m.dormant_ge, !m.dormant_seconds, m.dormant_half) != real {
                self.hit("dormancy: an age rounded down to 90 days decided");
            }
            if holds(m.dormant_ge, m.dormant_seconds, !m.dormant_half) != real {
                self.hit("dormancy: exactly half decided");
            }
            if real {
                self.hit("dormancy rule holds");
                return (true, first);
            }
        }
        // Regathering.
        if rules::regather_applies(tx) {
            self.hit("regathering rule tried");
            if first.is_some() {
                self.hit("sample failure then another rule tried");
            }
            let own: HashSet<&Address> = tx
                .inputs
                .iter()
                .filter_map(|i| i.address.as_ref())
                .collect();
            // How many sampled transactions each address funds: its own addresses left out
            // ("not input addresses of the consolidation itself"), and kept.
            let mut funded: BTreeMap<Address, usize> = BTreeMap::new();
            let mut funded_own: BTreeMap<Address, usize> = BTreeMap::new();
            let mut all = true;
            for s in &samples {
                match self.sample(s) {
                    Ok(t) => {
                        let funders: HashSet<&Address> =
                            t.inputs.iter().filter_map(|i| i.address.as_ref()).collect();
                        for a in funders {
                            *funded_own.entry(a.clone()).or_default() += 1;
                            if !own.contains(a) {
                                *funded.entry(a.clone()).or_default() += 1;
                            }
                        }
                    }
                    Err(f) => {
                        first.get_or_insert(f);
                        all = false;
                        break;
                    }
                }
            }
            let n = samples.len();
            let best = |map: &BTreeMap<Address, usize>| map.values().copied().max().unwrap_or(0);
            let holds = |own: bool, least: usize| {
                let b = best(if own { &funded_own } else { &funded });
                all && b >= least && b * 10 >= n * 6
            };
            let least = |four: bool, two: bool| {
                if four {
                    4
                } else if two {
                    2
                } else {
                    3
                }
            };
            let real = holds(m.regather_own, least(m.regather_four, m.regather_two));
            if holds(!m.regather_own, least(m.regather_four, m.regather_two)) != real {
                self.hit("regathering: the consolidation's own address decided");
            }
            if holds(m.regather_own, least(!m.regather_four, m.regather_two)) != real {
                self.hit("regathering: at least 3 against 4 decided");
            }
            if holds(m.regather_own, least(m.regather_four, !m.regather_two)) != real {
                self.hit("regathering: at least 3 against 2 decided");
            }
            if real {
                self.hit("regathering rule holds");
                return (true, first);
            }
        }
        (false, first)
    }

    /// Step 10. `true`: the coin ended here.
    fn fwd_service(&mut self, c: &Coin, at: &At, tx: &UtxoTx, sh: Shape, exempt: bool) -> bool {
        let s = tx.txid.clone();
        let service = match self.verdicts.get(&s) {
            Some(v) => {
                let v = v.clone();
                self.hit("verdict reused");
                v
            }
            None => match self.fwd_verdict(tx, sh, exempt) {
                Ok(v) => {
                    self.verdicts.insert(s.clone(), v.clone());
                    v
                }
                Err(f) => {
                    self.fail_lead(at, c.amount, f);
                    return true;
                }
            },
        };
        let Some(service) = service else {
            return false;
        };
        let what = match sh {
            Shape::Consolidation { n, recipients, .. } => {
                self.hit(if recipients > 2 {
                    "lead service spend (forward)"
                } else {
                    "lead consolidation (forward)"
                });
                let held = at.address.as_ref().and_then(|a| self.labels.get(a));
                let whose = held
                    .filter(|l| label_rules::holder(l, self.stop, self.m))
                    .map(|l| format!(" of {}", label_rules::shown(l)))
                    .unwrap_or_default();
                if !whose.is_empty() {
                    self.hit("lead a listed holder's deposit at a service");
                }
                format!(
                    "deposit{whose} swept together with {} other addresses",
                    n - 1
                )
            }
            Shape::Batch { n, .. } => {
                self.hit("lead batch payout (forward)");
                format!("wallet paid out in a batch payout to {n} addresses")
            }
        };
        let (title, category, claim) = self.shape_end(service, &what);
        let mut path = c.route.path.clone();
        path.push(s.clone());
        self.lead(Part {
            kind: LeadKind::Endpoint,
            title,
            category: Some(category),
            address: at.address.clone(),
            via: at.address.clone(),
            txid: s,
            vout: None,
            mixed: c.mixed.clone(),
            amount: c.amount,
            certain: Self::part_certain(at, c.amount),
            time: tx.block.as_ref().map(|b| b.time),
            path,
            claim,
        });
        true
    }

    /// Step 10's verdict, made once a transaction; `Err`: a sample could not be read.
    fn fwd_verdict(
        &mut self,
        tx: &UtxoTx,
        sh: Shape,
        exempt: bool,
    ) -> Result<Option<Service>, Fail> {
        let (labels, stop, start_addrs) = (self.spenders, self.stop, self.start_addrs.clone());
        let past = self.past;
        let starts = |a: &Address| start_addrs.contains(a);
        let has_start = tx
            .inputs
            .iter()
            .any(|i| i.address.as_ref().is_some_and(starts));
        let mut at_start = exempt || has_start;
        // The one exception at the start (ADR-0105): "judged like any other".
        if at_start && !self.labels.is_empty() {
            let named = |m: &Muts| label_rules::start_named(tx, starts, labels, stop, past, m);
            let real = named(self.m);
            let mut two = *self.m;
            two.label_start_two ^= true;
            let decided = named(&two) != real;
            if real {
                self.hit("start's own sweep: three labelled addresses");
                at_start = false;
            } else if decided {
                self.hit("start's own sweep: only two labelled addresses");
            }
        }
        let mut level = sh.level();
        if self.dir == Direction::Forward && !self.m.label_person_low {
            level = self.raised(tx, sh, level);
        }
        if level >= self.stop && self.holders_own(tx) {
            return Ok(None);
        }
        let sweep = matches!(sh, Shape::Consolidation { .. });
        let (holds, fail) = if sweep && level >= self.stop {
            self.one_owner(tx)
        } else {
            (false, None)
        };
        if at_start {
            self.hit("shape at the start followed");
            if fail.is_some() {
                self.hit("start input check failed (forward)");
                self.start_failed += 1;
            }
            return Ok(None);
        }
        if let Some(f) = fail {
            self.hit("sample failure stops the coin");
            if self.sample_failed_at.contains(&tx.txid) {
                self.hit("verdict worked out again after a sample failure");
            }
            self.sample_failed_at.insert(tx.txid.clone());
            return Err(f);
        }
        if level < self.stop {
            self.hit("shape below the stop level followed");
        }
        if level < self.stop || holds {
            return Ok(None);
        }
        if has_start {
            self.hit("start's own sweep ends as a named service");
        }
        Ok(Some(self.service(tx, sweep, level)))
    }

    /// §3.3a "Listed holders": a sanctioned person's deposit in a sweep Low by shape is Medium.
    fn raised(&mut self, tx: &UtxoTx, sh: Shape, level: Confidence) -> Confidence {
        if matches!(sh, Shape::Consolidation { .. })
            && level == Confidence::Low
            && label_rules::persons_sweep(tx, self.labels, self.stop)
        {
            self.hit("sanctioned person's deposit in a small sweep");
            return Confidence::Medium;
        }
        level
    }

    /// §2: a consolidation or payout that is a perpetrator's own.
    fn holders_own(&mut self, tx: &UtxoTx) -> bool {
        let own = label_rules::holders_own(tx, self.labels, self.stop, self.m);
        if own {
            self.hit("a perpetrator's own sweep or payout followed");
            self.see_holder(tx);
        }
        own
    }

    /// Who a service by shape is named after, and at which level.
    fn service(&mut self, tx: &UtxoTx, sweep: bool, level: Confidence) -> Service {
        let payees = sweep && (self.dir == Direction::Forward || self.m.label_payees_backward);
        let name =
            label_rules::shape_name(tx, payees, self.spenders, self.labels, self.stop, self.m);
        for (flip, key) in [
            (0, "service by shape: equally certain names"),
            (1, "service by shape: a payee's label without a name"),
        ] {
            let mut m = *self.m;
            match flip {
                0 => m.label_tie_first ^= true,
                _ => m.label_nameless_none ^= true,
            }
            let other =
                label_rules::shape_name(tx, payees, self.spenders, self.labels, self.stop, &m);
            if other.map(|(l, _)| label_rules::shown(&l))
                != name.as_ref().map(|(l, _)| label_rules::shown(l))
            {
                self.hit(key);
            }
        }
        Service { level, name }
    }

    /// The title, category and claim of a service by shape: "Likely service: …", or named.
    fn shape_end(&mut self, s: Service, what: &str) -> (String, EntityCategory, Claim) {
        match s.name {
            Some((l, level)) => {
                self.hit("service by shape named by a label");
                (
                    format!("Likely {}: {what}", label_rules::shown(&l)),
                    l.category,
                    inference("label.same_wallet", s.level.min(level)),
                )
            }
            None => (
                format!("Likely service: {what}"),
                EntityCategory::UnknownService,
                inference("service.tx_shape", s.level),
            ),
        }
    }

    fn seen_list(&self) -> Vec<ct_trace::LabelSeen> {
        self.labels_seen
            .values()
            .map(|l| ct_trace::LabelSeen {
                address: l.address.clone(),
                entity: label_rules::company(l),
                category: l.category,
                claim: l.claim.clone(),
            })
            .collect()
    }

    /// §6: a coin wholly made of traced funds never mixed.
    fn clean_coin(&self, prev: Option<&str>, vout: u32) -> bool {
        let Some(p) = prev else {
            return false;
        };
        (self.seed_coins.contains(&(p.to_string(), vout)) && self.start_mixed.is_none())
            || self.clean_through.contains(p)
    }

    /// Counts the boundaries of the pure rules (§3) that decide this transaction: the rule
    /// read one step the other way (each boundary's mutation) would decide otherwise. Also the
    /// variants of a rule's input the text names.
    fn boundaries(&mut self, tx: &UtxoTx) {
        let m = *self.m;
        let alt = |f: fn(&mut Muts)| {
            let mut a = m;
            f(&mut a);
            a
        };
        let kind_of = |mm: &Muts| format!("{:?}", rules::kind(tx, mm));
        let real_kind = kind_of(&m);
        let kinds: [Alt; 11] = [
            ("WabiSabi: 25 input addresses decided", |a| {
                a.wabisabi_addrs ^= true
            }),
            ("Whirlpool: 2 input addresses decided", |a| {
                a.whirlpool_one_address ^= true
            }),
            ("chip split: 2 input addresses decided", |a| {
                a.chip_one_address ^= true
            }),
            ("generic: 2 input addresses decided", |a| {
                a.generic_one_address ^= true
            }),
            ("WabiSabi: exactly 90% distinct decided", |a| {
                a.wabisabi_distinct ^= true
            }),
            ("Whirlpool: distinct outputs decided", |a| {
                a.whirlpool_places ^= true
            }),
            ("chip split: one other output decided", |a| {
                a.chip_others ^= true
            }),
            ("chip split: under a tenth decided", |a| {
                a.chip_tenth ^= true
            }),
            ("generic: 6 inputs per equal output decided", |a| {
                a.generic_per_input ^= true
            }),
            ("batch payout: fewer inputs decided", |a| a.batch_le ^= true),
            ("Tx0: the Samourai shutdown time decided", |a| {
                a.samourai_le ^= true
            }),
        ];
        for (key, f) in kinds {
            if kind_of(&alt(f)) != real_kind {
                self.hit(key);
            }
        }
        if let Kind::CoinJoin(cj) = rules::kind(tx, &m) {
            let other = alt(|a| a.cj_change_single ^= true);
            if rules::coinjoin_change(tx, &cj, &m) != rules::coinjoin_change(tx, &cj, &other) {
                self.hit("CoinJoin change: an output another input also matches decided");
            }
            let other = alt(|a| a.cj_change_not_smaller ^= true);
            if rules::coinjoin_change(tx, &cj, &m) != rules::coinjoin_change(tx, &cj, &other) {
                self.hit("CoinJoin change: an output at least as large as the input decided");
            }
        }
        let real_change = rules::change(tx, &m);
        let changes: [Alt; 5] = [
            ("change guess: a Tx0 meeting a CoinJoin rule decided", |a| {
                a.change_tx0 ^= true
            }),
            (
                "change guess: an input of unknown script type decided",
                |a| a.script_unknown ^= true,
            ),
            ("change guess: 3 trailing zeros as round decided", |a| {
                a.round_three ^= true
            }),
            ("change guess: 3 trailing zeros as not round decided", |a| {
                a.not_round_three ^= true
            }),
            (
                "change guess: an output equal to the smallest input decided",
                |a| a.optimal_le ^= true,
            ),
        ];
        for (key, f) in changes {
            if rules::change(tx, &alt(f)) != real_change {
                self.hit(key);
            }
        }
        if rules::peel_step(tx, &alt(|a| a.peel_ratio ^= true)) != rules::peel_step(tx, &m) {
            self.hit("peel step: exactly 5 times decided");
        }
        let real_close = rules::channel_close(tx, &m);
        let closes: [Alt; 8] = [
            ("channel close: item 1 decided", |a| a.close_word1 ^= true),
            ("channel close: item 2 decided", |a| a.close_word2 ^= true),
            ("channel close: item 4 decided", |a| a.close_word4 ^= true),
            ("channel close: item 6 decided", |a| a.close_word6 ^= true),
            ("channel close: item 7 decided", |a| a.close_word7 ^= true),
            (
                "channel close: the locktime without the sequence decided",
                |a| a.force_lock ^= true,
            ),
            (
                "channel close: the sequence without the locktime decided",
                |a| a.force_seq ^= true,
            ),
            ("channel close: whitespace other than spaces decided", |a| {
                a.close_spaces ^= true
            }),
        ];
        for (key, f) in closes {
            if rules::channel_close(tx, &alt(f)) != real_close {
                self.hit(key);
            }
        }
        if real_close && let Some(ws) = &tx.inputs[0].witness_script {
            let items = rules::script_items(ws, &m);
            let key = |s: &str| s.len() == 66 && s.bytes().all(|b| b.is_ascii_hexdigit());
            if !(key(items[2]) && key(items[4])) {
                self.hit("channel-close key item not 66 hex characters");
            }
        }
        if let Some(t) = rules::tx0(tx, &m) {
            let premix: HashSet<&Address> = tx
                .outputs
                .iter()
                .filter(|o| o.value == t.premix)
                .filter_map(|o| o.address.as_ref())
                .collect();
            if tx.outputs.iter().any(|o| {
                o.value != t.premix && o.address.as_ref().is_some_and(|a| premix.contains(a))
            }) {
                self.hit("Tx0 premix address shared with another output");
            }
        }
    }

    /// The note of an ordinary transaction's edges (§2 "Flows": "the channel close, else the
    /// verdict's note, else its shape when it has one"): one for a channel close or a shape
    /// followed (a verdict or one-owner rule's note, or the shape), none for a transaction of
    /// the ordinary kind (§3.3), not compared for a Tx0 (the text gives it no shape or verdict).
    fn ordinary_note(&self, tx: &UtxoTx, kind: Kind) -> Option<&'static str> {
        if rules::channel_close(tx, self.m) {
            return Some(NOTE);
        }
        match kind {
            Kind::Shape(_) => Some(NOTE),
            Kind::Ordinary => self.own_noted.contains(&tx.txid).then_some(NOTE),
            Kind::Tx0(_) | Kind::Mined | Kind::CoinJoin(_) => Some(NOTE_ANY),
        }
    }

    /// Step 11.
    fn fwd_ordinary(&mut self, c: Coin, at: &At, tx: &UtxoTx, kind: Kind) {
        let s = tx.txid.clone();
        let high_tx0 = match kind {
            Kind::Tx0(t) if t.high => Some(t),
            _ => None,
        };
        let note = self.ordinary_note(tx, kind);
        let close = rules::channel_close(tx, self.m);
        if close {
            self.hit("channel close (forward)");
        }
        let all_clean = tx
            .inputs
            .iter()
            .all(|i| self.clean_coin(i.prev_txid.as_deref(), i.prev_vout));
        let mixed = c.mixed.clone().or_else(|| {
            if close || !all_clean {
                self.hit("mixed in an ordinary transaction (forward)");
                Some(s.clone())
            } else {
                None
            }
        });
        if mixed.is_none() {
            self.clean_through.insert(s.clone());
        }
        let change = self.change_used(tx);
        let peel = rules::peel_step_of(tx, change.map(|g| g.0), self.m);
        if let Some((_, level)) = change {
            self.hit(if level == Confidence::High {
                "change guess High"
            } else {
                "change guess Medium"
            });
        }
        if let Some(g) = rules::change_guess(tx, self.m) {
            if g.1 == Confidence::Low {
                self.hit("change guess Low (unused)");
                // Two signals that agree are at least Medium: two or more at Low conflict.
                if g.2.len() >= 2 {
                    self.hit("change signals in conflict");
                }
            }
            for sig in &g.2 {
                self.hit(match sig {
                    rules::Signal::Reuse => "change signal address reuse",
                    rules::Signal::Script => "change signal script type",
                    rules::Signal::Round => "change signal round payment",
                    rules::Signal::Optimal => "change signal optimal change",
                });
            }
        }
        if peel.is_some() {
            self.hit("peel step (forward)");
            self.peel_steps += 1;
        }
        let parts: Vec<&ct_core::TxOutput> = rules::spendable(tx);
        let weights: Vec<u64> = parts.iter().map(|o| o.value).collect();
        let incs = self.share(&s, &weights, tx.total_in(), c.amount);
        let mut bounds = self.bound(&s, &weights, tx.total_in(), c.certain.min(c.amount));
        if close {
            // No lower bound past a channel close (§5).
            bounds.iter_mut().for_each(|b| *b = 0);
        }
        let hop = c.route.hops() + 1;
        let from = (at.address.clone(), c.key());
        let mut premix = 0u64;
        let mut premix_bound = 0u64;
        for ((o, inc), bnd) in parts.iter().zip(incs).zip(bounds) {
            if inc == 0 {
                continue;
            }
            if let Some(t) = high_tx0
                && o.value == t.premix
            {
                premix += inc;
                premix_bound += bnd;
                continue;
            }
            let pos = tx.outputs.iter().position(|x| x.index == o.index).unwrap();
            let on_chain = peel == Some(pos);
            let role = match change {
                Some((p, level)) if p == pos => FlowRole::Change {
                    confidence: level,
                    evidence: Vec::new(),
                },
                _ => FlowRole::Payment,
            };
            if on_chain {
                self.hit("peel change queued on the chain");
            }
            self.flow(
                &s,
                hop,
                from.clone(),
                (o.address.clone(), format!("{s}:{}", o.index)),
                mixed.clone(),
                inc,
                role,
                peel.is_some(),
                note,
            );
            let counted = c.route.counted + if on_chain { 0 } else { 1 };
            self.arrive_coin(Coin {
                txid: s.clone(),
                vout: o.index,
                amount: inc,
                route: c.route.then(&s, counted),
                mixed: mixed.clone(),
                peel: on_chain,
                certain: bnd.min(inc),
            });
        }
        if let Some(t) = high_tx0
            && premix > 0
        {
            self.hit("lead Tx0 (forward)");
            self.flow(
                &s,
                hop,
                from,
                (None, s.clone()),
                mixed.clone(),
                premix,
                FlowRole::Payment,
                false,
                Some(NOTE_ANY),
            );
            let mut path = c.route.path.clone();
            path.push(s.clone());
            self.lead(Part {
                kind: LeadKind::Endpoint,
                title: format!(
                    "Likely entering Whirlpool: {} premix outputs ({} BTC pool)",
                    t.n_premix,
                    rules::pool_btc(t.pool)
                ),
                category: Some(EntityCategory::Mixer),
                address: None,
                via: at.address.clone(),
                txid: s.clone(),
                vout: None,
                mixed,
                amount: premix,
                certain: premix_bound.min(premix),
                time: tx.block.as_ref().map(|b| b.time),
                path,
                claim: inference("coinjoin.whirlpool_tx0", Confidence::High),
            });
        }
    }

    // ---- backward ----

    fn arrive_branch(
        &mut self,
        txid: &str,
        out: Out,
        mut route: Route,
        mixed: Option<String>,
        peel: bool,
    ) {
        match self.routes.get(txid).cloned() {
            Some(r) if r.hops() <= route.hops() => {
                if r != route {
                    self.hit("part takes the remembered route");
                }
                route = r;
            }
            Some(_) => {
                self.hit("part brings a shorter route");
                self.routes.insert(txid.to_string(), route.clone());
            }
            None => {
                self.routes.insert(txid.to_string(), route.clone());
            }
        }
        if let Some(b) = self.bq.iter_mut().find(|b| b.txid == txid) {
            *self.cov.entry("part joins a queued branch").or_default() += 1;
            match b.outs.iter_mut().find(|o| o.vout == out.vout) {
                Some(o) => o.amount += out.amount,
                None => b.outs.push(out),
            }
            if b.mixed.is_none() && mixed.is_some() {
                b.mixed = mixed;
            }
            if route.hops() < b.route.hops() {
                b.route = route;
            }
            return;
        }
        self.bq.push(Branch {
            txid: txid.to_string(),
            outs: vec![out],
            route,
            mixed,
            peel,
        });
    }

    fn run_backward(&mut self) {
        loop {
            while !self.bq.is_empty() {
                let sum = |b: &Branch| b.outs.iter().map(|o| o.amount).sum::<u64>();
                let mut best = 0;
                for i in 1..self.bq.len() {
                    let (a, b) = (&self.bq[i], &self.bq[best]);
                    let (sa, sb) = (sum(a), sum(b));
                    if sa > sb || (sa == sb && a.txid < b.txid) {
                        best = i;
                    }
                }
                let b = self.bq.remove(best);
                self.bwd_branch(b);
            }
            if self.bheld.is_empty() {
                break;
            }
            let held = std::mem::take(&mut self.bheld);
            let mut again = false;
            for b in held {
                let r = self.routes.get(&b.txid).cloned();
                match r {
                    Some(r) if r.hops() < b.route.hops() && !self.at_limit(r.counted) => {
                        self.hit("held part queued again by a shorter route");
                        self.hit("held part queued again (backward)");
                        again = true;
                        for o in b.outs {
                            self.arrive_branch(&b.txid, o, r.clone(), b.mixed.clone(), b.peel);
                        }
                    }
                    _ => {
                        for o in &b.outs {
                            let at = self.out_at(&b, o, None);
                            self.unexplored(&at, o.amount, StopReason::HopLimit);
                        }
                    }
                }
            }
            if !again {
                break;
            }
        }
    }

    /// A lead at a branch's traced output.
    fn out_at(&self, b: &Branch, o: &Out, time: Option<u64>) -> At {
        At {
            address: o.address.clone(),
            via: o.address.clone(),
            txid: b.txid.clone(),
            vout: o.vout,
            mixed: b.mixed.clone(),
            time,
            path: b.route.path.clone(),
            sure: None,
        }
    }

    fn bwd_branch(&mut self, b: Branch) {
        let sum: u64 = b.outs.iter().map(|o| o.amount).sum();
        // 1. Small.
        if self.small_amount(sum) {
            self.hit("small branch (backward)");
            for o in &b.outs {
                self.below += o.amount;
                self.small.push(SmallBranch {
                    txid: b.txid.clone(),
                    vout: o.vout,
                    address: o.address.clone(),
                    amount: o.amount,
                    hop: b.route.hops() as u32,
                    mixed_in: b.mixed.clone(),
                });
            }
            return;
        }
        // 2. Hop limit.
        if self.at_limit(b.route.counted) {
            self.hit("held at the hop limit");
            self.bheld.push(b);
            return;
        }
        // 3. Fetch.
        if !self.fetched.contains_key(&b.txid) {
            let chain = b.peel && self.chain_left();
            if !chain && self.budget_used() >= self.max_txs {
                self.hit("fetch without the budget");
                for o in &b.outs {
                    let at = self.out_at(&b, o, None);
                    self.unexplored(&at, o.amount, StopReason::Budget);
                }
                return;
            }
            if b.peel && !chain {
                self.hit("peel chain past its allowance");
            }
            if self.sampled.contains_key(&b.txid) {
                self.hit("sampled transaction fetched again");
            }
            if let Err(e) = self.fetch(&b.txid, chain) {
                self.hit("fetch failed");
                for o in &b.outs {
                    let at = self.out_at(&b, o, None);
                    self.unexplored(&at, o.amount, StopReason::Error(e.clone()));
                }
                return;
            }
        } else if b.route.hops() > 0 {
            self.hit("branch transaction already fetched");
        }
        let tx = self.fetched[&b.txid].clone();
        let time = tx.block.as_ref().map(|t| t.time);
        // 4. Inconsistent.
        if !tx.is_coinbase() && tx.total_out() > tx.total_in() {
            self.hit("inconsistent transaction");
            for o in &b.outs {
                let at = self.out_at(&b, o, None);
                self.unexplored(
                    &at,
                    o.amount,
                    StopReason::Error(format!(
                        "transaction {} pays out more than its inputs: inconsistent data",
                        b.txid
                    )),
                );
            }
            return;
        }
        self.boundaries(&tx);
        let kind = rules::kind(&tx, self.m);
        match kind {
            // 5. Newly mined.
            Kind::Mined => {
                self.hit("lead newly mined");
                let height = tx.block.as_ref().map(|b| b.height).unwrap_or(0);
                for o in &b.outs {
                    let at = self.out_at(&b, o, time);
                    self.at_lead(
                        &at,
                        o.amount,
                        LeadKind::Mined,
                        format!("Newly mined coins (block {height})"),
                        None,
                        Claim::Fact,
                    );
                }
            }
            // 6. CoinJoin.
            Kind::CoinJoin(cj) => self.bwd_coinjoin(b, &tx, cj),
            Kind::Shape(sh) => {
                let start_spend = b.route.hops() == 0 && matches!(sh, Shape::Consolidation { .. });
                if !self.bwd_service(&b, &tx, sh) && (start_spend || !self.bwd_own_wallet(&b, &tx))
                {
                    self.bwd_ordinary(b, &tx, kind);
                }
            }
            Kind::Tx0(t) => {
                self.hit(if t.high {
                    "Tx0 High (backward, ordinary)"
                } else {
                    "Tx0 Medium (backward, ordinary)"
                });
                self.bwd_ordinary(b, &tx, kind);
            }
            Kind::Ordinary => {
                if !self.bwd_own_wallet(&b, &tx) {
                    self.bwd_ordinary(b, &tx, kind);
                }
            }
        }
    }

    /// Backward step 7, §3.3b. `true`: the branch ended here.
    fn bwd_own_wallet(&mut self, b: &Branch, tx: &UtxoTx) -> bool {
        let mut ins = tx.inputs.iter().filter_map(|i| i.address.as_ref());
        if ins.any(|a| self.start_addrs.contains(a)) {
            return false;
        }
        let (level, label) = match self.own_wallet(tx) {
            Ok(None) => return false,
            Ok(Some(v)) => v,
            Err(e) => {
                for o in &b.outs {
                    let at = self.out_at(b, o, None);
                    self.unexplored(&at, o.amount, StopReason::Error(e.clone()));
                }
                return true;
            }
        };
        self.hit("lead own wallet (backward)");
        if label.is_some() {
            self.hit("lead own wallet named (backward)");
        }
        let end = self.own_end(level, label);
        self.bwd_whole(b, tx, end);
        true
    }

    /// The branch came out of a transaction as a whole: an edge to each traced output, and
    /// one lead at the transaction.
    fn bwd_whole(
        &mut self,
        b: &Branch,
        tx: &UtxoTx,
        (title, category, claim): (String, EntityCategory, Claim),
    ) {
        let s = tx.txid.clone();
        for o in &b.outs {
            if let Some(v) = o.vout {
                self.flow(
                    &s,
                    b.route.hops(),
                    (None, s.clone()),
                    (o.address.clone(), format!("{s}:{v}")),
                    b.mixed.clone(),
                    o.amount,
                    FlowRole::Source,
                    false,
                    Some(NOTE_ANY),
                );
            }
        }
        let outs: Vec<&Out> = b.outs.iter().collect();
        self.lead(Part {
            kind: LeadKind::Endpoint,
            title,
            category: Some(category),
            address: None,
            via: Self::largest_address(&outs),
            txid: s,
            vout: None,
            mixed: b.mixed.clone(),
            amount: b.outs.iter().map(|o| o.amount).sum(),
            certain: if b.mixed.is_none() {
                b.outs.iter().map(|o| o.amount).sum()
            } else {
                0
            },
            time: tx.block.as_ref().map(|t| t.time),
            path: b.route.path.clone(),
            claim,
        });
    }

    /// An input's address as its share is passed back (§2 backward step 8). `true`: the share
    /// ended there.
    fn bwd_input(&mut self, inp: &ct_core::TxInput, share: u64, at: &At) -> bool {
        let Some(a) = &inp.address else {
            return false;
        };
        if self.start_addrs.contains(a) {
            self.hit("start address passed back unchecked");
            return false;
        }
        if !self.small_amount(share) {
            match self.check(a) {
                k @ (Check::Busy(_) | Check::Deposit(_) | Check::Vault(_) | Check::Label(_)) => {
                    self.end_lead(at, share, k);
                    true
                }
                Check::Failed(e) => {
                    self.unexplored(at, share, StopReason::Error(e));
                    true
                }
                Check::Plain => false,
            }
        } else if let Some(k) = self.known_endpoint(a) {
            self.hit("small share to a known endpoint");
            self.end_lead(at, share, k);
            true
        } else {
            false
        }
    }

    fn input_at(
        &self,
        b: &Branch,
        inp: &ct_core::TxInput,
        mixed: Option<String>,
        time: Option<u64>,
    ) -> At {
        let prev = inp.prev_txid.clone().unwrap_or_default();
        At {
            address: inp.address.clone(),
            via: inp.address.clone(),
            txid: prev.clone(),
            vout: Some(inp.prev_vout),
            mixed,
            time,
            path: b.route.then(&prev, 0).path,
            sure: None,
        }
    }

    /// The address of the largest of `outs` (of equal ones the last).
    fn largest_address(outs: &[&Out]) -> Option<Address> {
        let mut best: Option<&Out> = None;
        for o in outs {
            if best.is_none_or(|b| o.amount >= b.amount) {
                best = Some(o);
            }
        }
        best.and_then(|o| o.address.clone())
    }

    /// Step 6.
    fn bwd_coinjoin(&mut self, b: Branch, tx: &UtxoTx, cj: rules::Cj) {
        self.hit(match (cj.kind, cj.level) {
            (rules::CjKind::Whirlpool, _) => "CoinJoin Whirlpool",
            (rules::CjKind::WabiSabi, _) => "CoinJoin WabiSabi",
            (rules::CjKind::Chip, _) => "CoinJoin chip split",
            (rules::CjKind::Generic, Confidence::High) => "CoinJoin generic High",
            (rules::CjKind::Generic, _) => "CoinJoin generic Medium",
        });
        let s = tx.txid.clone();
        let time = tx.block.as_ref().map(|t| t.time);
        let hop = b.route.hops();
        let pairs = rules::coinjoin_change(tx, &cj, self.m);
        let mut others: Vec<&Out> = Vec::new();
        for o in &b.outs {
            let input = o.vout.and_then(|v| {
                let pos = tx.outputs.iter().position(|x| x.index == v)?;
                pairs.iter().position(|p| *p == Some(pos))
            });
            let Some(i) = input else {
                others.push(o);
                continue;
            };
            self.hit("CoinJoin change matched (backward)");
            let inp = tx.inputs[i].clone();
            let prev = inp.prev_txid.clone().unwrap_or_default();
            let mixed = b.mixed.clone().or_else(|| Some(s.clone()));
            self.flow(
                &s,
                hop,
                (inp.address.clone(), format!("{prev}:{}", inp.prev_vout)),
                (o.address.clone(), format!("{s}:{}", o.vout.unwrap())),
                mixed.clone(),
                o.amount,
                FlowRole::Source,
                false,
                Some(NOTE_ANY),
            );
            let at = self.input_at(&b, &inp, mixed.clone(), time);
            if self.bwd_input(&inp, o.amount, &at) {
                continue;
            }
            self.arrive_branch(
                &prev,
                Out {
                    vout: Some(inp.prev_vout),
                    address: inp.address.clone(),
                    amount: o.amount,
                },
                b.route.then(&prev, b.route.counted + 1),
                mixed,
                false,
            );
        }
        let rest: u64 = others.iter().map(|o| o.amount).sum();
        if rest > 0 {
            for o in &others {
                if let Some(v) = o.vout {
                    self.flow(
                        &s,
                        hop,
                        (None, s.clone()),
                        (o.address.clone(), format!("{s}:{v}")),
                        b.mixed.clone(),
                        o.amount,
                        FlowRole::Source,
                        false,
                        Some(NOTE_ANY),
                    );
                }
            }
            self.hit("lead CoinJoin (backward)");
            if others.iter().any(|o| o.vout.is_none()) {
                self.hit("backward CoinJoin at a whole-transaction seed");
            }
            let title = self.coinjoin_title("Likely came out of", tx, cj);
            self.lead(Part {
                kind: LeadKind::Endpoint,
                title,
                category: Some(EntityCategory::Mixer),
                address: None,
                via: Self::largest_address(&others),
                txid: s.clone(),
                vout: None,
                mixed: b.mixed.clone(),
                amount: rest,
                certain: if b.mixed.is_none() { rest } else { 0 },
                time,
                path: b.route.path.clone(),
                claim: inference("coinjoin", cj.level),
            });
        }
    }

    /// A CoinJoin lead's title; with the name of a labelled mixer in it (DISAGREEMENTS.md, "Labels").
    fn coinjoin_title(&mut self, how: &str, tx: &UtxoTx, cj: rules::Cj) -> String {
        let kind = cj.kind.name();
        match label_rules::mixer(tx, self.labels, self.stop, self.m) {
            Some(l) => {
                let name = l.entity.clone();
                self.hit("CoinJoin named by a mixer's label");
                format!("{how} {name}: {kind}")
            }
            None => format!("{how} {kind}"),
        }
    }

    /// Mining pool payout (§3.3): `Some(level)` when it is one.
    fn mining_payout(&mut self, tx: &UtxoTx) -> Option<Confidence> {
        let samples = rules::samples(tx);
        for s in &samples {
            match self.sample(s) {
                Ok(t) if t.is_coinbase() => {}
                Ok(_) => {
                    self.hit("mining sample not newly mined");
                    return None;
                }
                Err(_) => {
                    self.hit("mining sample unreadable");
                    return None;
                }
            }
        }
        if !(samples.len() >= 2 || samples.len() == tx.inputs.len()) {
            self.hit("mining samples too few");
            return None;
        }
        let covered: u128 = tx
            .inputs
            .iter()
            .filter(|i| i.prev_txid.as_ref().is_some_and(|p| samples.contains(p)))
            .map(|i| i.value as u128)
            .sum();
        let pct = covered * 100 / tx.total_in().max(1) as u128;
        if (pct > 50) != (pct >= 50) {
            self.hit("mining payout: exactly 50% decided");
        }
        let high = if self.m.mining_gt {
            pct > 50
        } else {
            pct >= 50
        };
        Some(if high {
            self.hit("mining payout High");
            Confidence::High
        } else {
            self.hit("mining payout Medium");
            Confidence::Medium
        })
    }

    /// Step 7. `true`: the branch ended here.
    fn bwd_service(&mut self, b: &Branch, tx: &UtxoTx, sh: Shape) -> bool {
        let mut level = sh.level();
        if self.m.label_person_back {
            level = self.raised(tx, sh, level);
        }
        if level < self.stop {
            self.hit("shape below the stop level followed");
            return false;
        }
        if self.holders_own(tx) {
            return false;
        }
        let at_start = b.route.hops() == 0;
        if let Shape::Consolidation { .. } = sh {
            let (holds, fail) = self.one_owner(tx);
            if at_start {
                self.hit("shape at the start followed");
                if fail.is_some() {
                    self.hit("start input check failed (backward)");
                    self.start_failed += 1;
                }
                return false;
            }
            if let Some(f) = fail {
                self.hit("sample failure stops the branch");
                let (stop, _) = match f {
                    Fail::Budget => (StopReason::Budget, ()),
                    Fail::Error(e) => (StopReason::Error(e), ()),
                };
                for o in &b.outs {
                    let at = self.out_at(b, o, None);
                    self.unexplored(&at, o.amount, stop.clone());
                }
                return true;
            }
            if holds {
                return false;
            }
        } else if at_start {
            self.hit("batch payout at the start stops");
        }
        let mining = match sh {
            Shape::Batch { .. } => self.mining_payout(tx),
            _ => None,
        };
        let end = match mining {
            Some(level) => (
                self.mining_title(tx, level),
                EntityCategory::MiningPool,
                inference("service.mining_payout", level),
            ),
            None => {
                self.hit(match sh {
                    Shape::Batch { .. } => "lead batch payout (backward)",
                    Shape::Consolidation { recipients, .. } if recipients > 2 => {
                        "lead service spend (backward)"
                    }
                    _ => "lead consolidation (backward)",
                });
                let sweep = matches!(sh, Shape::Consolidation { .. });
                let service = self.service(tx, sweep, level);
                self.shape_end(service, &format!("funds sent in a {}", sh.describe()))
            }
        };
        self.bwd_whole(b, tx, end);
        true
    }

    /// §3.3: "Likely mining pool payout: newly mined coins", named by a label on an input
    /// (DISAGREEMENTS.md D13).
    fn mining_title(&mut self, tx: &UtxoTx, level: Confidence) -> String {
        let named = self.service(tx, false, level).name;
        if named.is_some() {
            self.hit("mining pool payout from a labelled address");
        }
        let whose = named
            .filter(|_| !self.m.label_mining_plain)
            .map(|(l, _)| format!(" ({})", label_rules::shown(&l)))
            .unwrap_or_default();
        format!("Likely mining pool payout{whose}: newly mined coins")
    }

    /// Step 8.
    fn bwd_ordinary(&mut self, b: Branch, tx: &UtxoTx, kind: Kind) {
        let s = tx.txid.clone();
        let time = tx.block.as_ref().map(|t| t.time);
        let hop = b.route.hops();
        let note = self.ordinary_note(tx, kind);
        let close = rules::channel_close(tx, self.m);
        if close {
            self.hit("channel close (backward)");
        }
        let whole = b.outs.iter().any(|o| o.vout.is_none());
        let all_traced = whole
            || rules::spendable(tx)
                .iter()
                .filter(|o| o.value > 0)
                .all(|o| b.outs.iter().any(|t| t.vout == Some(o.index)));
        let mixed = b.mixed.clone().or_else(|| {
            if close || !all_traced {
                self.hit("mixed in an ordinary transaction (backward)");
                Some(s.clone())
            } else {
                None
            }
        });
        let change = self.change_used(tx).map(|g| g.0);
        let peel_back = !whole
            && rules::peel_step_of(tx, change, self.m).is_some_and(|c| {
                let v = tx.outputs[c].index;
                b.outs.iter().all(|o| o.vout == Some(v))
            });
        if peel_back {
            self.hit("back along a peel chain");
            self.peel_steps += 1;
        }
        let weights: Vec<u64> = tx.inputs.iter().map(|i| i.value).collect();
        let mut shares = vec![0u64; tx.inputs.len()];
        for o in &b.outs {
            let incs = self.share(&s, &weights, tx.total_in(), o.amount);
            let to = match o.vout {
                Some(v) => (o.address.clone(), format!("{s}:{v}")),
                None => (None, s.clone()),
            };
            for (i, inc) in incs.into_iter().enumerate() {
                if inc == 0 {
                    continue;
                }
                shares[i] += inc;
                let inp = &tx.inputs[i];
                self.flow(
                    &s,
                    hop,
                    (
                        inp.address.clone(),
                        format!(
                            "{}:{}",
                            inp.prev_txid.clone().unwrap_or_default(),
                            inp.prev_vout
                        ),
                    ),
                    to.clone(),
                    mixed.clone(),
                    inc,
                    FlowRole::Source,
                    peel_back,
                    note,
                );
            }
        }
        for (i, share) in shares.into_iter().enumerate() {
            if share == 0 {
                continue;
            }
            let inp = tx.inputs[i].clone();
            let at = self.input_at(&b, &inp, mixed.clone(), time);
            if self.bwd_input(&inp, share, &at) {
                continue;
            }
            let Some(prev) = inp.prev_txid.clone() else {
                continue;
            };
            let counted = b.route.counted + if peel_back { 0 } else { 1 };
            self.arrive_branch(
                &prev,
                Out {
                    vout: Some(inp.prev_vout),
                    address: inp.address.clone(),
                    amount: share,
                },
                b.route.then(&prev, counted),
                mixed.clone(),
                peel_back,
            );
        }
    }
}

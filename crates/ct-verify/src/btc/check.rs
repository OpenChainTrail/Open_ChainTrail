//! Checking a recorded Bitcoin trace's data against the chain (ADR-0015).
//!
//! - **Transactions** are proved: the raw transaction hashes to its txid, so its content is
//!   the chain's; each input's previous output is read from its own hash-checked transaction;
//!   the Merkle proof leads to the root of a block header whose hash meets its proof-of-work
//!   target; and every source names that block at that height.
//! - **Spends** are proved where the spending transaction was read (its input names the
//!   output), and otherwise confirmed by every source agreeing. "Unspent" can only be agreed:
//!   an output spent since the trace's tip is a note, one spent before it a mismatch.
//! - **History pages**: each row's own bytes and block are proved like any transaction's. What
//!   its inputs held is confirmed by every source's list of the address saying the same amount
//!   and script, instead of by reading each transaction they spend from: a sweep of an exchange
//!   has hundreds, and a page 25 rows (ADR-0160). Where a list does not say it, it is proved.
//! - **Address counts** only grow: recorded counts above what every source reports now are a
//!   mismatch.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ct_core::{BlockRef, OutputSpend, ScriptType, TxHabits, UtxoTx};
use ct_trace::testing::Recording;

use super::header::{self, Header};
use super::keys;
use super::plan::{self, Fact, Planned};
use super::raw::{self, RawTx};
use super::script::{self, Kind};
use super::share::{Answer, Ask, Shared};
use super::signatures;
use super::source::{Counts, PageInput, PageRow, ProofSource, Spend};
use crate::answer::AnswerFacts;
use crate::report::{Finding, Progress, Severity, Tally, Verification};
use crate::second_try::{self, Failures};
use ct_trace::CheckStep;

/// A spend in a block this close before the tip the trace began at may be in an answer the app
/// reused (answers are reused for up to 10 minutes), or, in a recording that kept only the
/// tip it ended at, may have happened while the trace ran: neither confirmed nor
/// contradicted.
pub const TIP_MARGIN_BLOCKS: u64 = 3;

/// What is known of the chain tip around the trace.
#[derive(Clone, Copy)]
struct Tips {
    /// Recorded by the trace as it ended.
    exact: Option<u64>,
    /// Read before the trace's first request (ADR-0088; recordings made before have none):
    /// every answer the trace read was given after it, but answers the app reused.
    start: Option<u64>,
    /// The highest block its data reads: the tip was at least this.
    floor: Option<u64>,
}

/// When a change the chain shows now (a spend, a confirmation) happened, against what the
/// trace read.
enum When {
    /// Before the trace read it: the trace's data should show it.
    Before(String),
    /// Too close to tell.
    Near(String),
    /// After the trace began reading (or since it ended): not a wrong fact.
    After(String),
    /// Nothing says when the trace read it.
    Unknown,
}

impl Tips {
    fn when(&self, h: u64) -> When {
        let m = TIP_MARGIN_BLOCKS;
        match (self.start, self.exact, self.floor) {
            (Some(s), _, _) if h + m <= s => When::Before(format!(
                "before the trace began (the chain was at block {s})"
            )),
            (Some(s), _, _) if h <= s => When::Near(format!(
                "within {m} blocks before the trace began (block {s}): an answer the app reused (up to 10 minutes old) may be older than that block"
            )),
            (Some(s), _, _) => When::After(format!(
                "after the trace began (the chain was at block {s}): it may have happened after the trace read it, so it is not a wrong fact"
            )),
            (None, Some(tip), _) if h + m <= tip => When::Before(format!("before its tip {tip}")),
            (None, Some(tip), _) if h <= tip => When::Near(format!(
                "within {m} blocks of the trace's tip {tip}: it may have happened while the trace ran"
            )),
            (None, Some(_), _) => When::After("since".into()),
            // No tip recorded: the highest block in the recording is a lower bound of it.
            (None, None, Some(f)) if h + m <= f => {
                When::Before(format!("before blocks the same trace read (up to {f})"))
            }
            (None, None, _) => When::Unknown,
        }
    }
}

enum Outcome {
    Proved,
    Agreed,
    Wrong(String),
    Unchecked(String),
}

/// How far a check is, told as each request is answered: a fact's work is known before it is
/// checked (`plan.rs`), and moves request by request within it, never past it.
struct Meter<'p> {
    tell: &'p mut (dyn FnMut(Progress) + Send),
    done: usize,
    total: usize,
    step: CheckStep,
    work_done: u64,
    work_total: u64,
    /// The work done once the fact checked now is done.
    until: u64,
}

impl Meter<'_> {
    fn report(&mut self) {
        (self.tell)(Progress {
            done: self.done,
            total: self.total,
            step: self.step,
            work_done: self.work_done,
            work_total: self.work_total,
        });
    }

    fn begin(&mut self, fact: &Planned<'_>) {
        self.step = fact.fact.step();
        self.until = self.work_done + fact.work;
    }

    /// A request was answered. One the plan did not foresee (a second source asked where the
    /// first failed) moves nothing.
    fn answered(&mut self) {
        if self.work_done < self.until {
            self.work_done += 1;
            self.report();
        }
    }

    /// A page was read of a list whose length only reading it tells: one past the plan is more
    /// work, done.
    fn page_read(&mut self) {
        if self.work_done >= self.until {
            self.work_total += 1;
            self.until += 1;
        }
        self.answered();
    }

    /// The fact is done, whatever it took; `counted` where its outcome stands.
    fn end(&mut self, counted: bool) {
        self.work_done = self.until;
        self.done += usize::from(counted);
        self.report();
    }
}

/// An answer of another kind than the question asked for: no source can give one.
const OTHER_KIND: &str = "an answer to another question";

/// The sources' block at a height, or why there is none and whether a source may still name it
/// later (it refused for the moment, or gave no answer).
type AtHeight = Result<String, (String, bool)>;

struct Verifier<'a> {
    sources: &'a [&'a dyn ProofSource],
    failures: &'a Failures,
    /// Asks the same sources ahead, side by side.
    share: Shared<'a>,
    raw: HashMap<String, Arc<RawTx>>,
    headers: HashMap<String, Header>,
    at_height: HashMap<u64, AtHeight>,
    /// What each source's list of an address says a transaction's inputs held, by its id: one
    /// entry per source that listed it.
    listed: HashMap<String, HashMap<String, Vec<PageInput>>>,
    findings: Vec<Finding>,
    meter: Meter<'a>,
}

impl Verifier<'_> {
    fn note(&mut self, severity: Severity, subject: impl Into<String>, detail: impl Into<String>) {
        self.findings.push(Finding {
            severity,
            subject: subject.into(),
            detail: detail.into(),
        });
    }

    /// One source's own answer.
    async fn ask(&mut self, at: usize, ask: &Ask) -> ct_providers::Result<Answer> {
        let answer = self.share.of(at, ask).await;
        self.meter.answered();
        self.failures.see(answer)
    }

    /// A proof, from the first source whose answer `read` finds right: whichever served it
    /// first, then each of the others.
    async fn proof<T>(
        &mut self,
        ask: Ask,
        read: impl Fn(&str, Answer) -> Result<T, String>,
    ) -> Result<T, String> {
        let (first, answer) = self.share.any(&ask).await;
        self.meter.answered();
        let mut answer = Some(self.failures.see(answer));
        let others = (0..self.sources.len()).filter(|at| *at != first);
        let mut why = Vec::new();
        for at in std::iter::once(first).chain(others) {
            let answer = match answer.take() {
                Some(a) => a,
                None => self.ask(at, &ask).await,
            };
            match answer {
                Ok(a) => match read(self.sources[at].name(), a) {
                    Ok(t) => return Ok(t),
                    Err(e) => why.push(e),
                },
                Err(e) => why.push(e.to_string()),
            }
        }
        Err(why.join("; "))
    }

    /// A transaction's bytes, from the first source whose bytes hash to its txid.
    async fn raw(&mut self, txid: &str) -> Result<Arc<RawTx>, String> {
        if let Some(t) = self.raw.get(txid) {
            return Ok(t.clone());
        }
        let read = |name: &str, a: Answer| match a {
            Answer::Bytes(b) => match raw::parse(&b) {
                Ok(t) if t.txid == txid => Ok(Arc::new(t)),
                Ok(t) => Err(format!(
                    "{name} served a transaction that hashes to {}",
                    t.txid
                )),
                Err(e) => Err(format!("{name}: {e}")),
            },
            _ => Err(format!("{name}: {OTHER_KIND}")),
        };
        let t = self.proof(Ask::Raw(txid.into()), read).await?;
        self.raw.insert(txid.to_string(), t.clone());
        Ok(t)
    }

    /// A block header that meets its proof-of-work target and hashes to `hash`.
    async fn header(&mut self, hash: &str) -> Result<Header, String> {
        if let Some(h) = self.headers.get(hash) {
            return Ok(h.clone());
        }
        let read = |name: &str, a: Answer| match a {
            Answer::Bytes(b) => match header::parse(&b) {
                Ok(h) if h.hash == hash => Ok(h),
                Ok(h) => Err(format!("{name} served header {}", h.hash)),
                Err(e) => Err(format!("{name}: {e}")),
            },
            _ => Err(format!("{name}: {OTHER_KIND}")),
        };
        let h = self.proof(Ask::Header(hash.into()), read).await?;
        self.headers.insert(hash.to_string(), h.clone());
        Ok(h)
    }

    /// The block at `height` that every source names.
    async fn block_at(&mut self, height: u64) -> Result<String, String> {
        if let Some(r) = self.at_height.get(&height) {
            return r.clone().map_err(|(why, passing)| {
                if passing {
                    self.failures.add();
                }
                why
            });
        }
        let mut answers: Vec<(String, String)> = Vec::new();
        let mut result: AtHeight = Ok(String::new());
        for (at, s) in self.sources.iter().enumerate() {
            match self.ask(at, &Ask::BlockAt(height)).await {
                Ok(Answer::Hash(h)) => answers.push((s.name().to_string(), h)),
                Ok(_) => {
                    result = Err((format!("{}: {OTHER_KIND}", s.name()), false));
                    break;
                }
                Err(e) => {
                    result = Err((format!("block at height {height}: {e}"), e.is_transient()));
                    break;
                }
            }
        }
        if result.is_ok() {
            result = if answers.windows(2).all(|w| w[0].1 == w[1].1) && !answers.is_empty() {
                Ok(answers[0].1.clone())
            } else {
                Err((
                    format!(
                        "the sources name different blocks at height {height}: {}",
                        answers
                            .iter()
                            .map(|(n, h)| format!("{n} {h}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    false,
                ))
            };
        }
        self.at_height.insert(height, result.clone());
        result.map_err(|(why, _)| why)
    }

    /// Prove that `txid` is in block `b` of the best chain.
    async fn in_block(&mut self, txid: &str, b: &BlockRef) -> Outcome {
        let hdr = match self.header(&b.hash).await {
            Ok(h) => h,
            Err(e) => return Outcome::Unchecked(format!("block header {}: {e}", b.hash)),
        };
        if hdr.time as u64 != b.time {
            return Outcome::Wrong(format!(
                "block {} has time {} in its header, {} in the trace's data",
                b.hash, hdr.time, b.time
            ));
        }
        let read = |name: &str, a: Answer| match a {
            Answer::Merkle(p) if p.block_height != b.height => Err(format!(
                "{name}'s Merkle proof is for height {}",
                p.block_height
            )),
            Answer::Merkle(p) => match header::merkle_root(txid, &p.merkle, p.pos) {
                Ok(root) if root == hdr.merkle_root => Ok(()),
                Ok(_) => Err(format!(
                    "{name}'s Merkle proof does not lead to the root of block {}",
                    b.hash
                )),
                Err(e) => Err(format!("{name}: {e}")),
            },
            _ => Err(format!("{name}: {OTHER_KIND}")),
        };
        if let Err(why) = self.proof(Ask::Merkle(txid.into()), read).await {
            // Where the sources place it now: elsewhere on every source is a mismatch.
            let mut places = Vec::new();
            for s in self.sources {
                if let Ok(at) = self.share.during(s.tx_block(txid)).await {
                    places.push((s.name().to_string(), at));
                }
            }
            if places.len() == self.sources.len()
                && places.iter().all(|(_, at)| {
                    at.as_ref()
                        .is_none_or(|(h, hash)| *h != b.height || *hash != b.hash)
                })
            {
                return Outcome::Wrong(format!(
                    "not in block {} (height {}): {}",
                    b.hash,
                    b.height,
                    places
                        .iter()
                        .map(|(n, at)| match at {
                            Some((h, hash)) =>
                                format!("{n} places it in block {hash} (height {h})"),
                            None => format!("{n} has it unconfirmed"),
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
            return Outcome::Unchecked(why);
        }
        match self.block_at(b.height).await {
            Ok(h) if h == b.hash => Outcome::Proved,
            Ok(h) => Outcome::Wrong(format!(
                "block {} is not in the best chain: height {} is block {h} on every source",
                b.hash, b.height
            )),
            Err(e) => Outcome::Unchecked(e),
        }
    }

    /// What the inputs of `txid` held, where two sources or more list it at an address and all
    /// say the same.
    fn listed_inputs(&self, txid: &str) -> Option<Vec<PageInput>> {
        let by = self.listed.get(txid)?;
        let first = by.values().next()?;
        let all = self.sources.len() > 1 && self.sources.iter().all(|s| by.contains_key(s.name()));
        (all && !first.is_empty() && by.values().all(|x| x == first)).then(|| first.clone())
    }

    /// Compare a transaction as the trace used it with its proved bytes. `listed`: what its inputs
    /// held as every source states it, used where the transaction an input spends from was not
    /// read already.
    async fn compare(
        &mut self,
        t: &UtxoTx,
        r: &RawTx,
        listed: Option<&[PageInput]>,
    ) -> (Vec<String>, Vec<String>) {
        let mut wrong = Vec::new();
        let mut unchecked = Vec::new();
        if t.version != r.version {
            wrong.push(format!("version {} (chain: {})", t.version, r.version));
        }
        if t.locktime != r.locktime {
            wrong.push(format!("locktime {} (chain: {})", t.locktime, r.locktime));
        }
        if u64::from(t.vsize) != r.vsize() {
            wrong.push(format!("size {} vB (chain: {} vB)", t.vsize, r.vsize()));
        }
        if t.outputs.len() != r.outputs.len() {
            wrong.push(format!(
                "{} outputs (chain: {})",
                t.outputs.len(),
                r.outputs.len()
            ));
        }
        for (k, (o, ro)) in t.outputs.iter().zip(&r.outputs).enumerate() {
            if o.index as usize != k {
                wrong.push(format!("output {k} is numbered {}", o.index));
            }
            if o.value != ro.value {
                wrong.push(format!(
                    "output {k}: {} sats (chain: {})",
                    o.value, ro.value
                ));
            }
            if !o
                .script_pubkey
                .eq_ignore_ascii_case(&hex::encode(&ro.script))
            {
                wrong.push(format!("output {k}: a different script"));
            }
            check_script(
                &format!("output {k}"),
                Some(&o.script_type),
                o.address.as_ref().map(|a| a.as_str()),
                &ro.script,
                &mut wrong,
                &mut unchecked,
            );
        }
        if t.inputs.len() != r.inputs.len() {
            wrong.push(format!(
                "{} inputs (chain: {})",
                t.inputs.len(),
                r.inputs.len()
            ));
        }
        let mut total_in: Option<u64> = Some(0);
        for (k, (i, ri)) in t.inputs.iter().zip(&r.inputs).enumerate() {
            if i.is_coinbase != ri.is_coinbase() {
                wrong.push(format!(
                    "input {k}: coinbase {} (chain: {})",
                    i.is_coinbase,
                    ri.is_coinbase()
                ));
                continue;
            }
            if i.sequence != ri.sequence {
                wrong.push(format!(
                    "input {k}: sequence {} (chain: {})",
                    i.sequence, ri.sequence
                ));
            }
            if ri.is_coinbase() {
                if i.prev_txid.is_some() || i.value != 0 {
                    wrong.push(format!(
                        "input {k}: a coinbase input with a previous output"
                    ));
                }
                continue;
            }
            if i.prev_txid.as_deref() != Some(ri.prev_txid.as_str()) || i.prev_vout != ri.prev_vout
            {
                wrong.push(format!(
                    "input {k} spends {}:{} (chain: {}:{})",
                    i.prev_txid.as_deref().unwrap_or("-"),
                    i.prev_vout,
                    ri.prev_txid,
                    ri.prev_vout
                ));
                total_in = None;
                continue;
            }
            let po = match self.spent_output(k, ri, listed).await {
                Ok(Some(po)) => po,
                Ok(None) => {
                    wrong.push(format!(
                        "input {k}: {}:{} does not exist",
                        ri.prev_txid, ri.prev_vout
                    ));
                    total_in = None;
                    continue;
                }
                Err(e) => {
                    unchecked.push(format!("input {k}: its previous transaction: {e}"));
                    total_in = None;
                    continue;
                }
            };
            if i.value != po.value {
                wrong.push(format!("input {k}: {} sats (chain: {})", i.value, po.value));
            }
            total_in = total_in.map(|s| s.saturating_add(po.value));
            check_script(
                &format!("input {k}"),
                i.script_type.as_ref(),
                i.address.as_ref().map(|a| a.as_str()),
                &po.script,
                &mut wrong,
                &mut unchecked,
            );
            let taproot = script::classify(&po.script) == Kind::P2tr;
            wrong.extend(signatures::differences(k, i, ri, taproot));
            if let Some(asm) = &i.witness_script {
                match witness_script(&po.script, &ri.witness).map(script::asm) {
                    Some(Ok(chain)) if chain == *asm => {}
                    Some(Ok(_)) => wrong.push(format!("input {k}: a different witness script")),
                    Some(Err(e)) => unchecked.push(format!("input {k}: witness script: {e}")),
                    None => wrong.push(format!("input {k}: no witness script on chain")),
                }
                if keys::script_fits(&po.script, ri) == Some(false) {
                    unchecked.push(format!(
                        "input {k}: the witness script given is not the address's"
                    ));
                }
            }
            if let Some(claimed) = &i.keys {
                match keys::shown(&po.script, ri) {
                    Ok(chain) if chain == *claimed => {}
                    Ok(_) => wrong.push(format!("input {k}: other public keys")),
                    Err(e) => unchecked.push(format!("input {k}: {e}")),
                }
            }
        }
        let outputs = r.outputs.iter().map(|o| o.value);
        let total_out = outputs.fold(0, u64::saturating_add);
        if r.is_coinbase() {
            if t.fee != 0 {
                wrong.push(format!("fee {} on a coinbase transaction", t.fee));
            }
        } else if let Some(total_in) = total_in {
            match total_in.checked_sub(total_out) {
                Some(fee) if fee == t.fee => {}
                Some(fee) => wrong.push(format!("fee {} sats (chain: {fee})", t.fee)),
                None => wrong.push("pays out more than its inputs".into()),
            }
        }
        (wrong, unchecked)
    }

    /// The output input `k` spent, from its own hash-checked transaction, or where that was not
    /// read as `listed` states it. `None`: that transaction has no such output.
    async fn spent_output(
        &mut self,
        k: usize,
        ri: &raw::RawInput,
        listed: Option<&[PageInput]>,
    ) -> Result<Option<PageInput>, String> {
        if !self.raw.contains_key(&ri.prev_txid)
            && let Some(l) = listed.and_then(|l| l.get(k))
        {
            return Ok(Some(l.clone()));
        }
        let prev = self.raw(&ri.prev_txid).await?;
        Ok(prev.outputs.get(ri.prev_vout as usize).map(|o| PageInput {
            value: o.value,
            script: o.script.clone(),
        }))
    }

    /// A transaction proved; one compared with what the sources' lists say its inputs held
    /// (`listed`) is agreed.
    async fn check_tx(&mut self, t: &UtxoTx, tips: Tips, listed: bool) -> Outcome {
        let r = match self.raw(&t.txid).await {
            Ok(r) => r,
            Err(e) => return Outcome::Unchecked(format!("transaction not available: {e}")),
        };
        let said = listed.then(|| self.listed_inputs(&t.txid)).flatten();
        let said = said.filter(|s| {
            s.len() == r.inputs.len()
                && (r.inputs.iter()).any(|i| !self.raw.contains_key(&i.prev_txid))
        });
        let (wrong, unchecked) = self.compare(t, &r, said.as_deref()).await;
        if !wrong.is_empty() {
            return Outcome::Wrong(wrong.join("; "));
        }
        if !unchecked.is_empty() {
            return Outcome::Unchecked(unchecked.join("; "));
        }
        let placed = match &t.block {
            Some(b) => self.in_block(&t.txid, b).await,
            None => self.unconfirmed(&t.txid, tips).await,
        };
        match placed {
            Outcome::Proved if said.is_some() => Outcome::Agreed,
            other => other,
        }
    }

    /// How a transaction was put together, from its own bytes, and its block.
    async fn check_habits(&mut self, txid: &str, h: &TxHabits, tips: Tips) -> Outcome {
        let r = match self.raw(txid).await {
            Ok(r) => r,
            Err(e) => return Outcome::Unchecked(format!("transaction not available: {e}")),
        };
        let wrong = signatures::other_habits(h, &r);
        if !wrong.is_empty() {
            return Outcome::Wrong(wrong.join("; "));
        }
        match &h.block {
            Some(b) => self.in_block(txid, b).await,
            None => self.unconfirmed(txid, tips).await,
        }
    }

    /// A transaction the trace read unconfirmed: still so, or confirmed after its tip.
    async fn unconfirmed(&mut self, txid: &str, tips: Tips) -> Outcome {
        // "Agreed" is every source agreeing, so each one is asked.
        let mut answers: Vec<Option<(u64, String)>> = Vec::new();
        for s in self.sources {
            match self.share.during(s.tx_block(txid)).await {
                Ok(at) => answers.push(at),
                Err(e) => {
                    return Outcome::Unchecked(format!("its status could not be read: {e}"));
                }
            }
        }
        if answers.windows(2).any(|w| w[0] != w[1]) {
            return Outcome::Unchecked("the sources disagree on whether it is confirmed".into());
        }
        match answers.into_iter().next() {
            Some(Some((h, _))) => match tips.when(h) {
                When::Before(at) => Outcome::Wrong(format!(
                    "unconfirmed in the trace's data, but confirmed in block {h}, {at}"
                )),
                When::After(at) if tips.start.is_some() => {
                    self.note(
                        Severity::Note,
                        txid,
                        format!("unconfirmed when traced; confirmed in block {h}, {at}"),
                    );
                    Outcome::Agreed
                }
                // Confirmed near or after the tip: the trace read it before that.
                _ => {
                    self.note(
                        Severity::Note,
                        txid,
                        format!("unconfirmed when traced; confirmed since in block {h}"),
                    );
                    Outcome::Agreed
                }
            },
            Some(None) => Outcome::Agreed,
            None => Outcome::Unchecked("its status could not be read".into()),
        }
    }

    async fn check_spend(
        &mut self,
        txid: &str,
        vout: usize,
        claimed: &OutputSpend,
        now: &Spend,
        recorded: &BTreeMap<String, UtxoTx>,
        tips: Tips,
    ) -> Outcome {
        let trace_tip = tips.exact;
        match (claimed.spent, now.spent) {
            (true, true) => {
                if claimed.spending_txid != now.txid || claimed.spending_vin != now.vin {
                    let what = format!(
                        "spent by {}:{} in the trace's data, by {}:{} on chain",
                        claimed.spending_txid.as_deref().unwrap_or("?"),
                        claimed.spending_vin.map_or("?".into(), |v| v.to_string()),
                        now.txid.as_deref().unwrap_or("?"),
                        now.vin.map_or("?".into(), |v| v.to_string())
                    );
                    return if claimed.block.is_none() {
                        self.note(Severity::Note, format!("{txid}:{vout}"), format!("an unconfirmed spend was replaced: {what}"));
                        Outcome::Agreed
                    } else {
                        Outcome::Wrong(what)
                    };
                }
                if let Some(b) = &claimed.block
                    && now.block_height != Some(b.height)
                {
                    return Outcome::Wrong(format!(
                        "spent in block {} per the trace's data, {} on chain",
                        b.height,
                        now.block_height.map_or("unconfirmed".into(), |h| h.to_string())
                    ));
                }
                // Proved when the spending transaction was read: its input names this output.
                let spender = claimed.spending_txid.clone().unwrap_or_default();
                if recorded.contains_key(&spender)
                    && let (Ok(s), Some(vin)) = (self.raw(&spender).await, claimed.spending_vin)
                {
                    return match s.inputs.get(vin as usize) {
                        Some(i) if i.prev_txid == txid && i.prev_vout as usize == vout => Outcome::Proved,
                        _ => Outcome::Wrong(format!("{spender} input {vin} does not spend {txid}:{vout}")),
                    };
                }
                Outcome::Agreed
            }
            (true, false) if claimed.block.is_none() => {
                self.note(
                    Severity::Note,
                    format!("{txid}:{vout}"),
                    "an unconfirmed spend in the trace's data has since been dropped",
                );
                Outcome::Agreed
            }
            (true, false) => Outcome::Wrong("spent in the trace's data, unspent on chain".into()),
            (false, true) => match now.block_height.map(|h| (h, tips.when(h))) {
                Some((h, When::Before(at))) => Outcome::Wrong(format!(
                    "unspent in the trace's data, but spent in block {h}, {at}"
                )),
                Some((h, When::Near(at))) => {
                    Outcome::Unchecked(format!("spent in block {h}, {at}"))
                }
                Some((h, When::After(at))) => {
                    self.note(
                        Severity::Note,
                        format!("{txid}:{vout}"),
                        if tips.start.is_some() {
                            format!("unspent when traced; spent in block {h}, {at}")
                        } else {
                            format!("unspent when traced; spent since, in block {h}")
                        },
                    );
                    Outcome::Agreed
                }
                // Spent but not confirmed yet: after any tip the trace recorded.
                None if trace_tip.is_some() || tips.start.is_some() => {
                    self.note(
                        Severity::Note,
                        format!("{txid}:{vout}"),
                        "unspent when traced; spent since (not yet confirmed)",
                    );
                    Outcome::Agreed
                }
                Some((_, When::Unknown)) | None => Outcome::Unchecked(
                    "spent now, and the trace did not record its tip: whether it was spent then cannot be told".into(),
                ),
            },
            (false, false) => Outcome::Agreed,
        }
    }
}

/// A confirmed transaction as a history page's row.
fn row(t: &UtxoTx) -> Option<(&str, u64)> {
    Some((&t.txid, t.block.as_ref()?.height))
}

/// The script an input's witness runs: a P2WSH (or P2SH-wrapped) spend's last item; a taproot
/// script-path spend's tapscript, the item before the control block (BIP 341: an annex, a
/// last item starting 0x50 when there are two or more, comes off first). A taproot key-path
/// spend has none.
fn witness_script<'a>(prev_script: &[u8], witness: &'a [Vec<u8>]) -> Option<&'a [u8]> {
    if script::classify(prev_script) != Kind::P2tr {
        return witness.last().map(Vec::as_slice);
    }
    let items = match witness {
        [rest @ .., annex] if !rest.is_empty() && annex.first() == Some(&0x50) => rest,
        all => all,
    };
    match items {
        [.., tapscript, _control] => Some(tapscript),
        _ => None,
    }
}

fn check_script(
    what: &str,
    claimed_type: Option<&ScriptType>,
    claimed_address: Option<&str>,
    s: &[u8],
    wrong: &mut Vec<String>,
    unchecked: &mut Vec<String>,
) {
    let kind = script::classify(s);
    if let Some(t) = claimed_type {
        let same = matches!(
            (t, &kind),
            (ScriptType::P2pk, Kind::P2pk)
                | (ScriptType::P2pkh, Kind::P2pkh(_))
                | (ScriptType::P2sh, Kind::P2sh(_))
                | (ScriptType::P2wpkh, Kind::P2wpkh)
                | (ScriptType::P2wsh, Kind::P2wsh)
                | (ScriptType::P2tr, Kind::P2tr)
                | (ScriptType::Multisig, Kind::Multisig)
                | (ScriptType::OpReturn, Kind::OpReturn)
                | (ScriptType::Other(_), Kind::WitnessOther | Kind::Other)
        );
        if !same {
            wrong.push(format!("{what}: script type {t:?} (chain: {kind:?})"));
        }
    }
    match (claimed_address, script::address(s)) {
        (Some(a), Some(c)) if a == c => {}
        (None, None) => {}
        (None, Some(c)) if kind == Kind::WitnessOther => unchecked.push(format!(
            "{what}: pays {c}, an address type the app does not read"
        )),
        (a, c) => wrong.push(format!(
            "{what}: address {} (chain: {})",
            a.unwrap_or("none"),
            c.as_deref().unwrap_or("none")
        )),
    }
}

fn record(tally: &mut Tally, v: &mut Verifier<'_>, subject: String, outcome: Outcome) {
    tally.checked += 1;
    match outcome {
        Outcome::Proved => tally.proved += 1,
        Outcome::Agreed => tally.agreed += 1,
        Outcome::Wrong(d) => {
            tally.mismatched += 1;
            v.note(Severity::Mismatch, subject, d);
        }
        Outcome::Unchecked(d) => {
            tally.unverified += 1;
            v.note(Severity::Unverified, subject, d);
        }
    }
}

/// The tally a fact's outcomes are counted in.
fn tally_of<'v>(out: &'v mut Verification, fact: &Fact<'_>) -> &'v mut Tally {
    match fact {
        Fact::Tx { .. } | Fact::Habits { .. } | Fact::PageTx { .. } => &mut out.transactions,
        Fact::Spends { .. } | Fact::Shown { .. } => &mut out.spends,
        Fact::Counts { .. } => &mut out.addresses,
        Fact::Page { .. } | Fact::Uses { .. } => &mut out.histories,
    }
}

/// A fact left unverified while a source refused for the moment, with what the first try found:
/// that stands where there is no second one.
struct Held<'r> {
    planned: Planned<'r>,
    outcomes: Vec<(String, Outcome)>,
    notes: Vec<Finding>,
}

/// Check everything a recorded trace read: its transactions, the spends it followed or saw
/// unspent, and the address counts its service checks used. `trace_tip` is the chain tip
/// the trace recorded. Every source is asked where agreement is the check, so give at least
/// two independent ones.
pub async fn verify_recording(
    rec: &Recording,
    trace_tip: Option<u64>,
    sources: &[&dyn ProofSource],
    verified_at: u64,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Verification {
    let never = AtomicBool::new(false);
    verify_recording_stoppable(rec, trace_tip, sources, verified_at, progress, &never).await
}

/// [`verify_recording`] that ends early when `stop` is set: what was not checked by then is
/// a gap, so the result does not pass.
pub async fn verify_recording_stoppable(
    rec: &Recording,
    trace_tip: Option<u64>,
    sources: &[&dyn ProofSource],
    verified_at: u64,
    progress: &mut (dyn FnMut(Progress) + Send),
    stop: &AtomicBool,
) -> Verification {
    verify_recording_with(rec, trace_tip, sources, verified_at, progress, stop, None).await
}

/// [`verify_recording_stoppable`], of every fact (`answer` `None`) or only of those the answer
/// rests on (ADR-0093: its transactions, where their outputs went, and its addresses' counts,
/// checked as the full check checks them; no address history, and the result says so).
pub async fn verify_recording_with(
    rec: &Recording,
    trace_tip: Option<u64>,
    sources: &[&dyn ProofSource],
    verified_at: u64,
    progress: &mut (dyn FnMut(Progress) + Send),
    stop: &AtomicBool,
    answer: Option<&AnswerFacts>,
) -> Verification {
    let failures = Failures::default();
    let held = second_try::hold(sources, &failures);
    let asked: Vec<&dyn ProofSource> = held.iter().map(|s| s as &dyn ProofSource).collect();
    let watched = second_try::count(&asked, &failures);
    let sources: Vec<&dyn ProofSource> = watched.iter().map(|s| s as &dyn ProofSource).collect();
    let (facts, asks) = plan::facts(rec, answer, sources.len());
    let total = facts.iter().filter(|p| p.fact.counts()).count();
    // The highest block the recording read: the trace's tip was at least this.
    let floor = rec
        .txs
        .values()
        .filter_map(|t| t.block.as_ref().map(|b| b.height))
        .chain(
            rec.outspends
                .values()
                .flatten()
                .chain(rec.shown_spends.values())
                .filter_map(|s| s.block.as_ref().map(|b| b.height)),
        )
        .max();
    let tips = Tips {
        exact: trace_tip,
        start: rec.start_height,
        floor,
    };
    let mut v = Verifier {
        sources: &sources,
        failures: &failures,
        share: Shared::new(&asked, asks),
        raw: HashMap::new(),
        headers: HashMap::new(),
        at_height: HashMap::new(),
        listed: HashMap::new(),
        findings: Vec::new(),
        meter: Meter {
            tell: progress,
            done: 0,
            total,
            step: CheckStep::Transactions,
            work_done: 0,
            work_total: facts.iter().map(|p| p.work).sum(),
            until: 0,
        },
    };
    // Said before the first request: how many facts there are to check, so a page can
    // count up from the start (a check that took 85 s showed no count at first).
    v.meter.report();
    let mut out = Verification {
        chain: ct_core::Chain::Bitcoin,
        sources: sources.iter().map(|s| s.name().to_string()).collect(),
        verified_at,
        trace_tip,
        transactions: Tally::default(),
        spends: Tally::default(),
        addresses: Tally::default(),
        histories: Tally::default(),
        findings: Vec::new(),
        gaps: Vec::new(),
        notes: Vec::new(),
        requests: None,
        remade: None,
        scope: AnswerFacts::scope(answer),
    };
    out.gaps
        .extend(answer.and_then(|a| a.not_kept(rec.txs.keys())));

    // The trace's tip cannot be past the chain's.
    if let Some(tip) = trace_tip {
        v.compare_tip(tip, &mut out.gaps).await;
    }

    let stopped = || stop.load(Ordering::Relaxed);
    let mut cut = false;
    let mut held: Vec<Held<'_>> = Vec::new();
    for planned in facts {
        if stopped() {
            cut = true;
            break;
        }
        let fact = planned.fact;
        v.meter.begin(&planned);
        let (failed, noted) = (failures.count(), v.findings.len());
        let outcomes = v.check(&fact, &rec.txs, tips).await;
        if passing(&outcomes) && failures.count() > failed {
            let notes = v.findings.split_off(noted);
            v.meter.end(false);
            held.push(Held {
                planned,
                outcomes,
                notes,
            });
            continue;
        }
        for (subject, o) in outcomes {
            record(tally_of(&mut out, &fact), &mut v, subject, o);
        }
        v.meter.end(fact.counts());
    }
    if !held.is_empty() {
        cut |= v.second_try(held, &rec.txs, tips, &mut out, stop).await;
    }

    let done = v.meter.done;
    out.findings = v.findings;
    out.findings.sort_by_key(|f| f.severity);
    if cut {
        out.gaps.push(format!(
            "stopped by the user after {done} of {total} transactions, spend lists and addresses"
        ));
    }
    out
}

/// Whether nothing was found wrong and something was left unverified: a second try may settle it.
fn passing(outcomes: &[(String, Outcome)]) -> bool {
    let any = |f: fn(&Outcome) -> bool| outcomes.iter().any(|(_, o)| f(o));
    any(|o| matches!(o, Outcome::Unchecked(_))) && !any(|o| matches!(o, Outcome::Wrong(_)))
}

impl Verifier<'_> {
    /// One fact's outcomes, by the subject each is about.
    async fn check(
        &mut self,
        fact: &Fact<'_>,
        recorded: &BTreeMap<String, UtxoTx>,
        tips: Tips,
    ) -> Vec<(String, Outcome)> {
        match *fact {
            Fact::Tx { under, tx } => {
                let o = if under != tx.txid {
                    Outcome::Wrong(format!(
                        "recorded under {under} but its data is for {}",
                        tx.txid
                    ))
                } else {
                    self.check_tx(tx, tips, false).await
                };
                vec![(under.to_string(), o)]
            }
            Fact::Habits { txid, habits } => {
                vec![(
                    txid.to_string(),
                    self.check_habits(txid, habits, tips).await,
                )]
            }
            Fact::Spends { txid, claimed } => {
                self.check_outspends(txid, claimed, recorded, tips).await
            }
            Fact::Shown {
                output,
                claimed,
                spender_checked,
            } => {
                let o = self
                    .check_shown(output, claimed, recorded, spender_checked, tips)
                    .await;
                vec![(output.to_string(), o)]
            }
            Fact::Counts { address, summary } => {
                let mut now = Vec::new();
                for (at, s) in self.sources.iter().enumerate() {
                    let answer = self.ask(at, &Ask::Counts(address.into())).await;
                    now.push((s.name(), answer));
                }
                let o = counts_outcome(now, summary);
                vec![(address.to_string(), o)]
            }
            // History pages (the deposit-forwarding rule, TRACING.md §3.3a): each transaction
            // on a page proved like any other, and the page complete: every source lists the
            // same transactions of the address between the page's oldest and newest blocks.
            Fact::PageTx { address, tx } => {
                vec![(tx.txid.clone(), self.check_page_tx(address, tx, tips).await)]
            }
            Fact::Page { address, page } => {
                let rows: Vec<_> = page.iter().filter_map(row).collect();
                self.check_page(address, &rows, false, tips).await
            }
            // When an address was used (the change card, §3.2): with fewer rows than a page
            // holds they are its whole history, so no source may list an older one.
            Fact::Uses { address, uses } => {
                let rows: Vec<_> = uses.iter().map(|(t, h)| (t.as_str(), *h)).collect();
                let whole = (uses.len() as u64) < plan::PAGE_ROWS;
                self.check_page(address, &rows, whole, tips).await
            }
        }
    }

    /// The rows of an address's history page, id and height, against every source's list.
    async fn check_page(
        &mut self,
        address: &str,
        rows: &[(&str, u64)],
        whole: bool,
        tips: Tips,
    ) -> Vec<(String, Outcome)> {
        let meter = &mut self.meter;
        let mut read = || meter.page_read();
        let complete = page_complete(self.sources, address, rows, whole, tips, &mut read);
        let (o, later, listed) = self.share.during(complete).await;
        for (source, row) in listed {
            let by = self.listed.entry(row.txid).or_default();
            by.insert(source, row.inputs);
        }
        if let Some(later) = later {
            self.note(Severity::Note, address, later);
        }
        vec![(address.to_string(), o)]
    }

    /// The facts held back, asked once more after a pause (ADR-0093): what each finds now is
    /// its outcome, whatever it is. Those not asked again (stopped, or the source still fails)
    /// keep what the first try found. Whether the check was stopped.
    async fn second_try(
        &mut self,
        held: Vec<Held<'_>>,
        recorded: &BTreeMap<String, UtxoTx>,
        tips: Tips,
        out: &mut Verification,
        stop: &AtomicBool,
    ) -> bool {
        self.meter.step = CheckStep::SecondTry;
        self.meter.work_total += held.iter().map(|h| h.planned.work).sum::<u64>();
        self.meter.report();
        self.failures.pause(stop).await;
        self.at_height.retain(|_, r| r.is_ok());
        let mut cut = false;
        let mut failed_in_a_row = 0;
        for h in held {
            let fact = h.planned.fact;
            cut |= stop.load(Ordering::Relaxed);
            self.meter.begin(&h.planned);
            self.meter.step = CheckStep::SecondTry;
            let outcomes = if cut || failed_in_a_row >= second_try::GIVE_UP_AFTER {
                self.findings.extend(h.notes);
                h.outcomes
            } else {
                let failed = self.failures.count();
                let outcomes = self.check(&fact, recorded, tips).await;
                if passing(&outcomes) && self.failures.count() > failed {
                    failed_in_a_row += 1;
                } else {
                    failed_in_a_row = 0;
                }
                outcomes
            };
            for (subject, o) in outcomes {
                record(tally_of(out, &fact), self, subject, o);
            }
            self.meter.end(fact.counts());
        }
        cut
    }

    /// The trace's tip cannot be past the chain's: wrong only on every source's word (one
    /// host down and the other a block behind contradicts nothing).
    async fn compare_tip(&mut self, tip: u64, gaps: &mut Vec<String>) {
        let mut heights = Vec::new();
        let mut silent = Vec::new();
        for s in self.sources {
            match s.tip_height().await {
                Ok(t) => heights.push(t),
                Err(_) => silent.push(s.name()),
            }
        }
        if !heights.is_empty() && heights.iter().all(|t| *t < tip) {
            if silent.is_empty() {
                self.note(
                    Severity::Mismatch,
                    "chain tip",
                    format!("the trace recorded tip {tip}, above every source's ({heights:?})"),
                );
            } else {
                gaps.push(format!(
                    "the chain tip could not be compared: {} did not answer",
                    silent.join(", ")
                ));
            }
        }
    }

    /// Where each output of `txid` went, as the trace recorded it, against every source's
    /// list of its spends: one outcome per output.
    async fn check_outspends(
        &mut self,
        txid: &str,
        claimed: &[OutputSpend],
        recorded: &BTreeMap<String, UtxoTx>,
        tips: Tips,
    ) -> Vec<(String, Outcome)> {
        let mut now: Vec<Vec<Spend>> = Vec::new();
        let mut failed = None;
        for (at, s) in self.sources.iter().enumerate() {
            match spends(self.ask(at, &Ask::Spends(txid.into())).await) {
                Ok(x) if x.len() == claimed.len() => now.push(x),
                Ok(x) => {
                    failed = Some(format!(
                        "{} lists {} outputs, the trace's data {}",
                        s.name(),
                        x.len(),
                        claimed.len()
                    ))
                }
                Err(e) => failed = Some(e),
            }
        }
        let mut out = Vec::with_capacity(claimed.len());
        for (vout, c) in claimed.iter().enumerate() {
            let subject = format!("{txid}:{vout}");
            let outcome = if let Some(e) = &failed {
                Outcome::Unchecked(format!("spend status: {e}"))
            } else {
                let views: Vec<&Spend> = now.iter().map(|x| &x[vout]).collect();
                if views.windows(2).any(|w| {
                    (w[0].spent, &w[0].txid, w[0].vin) != (w[1].spent, &w[1].txid, w[1].vin)
                }) {
                    Outcome::Unchecked("the sources disagree on where it went".into())
                } else if views
                    .windows(2)
                    .any(|w| w[0].block_height != w[1].block_height)
                {
                    // The block decides "wrong" below: not on one source's word.
                    Outcome::Unchecked("the sources disagree on the block of the spend".into())
                } else if let Some(n) = views.first().map(|n| (*n).clone()) {
                    self.check_spend(txid, vout, c, &n, recorded, tips).await
                } else {
                    Outcome::Unchecked("spend status: no source to ask".into())
                }
            };
            out.push((subject, outcome));
        }
        out
    }

    /// Where one output went, as the spending transaction showed it: proved from that
    /// transaction's own bytes where the trace read it and this check proves it with its block,
    /// else against every source's list of the output's spends.
    async fn check_shown(
        &mut self,
        output: &str,
        claimed: &OutputSpend,
        recorded: &BTreeMap<String, UtxoTx>,
        spender_checked: bool,
        tips: Tips,
    ) -> Outcome {
        let parsed = output
            .rsplit_once(':')
            .and_then(|(t, v)| Some((t, v.parse::<u32>().ok()?)));
        let (Some((txid, vout)), true) = (parsed, claimed.spent) else {
            return Outcome::Wrong("not the spend of an output".into());
        };
        let (spender, vin) = (claimed.spending_txid.as_deref(), claimed.spending_vin);
        if let (Some(by), Some(vin)) = (spender.and_then(|t| recorded.get(t)), vin) {
            if by.block != claimed.block {
                return Outcome::Wrong(format!(
                    "its spend is in another block than {}, which spent it",
                    by.txid
                ));
            }
            if spender_checked {
                return match self.raw(&by.txid).await {
                    Ok(raw) => match raw.inputs.get(vin as usize) {
                        Some(i) if i.prev_txid == txid && i.prev_vout == vout => Outcome::Proved,
                        _ => Outcome::Wrong(format!(
                            "{} input {vin} does not spend {output}",
                            by.txid
                        )),
                    },
                    Err(e) => Outcome::Unchecked(format!("spending transaction: {e}")),
                };
            }
        }
        let mut now: Vec<Spend> = Vec::new();
        for (at, s) in self.sources.iter().enumerate() {
            let answer = spends(self.ask(at, &Ask::Spends(txid.into())).await);
            match answer.map(|all| all.get(vout as usize).cloned()) {
                Ok(Some(x)) => now.push(x),
                Ok(None) => {
                    return Outcome::Unchecked(format!("{} lists no such output", s.name()));
                }
                Err(e) => return Outcome::Unchecked(format!("spend status: {e}")),
            }
        }
        let same = |a: &Spend, b: &Spend| {
            (a.spent, &a.txid, a.vin, a.block_height) == (b.spent, &b.txid, b.vin, b.block_height)
        };
        match now.first() {
            Some(first) if now.iter().all(|n| same(n, first)) => {
                self.check_spend(txid, vout as usize, claimed, first, recorded, tips)
                    .await
            }
            Some(_) => Outcome::Unchecked("the sources disagree on where it went".into()),
            None => Outcome::Unchecked("spend status: no source to ask".into()),
        }
    }

    /// A transaction on an address's history page that the trace did not read otherwise: it
    /// must involve the address, and is proved like any other.
    async fn check_page_tx(&mut self, address: &str, t: &UtxoTx, tips: Tips) -> Outcome {
        let touches = t
            .inputs
            .iter()
            .map(|i| &i.address)
            .chain(t.outputs.iter().map(|o| &o.address))
            .any(|a| a.as_ref().is_some_and(|a| a.as_str() == address));
        if !touches {
            return Outcome::Wrong(format!(
                "on {address}'s history page but does not involve it"
            ));
        }
        self.check_tx(t, tips, true).await
    }
}

/// A source's list of where a transaction's outputs went.
fn spends(answer: ct_providers::Result<Answer>) -> Result<Vec<Spend>, String> {
    match answer {
        Ok(Answer::Spends(s)) => Ok(s),
        Ok(_) => Err(OTHER_KIND.into()),
        Err(e) => Err(e.to_string()),
    }
}

/// An address's recorded activity counts against every source's now: they only grow, so
/// counts above every source's are wrong.
fn counts_outcome(
    answers: Vec<(&str, ct_providers::Result<Answer>)>,
    s: &ct_core::AddressSummary,
) -> Outcome {
    let mut now = Vec::new();
    let mut failed = None;
    for (name, answer) in answers {
        match answer {
            Ok(Answer::Counts(c)) => now.push((name.to_string(), c)),
            Ok(_) => failed = Some(format!("{name}: {OTHER_KIND}")),
            Err(e) => failed = Some(e.to_string()),
        }
    }
    let above = |c: &Counts| {
        s.tx_count > c.tx_count
            || s.received_outputs > c.funded_txo_count
            || s.spent_outputs > c.spent_txo_count
    };
    match failed {
        Some(e) => Outcome::Unchecked(format!("activity counts: {e}")),
        None if now.iter().all(|(_, c)| above(c)) => Outcome::Wrong(format!(
            "recorded {} transactions, {} outputs received, {} spent: more than the chain has now ({})",
            s.tx_count,
            s.received_outputs,
            s.spent_outputs,
            now.iter()
                .map(|(n, c)| format!(
                    "{n}: {}, {}, {}",
                    c.tx_count, c.funded_txo_count, c.spent_txo_count
                ))
                .collect::<Vec<_>>()
                .join("; ")
        )),
        None if now.iter().any(|(_, c)| above(c)) => {
            Outcome::Unchecked("the sources disagree on its activity counts".into())
        }
        None => Outcome::Agreed,
    }
}

/// Pages of a source's history read at most to reach a recorded page's oldest block (the
/// address may have grown since the trace).
pub const MAX_HISTORY_PAGES: usize = 40;

/// Whether every source lists exactly the recorded page's transactions, each in the same block,
/// between its oldest and newest (at its oldest block, at least those: a page can end inside one),
/// and, when the trace's tip is known, none newer up to it (the page was the newest). `whole`:
/// the page is the address's whole history, so none older either. `page_read` is told after each
/// page of a source's list.
async fn page_complete(
    sources: &[&dyn ProofSource],
    address: &str,
    recorded: &[(&str, u64)],
    whole: bool,
    tips: Tips,
    page_read: &mut (dyn FnMut() + Send),
) -> (Outcome, Option<String>, Vec<(String, PageRow)>) {
    let mut seen = Seen::default();
    let read = page_outcome(
        sources, address, recorded, whole, tips, &mut seen, page_read,
    );
    let outcome = read.await;
    (outcome, seen.later, seen.rows)
}

/// What reading the sources' lists showed beside the outcome.
#[derive(Default)]
struct Seen {
    /// What arrived after the trace began.
    later: Option<String>,
    /// The recorded rows as each source lists them, by its name.
    rows: Vec<(String, PageRow)>,
}

/// [`page_complete`]'s outcome.
async fn page_outcome(
    sources: &[&dyn ProofSource],
    address: &str,
    recorded: &[(&str, u64)],
    whole: bool,
    tips: Tips,
    seen: &mut Seen,
    page_read: &mut (dyn FnMut() + Send),
) -> Outcome {
    let trace_tip = tips.exact;
    let (Some(lo), Some(hi)) = (
        recorded.iter().map(|r| r.1).min(),
        recorded.iter().map(|r| r.1).max(),
    ) else {
        return if whole {
            // The trace asks when an address was used only where a confirmed payment paid it.
            Outcome::Wrong("no transaction read at an address the trace saw paid".into())
        } else {
            Outcome::Agreed // no confirmed transaction: nothing the rule could use
        };
    };
    let inner = |v: &[(&str, u64)]| -> std::collections::BTreeSet<(String, u64)> {
        v.iter()
            .filter(|(_, h)| *h > lo && *h <= hi)
            .map(|(t, h)| (t.to_string(), *h))
            .collect()
    };
    let want = inner(recorded);
    let ids: HashSet<&str> = recorded.iter().map(|r| r.0).collect();
    let want_lo: std::collections::BTreeSet<&str> = recorded
        .iter()
        .filter(|(_, h)| *h == lo)
        .map(|(t, _)| *t)
        .collect();
    for s in sources {
        let mut listed: Vec<PageRow> = Vec::new();
        let mut after: Option<String> = None;
        let mut reached = false;
        for _ in 0..MAX_HISTORY_PAGES {
            let answer = s.address_page(address, after.as_deref()).await;
            page_read();
            match answer {
                Ok(p) if p.is_empty() => {
                    reached = true;
                    break;
                }
                Ok(p) => {
                    after = p.last().map(|x| x.txid.clone());
                    let below = p.last().is_some_and(|x| x.height < lo);
                    listed.extend(p);
                    if below {
                        reached = true;
                        break;
                    }
                }
                Err(e) => return Outcome::Unchecked(format!("history page: {e}")),
            }
        }
        if !reached {
            return Outcome::Unchecked(format!(
                "{}: the page's oldest block is more than {MAX_HISTORY_PAGES} pages back now",
                s.name()
            ));
        }
        let ours = listed.iter().filter(|r| ids.contains(r.txid.as_str()));
        seen.rows
            .extend(ours.map(|r| (s.name().to_string(), r.clone())));
        let listed: Vec<(&str, u64)> = listed.iter().map(|r| (r.txid.as_str(), r.height)).collect();
        let have = inner(&listed);
        let have_lo: std::collections::BTreeSet<&str> = listed
            .iter()
            .filter(|(_, h)| *h == lo)
            .map(|(t, _)| *t)
            .collect();
        // Newer than the page in a block after the trace began (ADR-0088): the page may have
        // been read before it; not a wrong fact, said as a note.
        let after_start = |h: u64| tips.start.is_some_and(|s| h > s);
        let arrived: Vec<&str> = listed
            .iter()
            .filter(|(_, h)| *h > hi && after_start(*h))
            .map(|(t, _)| *t)
            .collect();
        if !arrived.is_empty() && seen.later.is_none() {
            seen.later = Some(format!(
                "{} lists transactions newer than the page the trace read, in blocks after the trace began (the chain was at block {}): they may have arrived after the trace read the page, so they are not wrong facts: {arrived:?}",
                s.name(),
                tips.start.unwrap_or_default()
            ));
        }
        let newer: Vec<&str> = listed
            .iter()
            .filter(|(_, h)| {
                *h > hi && !after_start(*h) && tips.start.or(trace_tip).is_some_and(|tip| *h <= tip)
            })
            .map(|(t, _)| *t)
            .collect();
        if !newer.is_empty() {
            // The page may have been read before a block the trace saw later: not the newest
            // then, but not proved wrong either.
            return Outcome::Unchecked(format!(
                "{} lists transactions newer than the page by the trace's tip (the page may \
                 have been read before their block): {newer:?}",
                s.name()
            ));
        }
        let older = listed.iter().any(|(_, h)| *h < lo);
        if whole && (older || have_lo != want_lo) {
            return Outcome::Wrong(format!(
                "{} lists other transactions in block {lo} or before it than the trace read as the \
                 address's whole history",
                s.name()
            ));
        }
        if have != want || !want_lo.is_subset(&have_lo) {
            let missing: Vec<_> = have.difference(&want).collect();
            let extra: Vec<_> = want.difference(&have).collect();
            return Outcome::Wrong(format!(
                "{} lists other transactions in blocks {lo}–{hi}: not on the page {missing:?}, \
                 not in its history {extra:?}",
                s.name()
            ));
        }
    }
    Outcome::Agreed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A verifier outside a run: what it reads is told to nobody.
    fn bare<'a>(sources: &'a [&'a dyn ProofSource]) -> Verifier<'a> {
        Verifier {
            sources,
            failures: Box::leak(Box::default()),
            share: Shared::new(sources, Vec::new()),
            listed: HashMap::new(),
            raw: HashMap::new(),
            headers: HashMap::new(),
            at_height: HashMap::new(),
            findings: Vec::new(),
            meter: Meter {
                tell: Box::leak(Box::new(|_| {})),
                done: 0,
                total: 0,
                step: CheckStep::Transactions,
                work_done: 0,
                work_total: 0,
                until: 0,
            },
        }
    }

    /// A source that knows one address's history (newest first) and nothing else.
    struct History(Vec<(String, u64)>);

    #[async_trait::async_trait]
    impl ProofSource for History {
        fn name(&self) -> &str {
            "history"
        }
        async fn tip_height(&self) -> ct_providers::Result<u64> {
            unimplemented!()
        }
        async fn raw_tx(&self, _: &str) -> ct_providers::Result<Vec<u8>> {
            unimplemented!()
        }
        async fn merkle_proof(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::MerkleProof> {
            unimplemented!()
        }
        async fn block_hash_at(&self, _: u64) -> ct_providers::Result<String> {
            unimplemented!()
        }
        async fn block_header(&self, _: &str) -> ct_providers::Result<Vec<u8>> {
            unimplemented!()
        }
        async fn tx_block(&self, _: &str) -> ct_providers::Result<Option<(u64, String)>> {
            unimplemented!()
        }
        async fn outspends(&self, _: &str) -> ct_providers::Result<Vec<Spend>> {
            unimplemented!()
        }
        async fn address_counts(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::Counts> {
            unimplemented!()
        }
        async fn address_page(
            &self,
            _: &str,
            after: Option<&str>,
        ) -> ct_providers::Result<Vec<PageRow>> {
            let from = after.map_or(0, |a| self.0.iter().position(|x| x.0 == a).unwrap() + 1);
            let row = |(txid, height): &(String, u64)| PageRow {
                txid: txid.clone(),
                height: *height,
                inputs: Vec::new(),
            };
            Ok(self.0.iter().skip(from).take(2).map(row).collect())
        }
    }

    fn page_tx(txid: &str, height: u64) -> UtxoTx {
        UtxoTx {
            chain: ct_core::Chain::Bitcoin,
            txid: txid.into(),
            block: Some(BlockRef {
                height,
                hash: String::new(),
                time: 0,
            }),
            version: 1,
            locktime: 0,
            inputs: Vec::new(),
            outputs: Vec::new(),
            fee: 0,
            vsize: 0,
        }
    }

    #[tokio::test]
    async fn a_history_page_is_checked_complete() {
        let src = History(
            [
                ("n", 30),
                ("a", 20),
                ("b", 20),
                ("c", 15),
                ("d", 10),
                ("e", 10),
                ("f", 5),
            ]
            .iter()
            .map(|(t, h)| (t.to_string(), *h))
            .collect(),
        );
        let s: [&dyn ProofSource; 1] = [&src];
        // The page cut inside its oldest block (10): only "d" of it is enough.
        let full = &[("a", 20), ("b", 20), ("c", 15), ("d", 10)];
        let ended = |tip| Tips {
            exact: tip,
            start: None,
            floor: None,
        };
        assert!(matches!(
            page_complete(&s, "A", full, false, ended(Some(25)), &mut || {})
                .await
                .0,
            Outcome::Agreed
        ));
        // A transaction left out between its blocks.
        let gap = &[("a", 20), ("b", 20), ("d", 10)];
        assert!(matches!(
            page_complete(&s, "A", gap, false, ended(Some(25)), &mut || {})
                .await
                .0,
            Outcome::Wrong(_)
        ));
        // A newer transaction by the trace's tip: not known to be the newest page.
        assert!(matches!(
            page_complete(&s, "A", full, false, ended(Some(30)), &mut || {})
                .await
                .0,
            Outcome::Unchecked(_)
        ));
        // One in a block after the tip the trace began at (ADR-0088): it may have arrived
        // after the trace read the page; a note, not wrong.
        let began = Tips {
            exact: Some(30),
            start: Some(25),
            floor: None,
        };
        let (outcome, later, _) = page_complete(&s, "A", full, false, began, &mut || {}).await;
        assert!(matches!(outcome, Outcome::Agreed));
        assert!(later.is_some_and(|l| l.contains("after the trace began")));
        // One before it is not.
        let began = Tips {
            start: Some(30),
            ..began
        };
        assert!(matches!(
            page_complete(&s, "A", full, false, began, &mut || {})
                .await
                .0,
            Outcome::Unchecked(_)
        ));
        // One the source does not list.
        let extra = &[("a", 20), ("x", 20), ("b", 20), ("c", 15), ("d", 10)];
        assert!(matches!(
            page_complete(&s, "A", extra, false, ended(None), &mut || {})
                .await
                .0,
            Outcome::Wrong(_)
        ));
        // Said to be the whole history: one older, or another in its oldest block, is wrong.
        let whole = |rows: &'static [(&'static str, u64)]| async {
            let none = &mut || {};
            page_complete(&s, "A", rows, true, ended(Some(30)), none)
                .await
                .0
        };
        const ALL: &[(&str, u64)] = &[
            ("n", 30),
            ("a", 20),
            ("b", 20),
            ("c", 15),
            ("d", 10),
            ("e", 10),
            ("f", 5),
        ];
        assert!(matches!(whole(ALL).await, Outcome::Agreed));
        assert!(matches!(whole(&ALL[..6]).await, Outcome::Wrong(_)));
        assert!(matches!(whole(&ALL[..5]).await, Outcome::Wrong(_)));
    }

    /// When an address was used, as the change card read it: every row against the source's
    /// list, and with fewer rows than a page holds, nothing older either.
    #[tokio::test]
    async fn when_an_address_was_used_is_checked_against_the_lists() {
        let rows = |v: &[(&str, u64)]| -> Vec<(String, u64)> {
            v.iter().map(|(t, h)| (t.to_string(), *h)).collect()
        };
        let source = History(rows(&[("n", 30), ("a", 20), ("c", 15)]));
        let said = async |v: &[(&str, u64)]| {
            let mut rec = Recording::default();
            rec.uses.insert("A".into(), rows(v));
            let v = verify(&rec, None, &[&source]).await;
            assert_eq!(v.histories.checked, 1);
            (v.histories.agreed, v.histories.mismatched)
        };
        assert_eq!(said(&[("n", 30), ("a", 20), ("c", 15)]).await, (1, 0));
        let wrong: [&[(&str, u64)]; 5] = [
            &[("n", 30), ("c", 15)],
            &[("n", 30), ("a", 20)],
            &[("n", 30), ("a", 21), ("c", 15)],
            &[("n", 30), ("a", 20), ("x", 16), ("c", 15)],
            &[],
        ];
        for v in wrong {
            assert_eq!(said(v).await, (0, 1), "{v:?}");
        }
    }

    /// A source with fixed answers on a transaction's block, an output's spend and the tip
    /// (`None`: it does not answer).
    struct Fixed {
        name: &'static str,
        tx_block: Option<Option<(u64, String)>>,
        spend: Option<Spend>,
        tip: Option<u64>,
    }

    fn down<T>() -> ct_providers::Result<T> {
        Err(ct_providers::ProviderError::Unavailable {
            source_name: "test".into(),
            detail: "down".into(),
        })
    }

    #[async_trait::async_trait]
    impl ProofSource for Fixed {
        fn name(&self) -> &str {
            self.name
        }
        async fn tip_height(&self) -> ct_providers::Result<u64> {
            self.tip.map_or_else(down, Ok)
        }
        async fn raw_tx(&self, _: &str) -> ct_providers::Result<Vec<u8>> {
            unimplemented!()
        }
        async fn merkle_proof(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::MerkleProof> {
            unimplemented!()
        }
        async fn block_hash_at(&self, _: u64) -> ct_providers::Result<String> {
            unimplemented!()
        }
        async fn block_header(&self, _: &str) -> ct_providers::Result<Vec<u8>> {
            unimplemented!()
        }
        async fn tx_block(&self, _: &str) -> ct_providers::Result<Option<(u64, String)>> {
            self.tx_block.clone().map_or_else(down, Ok)
        }
        async fn outspends(&self, _: &str) -> ct_providers::Result<Vec<Spend>> {
            self.spend.clone().map_or_else(down, |s| Ok(vec![s]))
        }
        async fn address_counts(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::Counts> {
            unimplemented!()
        }
        async fn address_page(
            &self,
            _: &str,
            _: Option<&str>,
        ) -> ct_providers::Result<Vec<PageRow>> {
            unimplemented!()
        }
    }

    fn fixed(name: &'static str) -> Fixed {
        Fixed {
            name,
            tx_block: None,
            spend: None,
            tip: None,
        }
    }

    async fn unconfirmed(sources: &[&dyn ProofSource], tips: Tips) -> Outcome {
        let mut v = bare(sources);
        v.unconfirmed("t", tips).await
    }

    #[tokio::test]
    async fn an_unconfirmed_transaction_is_agreed_only_by_every_source() {
        let none = Tips {
            start: None,
            exact: None,
            floor: None,
        };
        let at = |h: u64| Some(Some((h, "b".to_string())));
        let source = |name, tx_block| Fixed {
            tx_block,
            ..fixed(name)
        };
        let (pending, mined) = (source("a", Some(None)), source("b", at(850_000)));
        // The first source still has it unconfirmed, the second in a block: no agreement.
        assert!(matches!(
            unconfirmed(&[&pending, &mined], none).await,
            Outcome::Unchecked(d) if d.contains("disagree")
        ));
        // A source that does not answer is not agreement either.
        assert!(matches!(
            unconfirmed(&[&pending, &source("b", None)], none).await,
            Outcome::Unchecked(_)
        ));
        assert!(matches!(
            unconfirmed(&[&pending, &source("b", Some(None))], none).await,
            Outcome::Agreed
        ));
        // No tip recorded, but the same recording reads blocks far above its block.
        let both: [&dyn ProofSource; 2] = [&mined, &source("c", at(850_000))];
        let floor = |f| Tips {
            start: None,
            exact: None,
            floor: Some(f),
        };
        assert!(matches!(
            unconfirmed(&both, floor(900_000)).await,
            Outcome::Wrong(d) if d.contains("850000")
        ));
        assert!(matches!(
            unconfirmed(&both, floor(850_001)).await,
            Outcome::Agreed
        ));
        assert!(matches!(unconfirmed(&both, none).await, Outcome::Agreed));
    }

    async fn verify(rec: &Recording, tip: Option<u64>, s: &[&dyn ProofSource]) -> Verification {
        verify_recording(rec, tip, s, 0, &mut |_| {}).await
    }

    #[tokio::test]
    async fn a_spend_is_not_wrong_on_one_source_s_block() {
        // The trace read the spend in block 100. One source has not seen that block yet.
        let block = BlockRef {
            height: 100,
            hash: String::new(),
            time: 0,
        };
        let mut rec = Recording::default();
        rec.outspends.insert(
            "t".into(),
            vec![OutputSpend {
                spent: true,
                spending_txid: Some("s".into()),
                spending_vin: Some(0),
                block: Some(block),
            }],
        );
        let spend = |name, block_height| Fixed {
            spend: Some(Spend {
                spent: true,
                txid: Some("s".into()),
                vin: Some(0),
                block_height,
            }),
            ..fixed(name)
        };
        let out = verify(&rec, None, &[&spend("a", None), &spend("b", Some(100))]).await;
        assert_eq!((out.spends.mismatched, out.spends.unverified), (0, 1));
        assert!(out.findings[0].detail.contains("block of the spend"));
        // Both sources without the block: the trace's block is contradicted.
        let out = verify(&rec, None, &[&spend("a", None), &spend("b", None)]).await;
        assert_eq!(out.spends.mismatched, 1);
        let out = verify(
            &rec,
            None,
            &[&spend("a", Some(100)), &spend("b", Some(100))],
        )
        .await;
        assert_eq!(out.spends.agreed, 1);
        // No source at all is nothing checked, not a panic.
        let out = verify(&rec, None, &[]).await;
        assert_eq!(out.spends.unverified, 1);
    }

    /// What the trace's data says of one output's spend against what every source says now
    /// (these outcomes could each be changed with no test failing).
    #[tokio::test]
    async fn spent_and_unspent_are_compared_both_ways() {
        let spend_in = |height: Option<u64>| OutputSpend {
            spent: true,
            spending_txid: Some("s".into()),
            spending_vin: Some(0),
            block: height.map(|height| BlockRef {
                height,
                hash: String::new(),
                time: 0,
            }),
        };
        let unspent = OutputSpend {
            spent: false,
            spending_txid: None,
            spending_vin: None,
            block: None,
        };
        let recording = |claimed: OutputSpend| {
            let mut rec = Recording::default();
            rec.outspends.insert("t".into(), vec![claimed]);
            rec
        };
        let now = |spent: bool, block_height: Option<u64>| Fixed {
            spend: Some(Spend {
                spent,
                txid: spent.then(|| "s".to_string()),
                vin: spent.then_some(0),
                block_height,
            }),
            ..fixed("a")
        };
        let only = |o: &Verification| {
            o.findings
                .iter()
                .map(|f| (f.severity, f.detail.clone()))
                .collect::<Vec<_>>()
        };

        // Spent in a block in the trace's data, unspent on chain: wrong.
        let out = verify(&recording(spend_in(Some(100))), None, &[&now(false, None)]).await;
        assert_eq!(
            only(&out),
            [(
                Severity::Mismatch,
                "spent in the trace's data, unspent on chain".to_string()
            )]
        );
        // Spent unconfirmed in the trace's data, dropped since: a note, not wrong.
        let out = verify(&recording(spend_in(None)), None, &[&now(false, None)]).await;
        assert_eq!(out.spends.agreed, 1);
        assert_eq!(only(&out)[0].0, Severity::Note);

        // Unspent in the trace's data, spent on chain: wrong only TIP_MARGIN_BLOCKS or more
        // before the trace's tip, open within them, a note after it.
        let tip = 1_000;
        let rec = recording(unspent.clone());
        let at = |h| now(true, Some(h));
        let out = verify(&rec, Some(tip), &[&at(tip - TIP_MARGIN_BLOCKS)]).await;
        assert_eq!(out.spends.mismatched, 1, "{:?}", out.findings);
        assert!(out.findings[0].detail.contains("before its tip"));
        let out = verify(&rec, Some(tip), &[&at(tip - TIP_MARGIN_BLOCKS + 1)]).await;
        assert_eq!(out.spends.unverified, 1, "{:?}", out.findings);
        let out = verify(&rec, Some(tip), &[&at(tip + 1)]).await;
        assert_eq!((out.spends.agreed, out.spends.mismatched), (1, 0));

        // A source listing another number of outputs than the trace read checks none of them.
        let mut rec = recording(unspent.clone());
        rec.outspends.get_mut("t").unwrap().push(unspent.clone());
        let out = verify(&rec, None, &[&now(false, None)]).await;
        assert_eq!(out.spends.unverified, 2, "{:?}", out.findings);
        assert!(
            out.findings[0]
                .detail
                .contains("lists 1 outputs, the trace's data 2")
        );
    }

    fn tag(o: &Outcome) -> &'static str {
        match o {
            Outcome::Proved => "proved",
            Outcome::Agreed => "agreed",
            Outcome::Wrong(_) => "wrong",
            Outcome::Unchecked(_) => "unchecked",
        }
    }

    /// The tip margin at its edges, in all four places it decides: a transaction the trace
    /// read unconfirmed that is in a block now, and an output it read unspent that is spent
    /// now, each against a recorded tip and against the highest block the recording read.
    /// 3 blocks under the tip is wrong; 2 under may have happened while the trace ran, so it
    /// is never wrong (a false alarm in "Verify facts" and the release gate). Written with the
    /// numbers, not the constant: dropping the margin in any one place, or changing it,
    /// fails here (removing it from the first place once failed no test).
    #[tokio::test]
    async fn the_tip_margin_is_three_blocks_in_every_place_it_decides() {
        let tip = 1_000u64;
        let exact = Tips {
            start: None,
            exact: Some(tip),
            floor: None,
        };
        let floor = Tips {
            start: None,
            exact: None,
            floor: Some(tip),
        };

        // Unconfirmed in the trace's data, in block `h` now.
        let mined = |h: u64| Fixed {
            tx_block: Some(Some((h, "b".to_string()))),
            ..fixed("a")
        };
        for (tips, name) in [(exact, "recorded tip"), (floor, "highest block read")] {
            let got = [
                tag(&unconfirmed(&[&mined(996)], tips).await),
                tag(&unconfirmed(&[&mined(997)], tips).await),
                tag(&unconfirmed(&[&mined(998)], tips).await),
                tag(&unconfirmed(&[&mined(1_000)], tips).await),
                tag(&unconfirmed(&[&mined(1_001)], tips).await),
            ];
            assert_eq!(
                got,
                ["wrong", "wrong", "agreed", "agreed", "agreed"],
                "confirmed since, against the {name}"
            );
        }

        // Unspent in the trace's data, spent in block `h` now.
        let unspent = OutputSpend {
            spent: false,
            spending_txid: None,
            spending_vin: None,
            block: None,
        };
        let spend = async |h: u64, tips: Tips| {
            let mut v = bare(&[]);
            let now = Spend {
                spent: true,
                txid: Some("s".into()),
                vin: Some(0),
                block_height: Some(h),
            };
            tag(&v
                .check_spend("t", 0, &unspent, &now, &BTreeMap::new(), tips)
                .await)
        };
        let got = [
            spend(996, exact).await,
            spend(997, exact).await,
            spend(998, exact).await,
            spend(1_000, exact).await,
            spend(1_001, exact).await,
        ];
        assert_eq!(
            got,
            ["wrong", "wrong", "unchecked", "unchecked", "agreed"],
            "spent since, against the recorded tip"
        );
        // Without a recorded tip a later spend cannot be placed: open, never agreed.
        let got = [
            spend(996, floor).await,
            spend(997, floor).await,
            spend(998, floor).await,
            spend(1_000, floor).await,
            spend(1_001, floor).await,
        ];
        assert_eq!(
            got,
            ["wrong", "wrong", "unchecked", "unchecked", "unchecked"],
            "spent since, against the highest block read"
        );
        // With the tip read before the trace began (ADR-0088), a spend in a block after it is
        // not wrong, even one before the tip read as the trace ended (a long trace).
        let began = Tips {
            exact: Some(1_010),
            start: Some(tip),
            floor: None,
        };
        let got = [
            spend(996, began).await,
            spend(997, began).await,
            spend(998, began).await,
            spend(1_000, began).await,
            spend(1_001, began).await,
            spend(1_008, began).await,
        ];
        assert_eq!(
            got,
            [
                "wrong",
                "wrong",
                "unchecked",
                "unchecked",
                "agreed",
                "agreed"
            ],
            "spent since, against the tip the trace began at"
        );
        let got = [
            tag(&unconfirmed(&[&mined(997)], began).await),
            tag(&unconfirmed(&[&mined(998)], began).await),
            tag(&unconfirmed(&[&mined(1_005)], began).await),
        ];
        assert_eq!(got, ["wrong", "agreed", "agreed"], "confirmed since");
    }

    #[tokio::test]
    async fn a_spend_after_the_trace_began_is_said_as_such() {
        let mut v = bare(&[]);
        let unspent = OutputSpend {
            spent: false,
            spending_txid: None,
            spending_vin: None,
            block: None,
        };
        let now = Spend {
            spent: true,
            txid: Some("s".into()),
            vin: Some(0),
            block_height: Some(905),
        };
        let began = Tips {
            exact: Some(910),
            start: Some(900),
            floor: None,
        };
        let o = v
            .check_spend("t", 0, &unspent, &now, &BTreeMap::new(), began)
            .await;
        assert!(matches!(o, Outcome::Agreed));
        assert!(
            v.findings.iter().any(|f| f.severity == Severity::Note
                && f.detail.contains("after the trace began")
                && f.detail.contains("not a wrong fact")),
            "{:?}",
            v.findings
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_count_of_facts_is_said_before_the_first_is_checked() {
        let mut rec = Recording::default();
        let unspent = OutputSpend {
            spent: false,
            spending_txid: None,
            spending_vin: None,
            block: None,
        };
        rec.outspends.insert("t".into(), vec![unspent]);
        let mut seen = Vec::new();
        verify_recording(&rec, None, &[&fixed("a")], 0, &mut |p| {
            seen.push((p.done, p.total))
        })
        .await;
        seen.dedup();
        assert_eq!(seen, [(0, 1), (1, 1)]);
    }

    /// A source that lists no spend until it has been asked `fails` times, then lists `spend`.
    struct Tired {
        fails: usize,
        asked: std::sync::atomic::AtomicUsize,
        spend: Spend,
    }

    #[async_trait::async_trait]
    impl ProofSource for Tired {
        fn name(&self) -> &str {
            "tired"
        }
        async fn tip_height(&self) -> ct_providers::Result<u64> {
            Ok(100)
        }
        async fn raw_tx(&self, _: &str) -> ct_providers::Result<Vec<u8>> {
            unimplemented!()
        }
        async fn merkle_proof(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::MerkleProof> {
            unimplemented!()
        }
        async fn block_hash_at(&self, _: u64) -> ct_providers::Result<String> {
            unimplemented!()
        }
        async fn block_header(&self, _: &str) -> ct_providers::Result<Vec<u8>> {
            unimplemented!()
        }
        async fn tx_block(&self, _: &str) -> ct_providers::Result<Option<(u64, String)>> {
            unimplemented!()
        }
        async fn outspends(&self, _: &str) -> ct_providers::Result<Vec<Spend>> {
            if self.asked.fetch_add(1, Ordering::Relaxed) < self.fails {
                return Err(ct_providers::ProviderError::RateLimited("tired".into()));
            }
            Ok(vec![self.spend.clone()])
        }
        async fn address_counts(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::Counts> {
            Err(ct_providers::ProviderError::NotFound("nothing here".into()))
        }
    }

    /// `n` unspent outputs as a trace read them, checked against one [`Tired`] source which
    /// says of each output `spent`; and how often it was asked.
    async fn tired(n: u64, fails: usize, spent: bool) -> (Verification, usize, Vec<Progress>) {
        let mut rec = Recording::default();
        for i in 0..n {
            rec.outspends.insert(
                format!("{i:03}"),
                vec![OutputSpend {
                    spent: false,
                    spending_txid: None,
                    spending_vin: None,
                    block: None,
                }],
            );
        }
        let source = Tired {
            fails,
            asked: Default::default(),
            spend: Spend {
                spent,
                txid: spent.then(|| "s".into()),
                vin: spent.then_some(0),
                block_height: spent.then_some(50),
            },
        };
        let mut seen = Vec::new();
        let v = verify_recording(&rec, Some(100), &[&source], 0, &mut |p| seen.push(p)).await;
        (v, source.asked.into_inner(), seen)
    }

    #[tokio::test(start_paused = true)]
    async fn a_fact_left_by_a_refusal_is_asked_once_more_at_the_end() {
        // Refused the first time, answered the second: agreed, as if it had answered at once.
        let started = tokio::time::Instant::now();
        let (v, asked, seen) = tired(3, 1, false).await;
        assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
        assert_eq!((v.spends.checked, v.spends.agreed, asked), (3, 3, 4));
        assert!(started.elapsed() >= crate::SECOND_TRY_PAUSE);
        // Said as what it is, and every fact counted once.
        assert!(seen.iter().any(|p| p.step == CheckStep::SecondTry));
        let last = seen.last().unwrap();
        assert_eq!((last.done, last.total), (3, 3));
        assert_eq!(last.work_done, last.work_total);
        // The second try finds it wrong: wrong, as today.
        let (v, asked, _) = tired(1, 1, true).await;
        assert_eq!((v.spends.mismatched, v.spends.checked, asked), (1, 1, 2));
        assert_eq!(v.count(Severity::Mismatch), 1);
        // Found wrong the first time: never asked again.
        let (v, asked, _) = tired(1, 0, true).await;
        assert_eq!((v.spends.mismatched, asked), (1, 1));
    }

    #[tokio::test(start_paused = true)]
    async fn the_second_try_happens_once_and_ends_early_when_the_host_is_still_down() {
        let (v, asked, _) = tired(1, usize::MAX, false).await;
        assert_eq!(asked, 2);
        assert!(!v.passed());
        assert_eq!((v.spends.checked, v.spends.unverified), (1, 1));
        assert_eq!(v.count(Severity::Unverified), 1);
        // Twelve facts, a host that stays down: it is left alone after a few requests, asked
        // once more at the end, and every fact is still said.
        let (v, asked, seen) = tired(12, usize::MAX, false).await;
        assert!(asked < 12, "{asked}");
        assert_eq!((v.spends.checked, v.spends.unverified), (12, 12));
        assert_eq!(v.count(Severity::Unverified), 12);
        assert!(v.gaps.is_empty());
        assert_eq!(seen.last().unwrap().done, 12);
    }

    #[tokio::test(start_paused = true)]
    async fn what_a_source_does_not_hold_gets_no_second_try() {
        let mut rec = Recording::default();
        let address = ct_core::Address::parse(
            ct_core::Chain::Bitcoin,
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        )
        .unwrap();
        rec.summaries.insert(
            address.to_string(),
            ct_core::AddressSummary {
                address,
                tx_count: 1,
                received_outputs: 1,
                received: 1,
                spent_outputs: 0,
                spent: 0,
                unconfirmed_tx_count: 0,
                unconfirmed_delta: 0,
            },
        );
        let source = Tired {
            fails: 0,
            asked: Default::default(),
            spend: Spend {
                spent: false,
                txid: None,
                vin: None,
                block_height: None,
            },
        };
        let started = tokio::time::Instant::now();
        let v = verify_recording(&rec, None, &[&source], 0, &mut |_| {}).await;
        assert_eq!(v.addresses.unverified, 1);
        assert!(started.elapsed() < crate::SECOND_TRY_PAUSE);
    }

    #[test]
    fn a_history_of_n_transactions_weighs_n_and_the_answer_leaves_it_out() {
        let mut rec = Recording::default();
        let mut t = page_tx("a", 7);
        t.block.as_mut().unwrap().hash = "ha".into();
        rec.txs.insert("a".into(), t);
        // One transaction: its bytes, proof and header, and each source's block there.
        assert_eq!(plan::work(&rec, None, 2), 5);
        for n in [1u64, 50, 2_000] {
            let page: Vec<UtxoTx> = (0..n)
                .map(|i| {
                    let mut t = page_tx(&format!("p{i}"), 100 + i);
                    t.block.as_mut().unwrap().hash = format!("h{i}");
                    t
                })
                .collect();
            rec.histories.insert("A".into(), page);
            let of_page = plan::work(&rec, None, 2) - 5;
            // Each source's list is read to its end: an empty page.
            assert_eq!(of_page, 5 * n + 2 * (n.div_ceil(25) + 1), "{n}");
            let (counted, _) = plan::facts(&rec, None, 2);
            assert_eq!(counted.iter().filter(|p| p.fact.counts()).count(), 2);
        }
        let answer = AnswerFacts {
            txs: ["a".to_string()].into(),
            addresses: ["A".to_string()].into(),
            ..Default::default()
        };
        assert_eq!(plan::work(&rec, Some(&answer), 2), 5);
        // A transaction the trace read is not proved again on the page.
        let mut page = rec.histories.remove("A").unwrap();
        page.truncate(1);
        page[0].txid = "a".into();
        rec.histories.insert("A".into(), page);
        assert_eq!(plan::work(&rec, None, 2), 5 + 4);
    }

    /// What the change card only compares or looks an address up for costs no proof of what it
    /// did not read (ADR-0123).
    #[test]
    fn a_compared_transaction_weighs_its_own_proof_and_an_address_its_list() {
        let block = |height: u64| BlockRef {
            height,
            hash: format!("h{height}"),
            time: 0,
        };
        let mut rec = Recording::default();
        let habits = |block| TxHabits {
            block,
            version: 2,
            locktime: 0,
            inputs: vec![(0, None); 200],
        };
        // Its bytes, proof and header, and each source's block there: not its 200 inputs.
        rec.habits.insert("a".into(), habits(Some(block(7))));
        assert_eq!(plan::work(&rec, None, 2), 5);
        // Another in that block; one in none is asked of each source.
        rec.habits.insert("b".into(), habits(Some(block(7))));
        assert_eq!(plan::work(&rec, None, 2), 5 + 2);
        rec.habits.insert("c".into(), habits(None));
        assert_eq!(plan::work(&rec, None, 2), 5 + 2 + 3);
        rec.habits.clear();
        rec.uses.insert("A".into(), vec![("a".into(), 7); 3]);
        assert_eq!(plan::work(&rec, None, 2), 4);
        // They are facts like any other, but a check of the answer lists no history.
        let (counted, _) = plan::facts(&rec, None, 2);
        assert_eq!(counted.iter().filter(|p| p.fact.counts()).count(), 1);
        let answer = AnswerFacts {
            txs: ["b".to_string()].into(),
            addresses: ["A".to_string()].into(),
            ..Default::default()
        };
        assert_eq!(plan::work(&rec, Some(&answer), 2), 0);
        rec.habits.insert("a".into(), habits(Some(block(7))));
        rec.habits.insert("b".into(), habits(Some(block(7))));
        assert_eq!(plan::work(&rec, Some(&answer), 2), 5);
    }

    #[tokio::test]
    async fn a_tip_above_one_answering_source_is_a_gap_not_a_mismatch() {
        let rec = Recording::default();
        let tip = |name, tip| Fixed { tip, ..fixed(name) };
        let out = verify(&rec, Some(100), &[&tip("a", None), &tip("b", Some(99))]).await;
        assert!(out.findings.is_empty());
        assert_eq!(
            out.gaps,
            ["the chain tip could not be compared: a did not answer"]
        );
        // Every source below the trace's tip: wrong, as before.
        let out = verify(&rec, Some(100), &[&tip("a", Some(98)), &tip("b", Some(99))]).await;
        assert_eq!(out.findings.len(), 1);
        assert_eq!(out.findings[0].severity, Severity::Mismatch);
        assert!(out.gaps.is_empty());
        let out = verify(&rec, Some(100), &[&tip("a", None), &tip("b", Some(100))]).await;
        assert!(out.findings.is_empty() && out.gaps.is_empty());
    }

    fn h(s: &str) -> Vec<u8> {
        hex::decode(s).unwrap()
    }

    /// The genesis block's coinbase transaction, as the chain holds it.
    const GENESIS_COINBASE: &str = "01000000010000000000000000000000000000000000000000000000000000000000000000ffffffff4d04ffff001d0104455468652054696d65732030332f4a616e2f32303039204368616e63656c6c6f72206f6e206272696e6b206f66207365636f6e64206261696c6f757420666f722062616e6b73ffffffff0100f2052a01000000434104678afdb0fe5548271967f1a67130b7105cd6a828e03909a67962e0ea1f61deb649f6bc3f4cef38c4f35504e51ec112de5c384df7ba0b8d578a4c702b6bf11d5fac00000000";

    /// A coinbase transaction as a trace's data holds it: new coins, no previous output, no fee.
    fn genesis_coinbase(r: &RawTx) -> UtxoTx {
        UtxoTx {
            chain: ct_core::Chain::Bitcoin,
            txid: r.txid.clone(),
            block: None,
            version: 1,
            locktime: 0,
            inputs: vec![ct_core::TxInput {
                prev_txid: None,
                prev_vout: u32::MAX,
                address: None,
                value: 0,
                script_type: None,
                is_coinbase: true,
                sequence: u32::MAX,
                witness_script: None,
                signed_alone: None,
                signature: None,
                keys: None,
            }],
            outputs: vec![ct_core::TxOutput {
                index: 0,
                address: None,
                value: 5_000_000_000,
                script_type: ScriptType::P2pk,
                script_pubkey: hex::encode(&r.outputs[0].script),
            }],
            fee: 0,
            vsize: u32::try_from(r.vsize()).unwrap(),
        }
    }

    /// A coinbase in the trace's data must be one on the chain too: no previous output, no
    /// value in, and no fee (each of these checks could be removed with no test
    /// failing, as the recorded test traces hold no coinbase).
    #[tokio::test]
    async fn a_coinbase_is_compared_as_one() {
        let r = raw::parse(&h(GENESIS_COINBASE)).unwrap();
        assert_eq!(
            r.txid,
            "4a5e1e4baab89f3a32518a88c31bc87f618f76673e2cc77ab2127b7afdeda33b"
        );
        assert!(r.is_coinbase());
        let sources: [&dyn ProofSource; 0] = [];
        let mut v = bare(&sources);
        let (wrong, unchecked) = v.compare(&genesis_coinbase(&r), &r, None).await;
        assert!(
            wrong.is_empty() && unchecked.is_empty(),
            "{wrong:?} {unchecked:?}"
        );
        type Change = fn(&mut UtxoTx);
        let cases: [(Change, &str); 4] = [
            (
                |t| t.inputs[0].prev_txid = Some("00".repeat(32)),
                "input 0: a coinbase input with a previous output",
            ),
            (
                |t| t.inputs[0].value = 1,
                "input 0: a coinbase input with a previous output",
            ),
            (|t| t.fee = 1, "fee 1 on a coinbase transaction"),
            (
                |t| t.inputs[0].is_coinbase = false,
                "input 0: coinbase false (chain: true)",
            ),
        ];
        for (change, said) in cases {
            let mut t = genesis_coinbase(&r);
            change(&mut t);
            let (wrong, _) = v.compare(&t, &r, None).await;
            assert_eq!(wrong, [said], "{said}");
        }
    }

    /// One real row of an address's history (block 951,212), held by a source that has its bytes,
    /// proof and header, lists it with `spent` as what its inputs held, and has no other
    /// transaction.
    struct OneRow {
        name: &'static str,
        kept: serde_json::Value,
        spent: Vec<PageInput>,
        others_asked: std::sync::atomic::AtomicUsize,
    }

    impl OneRow {
        fn new(name: &'static str) -> Self {
            let kept: serde_json::Value =
                serde_json::from_str(include_str!("../../tests/fixtures/btc_history_row.json"))
                    .unwrap();
            let spent = kept["spent"].as_array().unwrap().iter().map(|x| PageInput {
                value: x[0].as_u64().unwrap(),
                script: h(x[1].as_str().unwrap()),
            });
            OneRow {
                name,
                spent: spent.collect(),
                kept,
                others_asked: Default::default(),
            }
        }
    }

    #[async_trait::async_trait]
    impl ProofSource for OneRow {
        fn name(&self) -> &str {
            self.name
        }
        async fn tip_height(&self) -> ct_providers::Result<u64> {
            Ok(960_000)
        }
        async fn raw_tx(&self, txid: &str) -> ct_providers::Result<Vec<u8>> {
            if self.kept["tx"]["txid"] == txid {
                return Ok(h(self.kept["raw"].as_str().unwrap()));
            }
            self.others_asked.fetch_add(1, Ordering::Relaxed);
            Err(ct_providers::ProviderError::NotFound(txid.into()))
        }
        async fn merkle_proof(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::MerkleProof> {
            Ok(serde_json::from_value(self.kept["merkle"].clone()).unwrap())
        }
        async fn block_hash_at(&self, _: u64) -> ct_providers::Result<String> {
            let hash = &self.kept["tx"]["block"]["hash"];
            Ok(hash.as_str().unwrap().into())
        }
        async fn block_header(&self, _: &str) -> ct_providers::Result<Vec<u8>> {
            Ok(h(self.kept["header"].as_str().unwrap()))
        }
        async fn tx_block(&self, _: &str) -> ct_providers::Result<Option<(u64, String)>> {
            unimplemented!()
        }
        async fn outspends(&self, _: &str) -> ct_providers::Result<Vec<Spend>> {
            unimplemented!()
        }
        async fn address_counts(
            &self,
            _: &str,
        ) -> ct_providers::Result<super::super::source::Counts> {
            unimplemented!()
        }
        async fn address_page(
            &self,
            _: &str,
            after: Option<&str>,
        ) -> ct_providers::Result<Vec<PageRow>> {
            if after.is_some() {
                return Ok(Vec::new());
            }
            Ok(vec![PageRow {
                txid: self.kept["tx"]["txid"].as_str().unwrap().into(),
                height: 951_212,
                inputs: self.spent.clone(),
            }])
        }
    }

    /// What a history row's inputs held is taken from the sources' lists where they agree, so
    /// the transactions they spend from are not read; a wrong amount or script is still found,
    /// and where one list says another thing, or there is one source, they are asked for.
    #[tokio::test]
    async fn what_a_history_row_spent_is_agreed_by_the_lists() {
        let check = async |a: &OneRow, b: Option<&OneRow>, change: fn(&mut UtxoTx)| {
            let mut t: UtxoTx = serde_json::from_value(a.kept["tx"].clone()).unwrap();
            change(&mut t);
            let address = a.kept["address"].as_str().unwrap();
            let mut rec = Recording::default();
            rec.histories.insert(address.into(), vec![t]);
            let mut sources: Vec<&dyn ProofSource> = vec![a];
            sources.extend(b.map(|b| b as &dyn ProofSource));
            verify(&rec, None, &sources).await
        };
        let (a, b) = (OneRow::new("a"), OneRow::new("b"));
        let v = check(&a, Some(&b), |_| {}).await;
        assert!(v.passed(), "{:#?}", v.findings);
        assert_eq!((v.transactions.agreed, v.transactions.proved), (1, 0));
        assert_eq!(a.others_asked.load(Ordering::Relaxed), 0);
        assert_eq!(b.others_asked.load(Ordering::Relaxed), 0);
        let wrong: [fn(&mut UtxoTx); 3] = [
            |t| t.inputs[1].value += 1,
            |t| t.inputs[1].address = t.outputs[0].address.clone(),
            |t| t.fee += 1,
        ];
        for change in wrong {
            let v = check(&a, Some(&b), change).await;
            assert_eq!(v.transactions.mismatched, 1, "{:#?}", v.findings);
        }
        // One list says another amount: not taken, and not proved here, as nobody has the bytes.
        let mut other = OneRow::new("b");
        other.spent[0].value += 1;
        for b in [Some(&other), None] {
            let a = OneRow::new("a");
            let v = check(&a, b, |_| {}).await;
            assert_eq!(v.transactions.unverified, 1, "{:#?}", v.findings);
            assert!(a.others_asked.load(Ordering::Relaxed) > 0);
        }
    }

    /// Input 0 of 00dd2ec84d80db26df41a6b58979966fa03f6797fa890f6a543981fdf7ac9bc3 (block
    /// 927,495), a taproot script-path spend (an inscription's reveal): signature, tapscript,
    /// control block.
    const P2TR: &str = "512007b012b81da0eed50eae26f03f2c11a0bfd2a1a93fd52e28f3c93c9e189637d7";
    const SIG: &str = "cf3800aec8862f4cffbac6a56c57a499eff813b9e96e17de3de9719515c308507e85dda48a53584158705a220bea81c0a9063d06957706e60ec5c1bc660329fc";
    const TAPSCRIPT: &str = "20117f692257b2331233b5705ce9c682be8719ff1b2b64cbca290bd6faeb54423eac064a38e7168801750063036f7264010118746578742f706c61696e3b636861727365743d7574662d3800357b2270223a226272632d3230222c226f70223a226d696e74222c227469636b223a2262666679222c22616d74223a2231303030227d68";
    const CONTROL: &str = "c1117f692257b2331233b5705ce9c682be8719ff1b2b64cbca290bd6faeb54423e";

    #[test]
    fn a_taproot_script_path_runs_the_item_before_its_control_block() {
        let w = vec![h(SIG), h(TAPSCRIPT), h(CONTROL)];
        let s = witness_script(&h(P2TR), &w).unwrap();
        assert_eq!(s, h(TAPSCRIPT).as_slice());
        // As Esplora gives it (`inner_witnessscript_asm`).
        assert!(
            script::asm(s)
                .unwrap()
                .starts_with("OP_PUSHBYTES_32 117f692257b2331233b5705ce9c682be8719ff1b2b64cbca290bd6faeb54423e OP_CHECKSIG")
        );
        // With an annex last, the same.
        let mut annexed = w.clone();
        annexed.push(vec![0x50, 1, 2]);
        assert_eq!(witness_script(&h(P2TR), &annexed), Some(s));
        // A key-path spend (a signature, perhaps an annex) runs no script.
        assert_eq!(witness_script(&h(P2TR), &[h(SIG)]), None);
        assert_eq!(witness_script(&h(P2TR), &[h(SIG), vec![0x50]]), None);
        // P2WSH: the last item.
        let p2wsh = h("0020701a8d401c84fb13e6baf169d59684e17abd9fa216c8cc5b9fc63d622ff8c58d");
        assert_eq!(witness_script(&p2wsh, &w), Some(h(CONTROL).as_slice()));
    }

    #[test]
    fn one_count_too_high_at_every_source_is_wrong_whichever_it_is() {
        let now = || Counts {
            tx_count: 10,
            funded_txo_count: 8,
            spent_txo_count: 5,
        };
        let recorded = |tx_count, received_outputs, spent_outputs| ct_core::AddressSummary {
            address: ct_core::Address::parse(
                ct_core::Chain::Bitcoin,
                "bc1qxu83k5qkj8kcqdqqenwzn7khcw4llfykeqwg45",
            )
            .unwrap(),
            tx_count,
            received_outputs,
            received: 0,
            spent_outputs,
            spent: 0,
            unconfirmed_tx_count: 0,
            unconfirmed_delta: 0,
        };
        let ask = |s: &ct_core::AddressSummary| {
            counts_outcome(
                vec![
                    ("a", Ok(Answer::Counts(now()))),
                    ("b", Ok(Answer::Counts(now()))),
                ],
                s,
            )
        };
        assert!(matches!(ask(&recorded(10, 8, 5)), Outcome::Agreed));
        for one in [(11, 8, 5), (10, 9, 5), (10, 8, 6)] {
            assert!(
                matches!(ask(&recorded(one.0, one.1, one.2)), Outcome::Wrong(_)),
                "{one:?}"
            );
        }
    }
}

//! Which output of a payment is its change (TRACING.md §3.2): the rule on the transaction
//! alone and, where the trace asks for it, the score card beside it (ADR-0123).
//!
//! The card reads as little as decides it: only a fact the answer still hangs on, first those
//! already read, then the one the trace needs next anyway.

use ct_core::{Address, AddressSummary, TxHabits, UtxoTx};
use ct_heuristics::btc::change_card::{Facts, Read, facts, hangs_on, readable, with_card};
use ct_heuristics::btc::connect::joint;
use ct_heuristics::btc::{ChangeGuess, detect_change};
use ct_providers::ProviderError;
use ct_providers::bitcoin::Held;

use super::Tracer;

/// Confirmed transactions on an address's first page; an address with fewer is known whole.
pub const CHANGE_PAGE: u64 = 25;

impl Tracer<'_> {
    /// The change of `tx`, found once.
    pub(super) async fn change_of(&mut self, tx: &UtxoTx) -> Option<ChangeGuess> {
        let alone = detect_change(tx);
        if !self.config.change_card || !readable(tx) || joint(tx).is_some() {
            return alone;
        }
        if let Some(found) = self.changes.get(&tx.txid) {
            return found.clone();
        }
        // What cannot be read leaves the card silent: never a firmer answer than without it.
        let card = self.card(tx, alone.as_ref()).await;
        let found = with_card(alone, card);
        self.changes.insert(tx.txid.clone(), found.clone());
        found
    }

    /// The card's facts of `tx`, as far as `alone`'s answer with them hangs on them; `None`
    /// where one it hangs on cannot be read.
    async fn card(&mut self, tx: &UtxoTx, alone: Option<&ChangeGuess>) -> Option<[Facts; 2]> {
        let mut known = Known::new(tx, self.followed_from);
        let mut missing = Vec::new();
        loop {
            let on = hangs_on(alone, known.read);
            if on == [(false, false); 2] {
                return Some(known.read.map(|r| r.facts));
            }
            let mut open = known.questions(on);
            open.retain(|q| !missing.contains(q));
            let mut next = *open.first()?;
            for q in open {
                if self.has(&known, q).await {
                    next = q;
                    break;
                }
            }
            match self.read_fact(&mut known, next).await {
                Ok(()) => {}
                Err(ProviderError::Cancelled) => return None,
                // Another fact may still settle it; so the order of asking changes nothing.
                Err(_) => missing.push(next),
            }
        }
    }

    /// Whether the answer to `q` was read already, so that it costs no request.
    async fn has(&self, known: &Known<'_>, q: Question) -> bool {
        let id = &known.tx.txid;
        let what = match q {
            Question::Activity(n) if self.activity_of(known.address(n)).is_some() => return true,
            Question::Activity(n) => Held::Activity(known.address(n)),
            Question::Uses(n) => Held::Uses(known.address(n)),
            Question::Spend(n) => {
                if self.spends.contains_key(id)
                    || self.provider.known_spend(id, n as u32).await.is_some()
                {
                    return true;
                }
                Held::Outspends(id)
            }
            Question::Spender(n) => match known.spender(n) {
                Some(t) if self.txs.contains_key(t) || self.samples.contains_key(t) => return true,
                Some(t) if self.compared.contains_key(t) => return true,
                Some(t) => Held::Tx(t),
                None => return false,
            },
        };
        self.provider.held(what).await
    }

    fn activity_of(&self, address: &Address) -> Option<&AddressSummary> {
        self.summaries.get(address)?.as_ref()
    }

    /// Reads the answer to `q` into `known`.
    async fn read_fact(&mut self, known: &mut Known<'_>, q: Question) -> Result<(), ProviderError> {
        match q {
            Question::Activity(n) => {
                let address = known.address(n);
                let s = match self.activity_of(address) {
                    Some(s) => s.clone(),
                    None => self.provider.address_activity(address).await?,
                };
                // Paid once: by this payment. A long history that was paid more often is not
                // read further.
                known.counted[n] = true;
                if s.received_outputs == 1 || s.tx_count >= CHANGE_PAGE {
                    known.is_new(n, s.received_outputs == 1);
                }
            }
            Question::Uses(n) => {
                let uses = self.provider.address_uses(known.address(n)).await?;
                known.used(n, &uses);
            }
            Question::Spend(n) => {
                let s = self.spend_of(&known.tx.txid, n as u32).await?;
                let by = s.spending_txid.filter(|_| s.spent);
                known.read[n].spent = by.is_none();
                known.spenders[n] = Some(by);
                known.settle_one_spender();
                known.settle_same_block();
            }
            Question::Spender(n) => {
                let by = known.spender(n).expect("asked where one is known").clone();
                let habits = self.habits_of(&by).await?;
                known.read[n].facts.spent = facts(known.tx, n, false, Some(&habits)).spent;
                known.read[n].spent = true;
            }
        }
        Ok(())
    }

    /// How a transaction was put together, outside the trace's budget.
    async fn habits_of(&mut self, txid: &str) -> Result<TxHabits, ProviderError> {
        if let Some(t) = self.txs.get(txid).or_else(|| self.samples.get(txid)) {
            return Ok(t.into());
        }
        if let Some(h) = self.compared.get(txid) {
            return Ok(h.clone());
        }
        let h = self.provider.habits(txid).await?;
        self.compared.insert(txid.to_string(), h.clone());
        Ok(h)
    }
}

/// A fact the card can ask for, of output 0 or 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Question {
    /// How often its address was paid.
    Activity(usize),
    /// When its address was used.
    Uses(usize),
    /// Which transaction spent it.
    Spend(usize),
    /// How that one was put together.
    Spender(usize),
}

/// What was read of a payment's two outputs.
struct Known<'t> {
    tx: &'t UtxoTx,
    /// The smallest amount the trace follows.
    followed_from: u64,
    read: [Read; 2],
    /// Whether the address's counts were read.
    counted: [bool; 2],
    /// Which transaction spent the output, once read.
    spenders: [Option<Option<String>>; 2],
    /// The address's other uses, once read, where all lie in the payment's own block: each
    /// came before the payment unless it spends one of its outputs.
    same_block: [Option<Vec<String>>; 2],
}

impl<'t> Known<'t> {
    fn new(tx: &'t UtxoTx, followed_from: u64) -> Self {
        Known {
            tx,
            followed_from,
            read: [0, 1].map(|n| Read::start(tx, n)),
            counted: [false; 2],
            spenders: [None, None],
            same_block: [None, None],
        }
    }

    fn address(&self, n: usize) -> &'t Address {
        self.tx.outputs[n].address.as_ref().expect("readable")
    }

    fn spender(&self, n: usize) -> Option<&String> {
        self.spenders[n].as_ref()?.as_ref()
    }

    /// What can be asked about the facts the answer hangs on, the most useful first: the
    /// counts of an address the trace may go on to are read anyway; of any other, the page of its
    /// uses is one request however busy it is, and often shows what spent the output as well.
    fn questions(&self, on: [(bool, bool); 2]) -> Vec<Question> {
        let larger = usize::from(self.tx.outputs[1].value >= self.tx.outputs[0].value);
        let mut all = Vec::new();
        for n in [larger, 1 - larger] {
            if on[n].0 && self.same_block[n].is_some() {
                let unread = [0, 1].into_iter().filter(|k| self.spenders[*k].is_none());
                all.extend(unread.map(Question::Spend));
            } else if on[n].0 {
                let counts = (!self.counted[n]).then_some(Question::Activity(n));
                let uses = Some(Question::Uses(n));
                let order = if self.tx.outputs[n].value >= self.followed_from {
                    [counts, uses]
                } else {
                    [uses, counts]
                };
                all.extend(order.into_iter().flatten());
            }
        }
        for n in [larger, 1 - larger] {
            if on[n].1 {
                all.push(match self.spenders[n] {
                    None => Question::Spend(n),
                    Some(_) => Question::Spender(n),
                });
            }
        }
        all
    }

    fn is_new(&mut self, n: usize, new: bool) {
        self.read[n].facts.new = new;
        self.read[n].new = true;
    }

    /// Whether output `n`'s address was never paid and never spent before the payment, by the
    /// newest page of its uses.
    fn used(&mut self, n: usize, uses: &[(String, u64)]) {
        let at = self.tx.block.as_ref().expect("readable").height;
        let others = || uses.iter().filter(|(id, _)| *id != self.tx.txid);
        if uses.len() as u64 >= CHANGE_PAGE || others().any(|(_, height)| *height < at) {
            return self.is_new(n, false);
        }
        self.same_block[n] = Some(
            others()
                .filter(|(_, height)| *height == at)
                .map(|(id, _)| id.clone())
                .collect(),
        );
        self.settle_same_block();
    }

    /// One transaction that spent both outputs differs from the payment alike for both: it
    /// puts neither ahead.
    fn settle_one_spender(&mut self) {
        if let [Some(Some(a)), Some(Some(b))] = &self.spenders
            && a == b
        {
            for read in &mut self.read {
                read.facts.spent = None;
                read.spent = true;
            }
        }
    }

    /// In the payment's own block, what spends one of its two outputs came after it.
    fn settle_same_block(&mut self) {
        for n in [0, 1] {
            let Some(ids) = self.same_block[n].as_ref().filter(|_| !self.read[n].new) else {
                continue;
            };
            let after = |id: &String| self.spenders.iter().flatten().flatten().any(|s| s == id);
            if ids.iter().all(after) {
                self.is_new(n, true);
            } else if self.spenders.iter().all(Option::is_some) {
                self.is_new(n, false);
            }
        }
    }
}

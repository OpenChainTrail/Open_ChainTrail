//! Forward: whose wallet spent a coin, by the company its change goes home to (TRACING.md §3.4c,
//! ADR-0181, ADR-0195). What the payments must look like is [`ct_heuristics::btc::change_home`]; here
//! they are read and the labels are asked.

use std::collections::{HashSet, VecDeque};

use ct_core::{Address, Confidence, EntityCategory, Label, ScriptType, UtxoTx};
use ct_heuristics::btc::change_home::{
    HOME_BUDGETS, HOME_READS, HOME_RUN_STEPS, MaybeChange, Next, Start, asked, beside,
    change_beside, counts, made_alike, maybe_change, next, old_type, paid_before, pays_several,
    soon_after,
};

use super::batches::unread;
use super::rest_home::Told;
use super::{Coin, Tracer, inconsistent, label_evidence};
use crate::report::StopReason;

/// The company whose wallet spent the coin.
#[derive(Debug, Clone)]
pub(super) struct Home {
    pub(super) label: Label,
    pub(super) evidence: Vec<String>,
}

/// The wallet's payments so far, each out of the change of the one before.
struct Run {
    last: UtxoTx,
    payments: Vec<String>,
    /// The addresses they spent from.
    own: HashSet<Address>,
    /// The type of the change, once one was followed.
    change: Option<ScriptType>,
    /// How the payment that spent the coin belongs to the run, where it is not itself its first
    /// payment to several customers.
    begins: Option<String>,
}

impl Tracer<'_> {
    /// The company whose wallet made `tx`, which spends `coin`. Never at the start of the trace,
    /// nor where a label is on an address `tx` spends from: that has rules of its own.
    /// `Err`: an answer it needs could not be read.
    pub(super) async fn change_home(
        &mut self,
        tx: &UtxoTx,
        coin: &Coin,
    ) -> Result<Option<Home>, StopReason> {
        if !self.config.change_home
            || self.exempt(coin)
            || self.config.stop_confidence > Confidence::Medium
        {
            return Ok(None);
        }
        let spent = tx.inputs.iter().find(|i| i.address == coin.address);
        let Some(deposit) = spent
            .and_then(|i| i.script_type.clone())
            .filter(|t| old_type(t) && coin.address.is_some())
        else {
            return Ok(None);
        };
        let from = tx.input_addresses();
        let Some(start) = asked(tx) else {
            return Ok(None);
        };
        if (from.iter()).any(|a| self.start_addresses.contains(*a) || self.label_of(a).is_some()) {
            return Ok(None);
        }
        let key = (tx.txid.clone(), deposit);
        if let Some(found) = self.homes.get(&key) {
            return Ok(found.clone());
        }
        let found = self.find_home(tx, start, &key.1).await?;
        self.homes.insert(key, found.clone());
        Ok(found)
    }

    async fn find_home(
        &mut self,
        tx: &UtxoTx,
        start: Start,
        deposit: &ScriptType,
    ) -> Result<Option<Home>, StopReason> {
        if start == Start::Rounds
            && let Some(home) = self.rest_home(tx, deposit, Told::Amount).await?
        {
            return Ok(Some(home));
        }
        if matches!(start, Start::Rounds | Start::Rates) {
            return self.rest_home(tx, deposit, Told::Rate).await;
        }
        let mut reads = 0;
        let Some(first) = self.run_begins(tx, start, deposit, &mut reads).await? else {
            return Ok(None);
        };
        let mut runs = VecDeque::from([first]);
        while let Some(run) = runs.pop_front() {
            if reads >= HOME_READS {
                return Ok(None);
            }
            reads += 1;
            let spends = (self.spends_of(&run.last.txid).await).map_err(|e| unread(&e))?;
            for c in maybe_change(&run.last, spends, run.change.as_ref(), &run.own) {
                if reads >= HOME_READS {
                    return Ok(None);
                }
                reads += 1;
                let Some(n) = self.home_tx(&c.spent_by).await? else {
                    return Ok(None);
                };
                if inconsistent(&n) || self.not_the_wallets(&n) {
                    continue;
                }
                match next(tx, &n) {
                    Next::Nothing => {}
                    Next::GoesOn => {
                        // The run's first payment and as many after it as are followed.
                        if run.payments.len() <= HOME_RUN_STEPS
                            && self.new_address(&c.address).await?
                        {
                            runs.push_back(run.goes_on(n, c));
                        }
                    }
                    Next::Gathers => {
                        if !c.together
                            && let Some(home) = self
                                .home_says(tx, deposit, &run, &c, &n, &mut reads)
                                .await?
                        {
                            return Ok(Some(home));
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    /// The run's first payment: `tx` itself, which spent the coin, or the one it leads to.
    async fn run_begins(
        &mut self,
        tx: &UtxoTx,
        start: Start,
        deposit: &ScriptType,
        reads: &mut usize,
    ) -> Result<Option<Run>, StopReason> {
        let mut run = Run {
            last: tx.clone(),
            payments: vec![tx.txid.clone()],
            own: tx.input_addresses().into_iter().cloned().collect(),
            change: None,
            begins: None,
        };
        match start {
            Start::Pays => Ok(Some(run)),
            // Has a way of its own (`rest_home`).
            Start::Rounds | Start::Rates => Ok(None),
            Start::Moves => {
                let Some(into) = tx.outputs[0].address.clone() else {
                    return Ok(None);
                };
                *reads += 1;
                let spends = (self.spends_of(&tx.txid).await).map_err(|e| unread(&e))?;
                let Some(by) = (spends.first())
                    .filter(|s| s.spent)
                    .and_then(|s| s.spending_txid.clone())
                else {
                    return Ok(None);
                };
                *reads += 1;
                let Some(pays) = self.home_tx(&by).await? else {
                    return Ok(None);
                };
                if inconsistent(&pays)
                    || self.not_the_wallets(&pays)
                    || !made_alike(tx, &pays)
                    || !pays_several(&pays)
                    || !soon_after(tx, &pays)
                    || !self.new_address(&into).await?
                {
                    return Ok(None);
                }
                run.begins = Some(format!(
                    "this payment moves everything to {into}, a new address that received nothing \
                     else, and payment {by} spends that alone on several others"
                ));
                run.own.insert(into);
                run.payments = vec![by];
                run.last = pays;
                Ok(Some(run))
            }
            Start::Gathers => {
                for (address, txid) in change_beside(tx) {
                    if *reads >= HOME_READS {
                        return Ok(None);
                    }
                    *reads += 1;
                    let Some(before) = self.home_tx(&txid).await? else {
                        return Ok(None);
                    };
                    if inconsistent(&before)
                        || !paid_before(tx, &before, deposit)
                        || !self.new_address(&address).await?
                    {
                        continue;
                    }
                    run.begins = Some(format!(
                        "this payment also spends the coin at {address}, a new address that received \
                         nothing else: the change of payment {txid}, put together the same way, which \
                         spends another such address alone on several others"
                    ));
                    return Ok(Some(run));
                }
                Ok(None)
            }
        }
    }

    /// What `home`, which gathers the change `c` with other coins, says of whose wallet it is.
    async fn home_says(
        &mut self,
        first: &UtxoTx,
        deposit: &ScriptType,
        run: &Run,
        c: &MaybeChange,
        home: &UtxoTx,
        reads: &mut usize,
    ) -> Result<Option<Home>, StopReason> {
        let mut own = run.own.clone();
        own.insert(c.address.clone());
        let Some(label) = self.home_named(home, &own, deposit) else {
            return Ok(None);
        };
        if self.names_another(&own, &label) {
            return Ok(None);
        }
        let mut payers: HashSet<Address> = HashSet::new();
        for txid in beside(home, &c.script_type, &own, &run.payments) {
            if *reads >= HOME_READS {
                return Ok(None);
            }
            *reads += 1;
            let Some(other) = self.home_tx(&txid).await? else {
                // The allowance is used up: that ends the search as the last reading does.
                *reads = HOME_READS;
                return Ok(None);
            };
            if !made_alike(first, &other) || self.names_another(other.input_addresses(), &label) {
                return Ok(None);
            }
            if counts(&other, home) && !other.input_addresses().iter().any(|a| own.contains(*a)) {
                payers.extend(other.input_addresses().into_iter().min().cloned());
            }
        }
        if payers.is_empty() || !self.new_address(&c.address).await? {
            return Ok(None);
        }
        let later = run.payments.len() - 1;
        let mut evidence: Vec<String> = run.begins.iter().cloned().collect();
        evidence.push(format!(
            "the change of {} went to {}, a new address that received nothing else",
            if later == 0 && first.txid != run.last.txid {
                format!("payment {}", run.last.txid)
            } else if later == 0 {
                "this payment".to_string()
            } else {
                format!(
                    "payment {}, the wallet's {later} payments later,",
                    run.last.txid
                )
            },
            c.address
        ));
        if later > 0 {
            evidence.push(format!(
                "those payments each spend only the change of the one before: {}",
                run.payments.join(", ")
            ));
        }
        evidence.push(format!(
            "payment {}, put together the same way, gathers that change with coins of {}",
            home.txid, label.address
        ));
        evidence.push(label_evidence(&label));
        evidence.push(format!(
            "it also gathers the change of {} other wallet addresses whose payments are put together \
             the same way, and no label beside them names anybody else",
            payers.len()
        ));
        evidence.push(
            "coins gathered in one payment belong to one wallet: likely the one that spent this coin"
                .into(),
        );
        Ok(Some(Home { label, evidence }))
    }

    /// A payment the rule reads: outside the trace's budget, and with an allowance of its own, so that
    /// the samples of the other rules do not run out through it. `None` where it is used up.
    pub(super) async fn home_tx(&mut self, txid: &str) -> Result<Option<UtxoTx>, StopReason> {
        let known = [&self.txs, &self.samples, &self.home_txs];
        if let Some(t) = known.iter().find_map(|m| m.get(txid)) {
            return Ok(Some(t.clone()));
        }
        if self.home_txs.len() as u32 >= self.config.max_txs.saturating_mul(HOME_BUDGETS) {
            return Ok(None);
        }
        let t = (self.provider.tx(txid).await).map_err(|e| unread(&e))?;
        self.home_txs.insert(txid.to_string(), t.clone());
        Ok(Some(t))
    }

    /// The one service the labels in `home` name, the wallet's `own` addresses left out: at least
    /// one is on an address of the deposit's type, and no label is anybody else's.
    pub(super) fn home_named(
        &self,
        home: &UtxoTx,
        own: &HashSet<Address>,
        deposit: &ScriptType,
    ) -> Option<Label> {
        let mut best: Option<Label> = None;
        let mut on_its_type = false;
        for i in &home.inputs {
            let Some(a) = i.address.as_ref().filter(|a| !own.contains(*a)) else {
                continue;
            };
            let Some(l) = self.spender_label(a).filter(|l| self.names_a_service(l)) else {
                continue;
            };
            on_its_type |= i.script_type.as_ref() == Some(deposit);
            match &best {
                Some(b) if b.claim.confidence() >= l.claim.confidence() => {}
                _ => best = Some(l),
            }
        }
        let from = home
            .input_addresses()
            .into_iter()
            .filter(|a| !own.contains(*a));
        best.filter(|l| on_its_type && !self.names_another(from, l))
    }

    /// Whether a label can name the wallet: a service's, sure enough to end a trace.
    fn names_a_service(&self, l: &Label) -> bool {
        self.stops_at(l)
            && !matches!(
                l.category,
                EntityCategory::Mixer | EntityCategory::MiningPool | EntityCategory::Sanctioned
            )
    }

    /// Whether a label of any level on one of `addresses` names somebody other than `label` does.
    pub(super) fn names_another<'a>(
        &self,
        addresses: impl IntoIterator<Item = &'a Address>,
        label: &Label,
    ) -> bool {
        (addresses.into_iter())
            .filter_map(|a| self.spender_label(a))
            .any(|l| !l.entity.eq_ignore_ascii_case(&label.entity))
    }

    /// Whether `address` ever received one payment only. False past the address checks' budget.
    pub(super) async fn new_address(&mut self, address: &Address) -> Result<bool, StopReason> {
        Ok(self.read_activity(address).await?
            && (self.summaries.get(address).and_then(Option::as_ref))
                .is_some_and(|s| s.received_outputs == 1))
    }
}

impl Run {
    /// The run with its next payment, which spends the change `c` alone.
    fn goes_on(&self, next: UtxoTx, c: MaybeChange) -> Run {
        let mut run = Run {
            payments: self.payments.clone(),
            own: self.own.clone(),
            change: Some(c.script_type),
            last: next,
            begins: self.begins.clone(),
        };
        run.payments.push(run.last.txid.clone());
        run.own.insert(c.address);
        run
    }
}

//! Which output of a payment is its change (TRACING.md §3.2): the rule on the transaction
//! alone and, where the trace asks for it, the score card beside it (ADR-0123).
//!
//! The card reads as little as decides it: where the outputs went first, then whether an
//! address paid was used before, and that only while the answer still depends on it.

use ct_core::{TxHabits, UtxoTx};
use ct_heuristics::btc::change_card::{Facts, facts, readable, with_card};
use ct_heuristics::btc::connect::joint;
use ct_heuristics::btc::{ChangeGuess, detect_change};
use ct_providers::ProviderError;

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
        let card = self.card(tx, alone.as_ref()).await.ok();
        let found = with_card(alone, card);
        self.changes.insert(tx.txid.clone(), found.clone());
        found
    }

    /// The card's facts of `tx`, each that `alone`'s answer with them depends on.
    async fn card(
        &mut self,
        tx: &UtxoTx,
        alone: Option<&ChangeGuess>,
    ) -> Result<[Facts; 2], ProviderError> {
        let mut found = [Facts::default(); 2];
        let mut spenders = [None, None];
        for (n, fact) in found.iter_mut().enumerate() {
            let spend = self.outspend(&tx.txid, n as u32).await?;
            spenders[n] = spend.spending_txid.filter(|_| spend.spent);
            let habits = match &spenders[n] {
                Some(id) => Some(self.habits_of(id).await?),
                None => None,
            };
            *fact = facts(tx, n, false, habits.as_ref());
        }
        // Whether the addresses are new, the output that leads first: without a new address
        // there the card is silent whatever the other is.
        let first = usize::from(found[1].points() >= found[0].points());
        for (k, n) in [first, 1 - first].into_iter().enumerate() {
            if !hangs_on(alone, found, n, k == 1) {
                continue;
            }
            found[n].new = self.is_new(tx, n, &spenders).await?;
        }
        Ok(found)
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

    /// Whether output `n`'s address was never paid and never spent before `tx`, whose outputs
    /// `spenders` spent.
    async fn is_new(
        &mut self,
        tx: &UtxoTx,
        n: usize,
        spenders: &[Option<String>; 2],
    ) -> Result<bool, ProviderError> {
        let address = tx.outputs[n].address.as_ref().expect("readable");
        let known = match self.summaries.get(address) {
            Some(Some(s)) => s.clone(),
            _ => self.provider.address_activity(address).await?,
        };
        if known.received_outputs == 1 || known.tx_count >= CHANGE_PAGE {
            return Ok(known.received_outputs == 1);
        }
        let uses = self.provider.address_uses(address).await?;
        // In the payment's own block, what spends one of its two outputs came after it.
        let at = tx.block.as_ref().expect("readable").height;
        let after = |id: &String| spenders.iter().flatten().any(|s| s == id);
        let before = |(id, height): &(String, u64)| {
            *id != tx.txid && (*height < at || *height == at && !after(id))
        };
        Ok(uses.len() < CHANGE_PAGE as usize && !uses.iter().any(before))
    }
}

/// Whether the answer can still depend on output `n`'s address being new, the other's
/// being settled or not.
fn hangs_on(alone: Option<&ChangeGuess>, found: [Facts; 2], n: usize, settled: bool) -> bool {
    let other = 1 - n;
    let answer = |mine: bool, theirs: bool| {
        let mut f = found;
        f[n].new = mine;
        f[other].new = theirs;
        with_card(alone.cloned(), Some(f)).map(|g| (g.output, g.confidence))
    };
    let theirs = found[other].new;
    let open = [theirs, !theirs];
    open[..if settled { 1 } else { 2 }]
        .iter()
        .any(|t| answer(false, *t) != answer(true, *t))
}

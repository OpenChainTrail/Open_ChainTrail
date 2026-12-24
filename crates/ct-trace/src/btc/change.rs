//! Which output of a payment is its change (TRACING.md §3.2): the rule on the transaction
//! alone and, where the trace asks for it, the score card beside it (ADR-0123).
//!
//! The card reads as little as decides it: where the outputs went first, then whether an
//! address paid was used before, and that only while the answer still depends on it.

use ct_core::UtxoTx;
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
        for (n, fact) in found.iter_mut().enumerate() {
            let spend = self.outspend(&tx.txid, n as u32).await?;
            let spender = match spend.spending_txid.filter(|_| spend.spent) {
                Some(id) => Some(self.looked_at(&id).await?),
                None => None,
            };
            *fact = facts(tx, n, false, spender.as_ref());
        }
        // Whether the addresses are new, the output that leads first: without a new address
        // there the card is silent whatever the other is.
        let first = usize::from(found[1].points() >= found[0].points());
        for (k, n) in [first, 1 - first].into_iter().enumerate() {
            if !hangs_on(alone, found, n, k == 1) {
                continue;
            }
            found[n].new = self.is_new(tx, n).await?;
        }
        Ok(found)
    }

    /// A transaction read only to compare it, outside the trace's budget.
    async fn looked_at(&mut self, txid: &str) -> Result<UtxoTx, ProviderError> {
        if let Some(t) = self.txs.get(txid).or_else(|| self.samples.get(txid)) {
            return Ok(t.clone());
        }
        if let Some(t) = self.compared.get(txid) {
            return Ok(t.clone());
        }
        let t = self.provider.tx(txid).await?;
        self.compared.insert(txid.to_string(), t.clone());
        Ok(t)
    }

    /// Whether output `n`'s address was never paid and never spent before `tx`.
    async fn is_new(&mut self, tx: &UtxoTx, n: usize) -> Result<bool, ProviderError> {
        let address = tx.outputs[n].address.as_ref().expect("readable");
        let known = match self.summaries.get(address) {
            Some(Some(s)) => s.clone(),
            _ => self.provider.address_activity(address).await?,
        };
        if known.received_outputs == 1 || known.tx_count >= CHANGE_PAGE {
            return Ok(known.received_outputs == 1);
        }
        let page = self.provider.address_txs(address, None).await?;
        Ok(page.len() < CHANGE_PAGE as usize && !page.iter().any(|t| before(tx, t)))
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

/// Whether `t`, on the page of an address `tx` pays, shows the address used before `tx`.
fn before(tx: &UtxoTx, t: &UtxoTx) -> bool {
    let height = |t: &UtxoTx| t.block.as_ref().map_or(u64::MAX, |b| b.height);
    let mut inputs = t.inputs.iter();
    let spends_it = inputs.any(|i| i.prev_txid.as_ref() == Some(&tx.txid));
    t.txid != tx.txid && (height(t) < height(tx) || height(t) == height(tx) && !spends_it)
}

//! Forward: a company that spends a customer's deposit alone on one other customer, named by where the
//! rest went (TRACING.md §3.4c, ADR-0198). What the payment must look like is
//! [`ct_heuristics::btc::change_home::rest`].

use std::collections::HashSet;

use ct_core::{Address, ScriptType, UtxoTx};
use ct_heuristics::btc::change_home::{HOME_ROUND_RUN, made_alike, rest, soon_after};
use ct_heuristics::btc::connect::joint_but_for_price;

use super::batches::unread;
use super::change_home::Home;
use super::{Tracer, inconsistent, label_evidence};
use crate::report::StopReason;

impl Tracer<'_> {
    /// The company whose coins gather the rest of `tx`, or of one of the payments out of it.
    pub(super) async fn rest_home(
        &mut self,
        tx: &UtxoTx,
        deposit: &ScriptType,
    ) -> Result<Option<Home>, StopReason> {
        let mut own: HashSet<Address> = tx.input_addresses().into_iter().cloned().collect();
        let mut run = vec![tx.clone()];
        while run.len() <= HOME_ROUND_RUN {
            let last = run.last().expect("begins with one");
            let Some((vout, change)) =
                rest(last).and_then(|o| Some((o.index as usize, o.address.clone()?)))
            else {
                return Ok(None);
            };
            let id = last.txid.clone();
            let spends = (self.spends_of(&id).await).map_err(|e| unread(&e))?;
            let Some(by) = (spends.get(vout))
                .filter(|s| s.spent)
                .and_then(|s| s.spending_txid.clone())
            else {
                return Ok(None);
            };
            let both = (spends.iter()).all(|s| s.spending_txid.as_ref() == Some(&by));
            let Some(next) = self.home_tx(&by).await? else {
                return Ok(None);
            };
            let last = run.last().expect("begins with one");
            if both
                || inconsistent(&next)
                || self.not_the_wallets(&next)
                || !made_alike(tx, &next)
                || !soon_after(last, &next)
            {
                return Ok(None);
            }
            own.insert(change.clone());
            if next.inputs.len() > 1 {
                return self
                    .rest_gathered(&run, &next, &change, &own, deposit)
                    .await;
            }
            if !self.new_address(&change).await? {
                return Ok(None);
            }
            run.push(next);
        }
        Ok(None)
    }

    /// What `home`, which gathers the rest at `change` with other coins, says of whose wallet it is.
    async fn rest_gathered(
        &mut self,
        run: &[UtxoTx],
        home: &UtxoTx,
        change: &Address,
        own: &HashSet<Address>,
        deposit: &ScriptType,
    ) -> Result<Option<Home>, StopReason> {
        if joint_but_for_price(home).is_some() {
            return Ok(None);
        }
        let Some(label) = self.home_named(home, own, deposit) else {
            return Ok(None);
        };
        if self.names_another(own, &label) || !self.new_address(change).await? {
            return Ok(None);
        }
        let mut evidence = vec![
            "this payment spends the coin alone: a round amount to one address, and the uneven rest to \
             a new address of the coin's own type, as change goes"
                .to_string(),
        ];
        if run.len() > 1 {
            let ids: Vec<&str> = run.iter().map(|t| t.txid.as_str()).collect();
            evidence.push(format!(
                "the wallet's next {} payments each spend only the rest of the one before in the same \
                 way: {}",
                run.len() - 1,
                ids.join(", ")
            ));
        }
        evidence.push(format!(
            "payment {}, put together the same way, gathers the rest at {change}, which received \
             nothing else, with coins of {}",
            home.txid, label.address
        ));
        evidence.push(label_evidence(&label));
        evidence.push(
            "coins gathered in one payment belong to one wallet: likely the one that spent this coin"
                .into(),
        );
        Ok(Some(Home { label, evidence }))
    }
}

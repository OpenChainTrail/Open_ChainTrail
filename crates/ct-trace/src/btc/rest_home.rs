//! Forward: a company that spends a customer's deposit alone on one other customer, named by where the
//! rest went (TRACING.md §3.4c, ADR-0198). What the payment must look like is in
//! [`ct_heuristics::btc::change_home`]: [`rest`] and [`rate_told`].

use std::collections::HashSet;

use ct_core::{Address, ScriptType, UtxoTx};
use ct_heuristics::btc::change_home::{
    HOME_RATE_GATHERS, HOME_ROUND_RUN, made_alike, rate_told, rest, same_rate, soon_after,
};
use ct_heuristics::btc::connect::joint_but_for_price;

use super::batches::unread;
use super::change_home::Home;
use super::{Tracer, inconsistent, label_evidence};
use crate::report::StopReason;

/// What tells which of two coins is the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Told {
    /// The other is a round amount.
    Amount,
    /// The payment that spends it pays the same fee rate.
    Rate,
}

/// Where one output of a payment went.
enum Way {
    /// On as the payer's change does: its address, and the payment that spends it.
    On(Address, UtxoTx),
    /// Not like that, or nowhere yet.
    Another,
    /// Past the allowance, so nothing can be said.
    Unread,
}

impl Tracer<'_> {
    /// The company whose coins gather the rest of `tx`, or of one of the payments out of it.
    pub(super) async fn rest_home(
        &mut self,
        tx: &UtxoTx,
        deposit: &ScriptType,
        told: Told,
    ) -> Result<Option<Home>, StopReason> {
        let mut own: HashSet<Address> = tx.input_addresses().into_iter().cloned().collect();
        let mut run = vec![tx.clone()];
        while run.len() <= HOME_ROUND_RUN {
            let last = run.last().expect("begins with one").clone();
            let outputs: Vec<usize> = match told {
                Told::Amount => rest(&last).iter().map(|o| o.index as usize).collect(),
                Told::Rate if rate_told(&last) => vec![0, 1],
                Told::Rate => Vec::new(),
            };
            let mut found = None;
            for vout in outputs {
                let way = match self.way_of_the_rest(tx, &last, vout, told).await? {
                    Way::On(change, next) => (change, next),
                    Way::Another => continue,
                    Way::Unread => return Ok(None),
                };
                // Both coins go on like change: neither can be told.
                if found.replace(way).is_some() {
                    return Ok(None);
                }
            }
            let Some((change, next)) = found else {
                return Ok(None);
            };
            if inconsistent(&next) || self.not_the_wallets(&next) || !soon_after(&last, &next) {
                return Ok(None);
            }
            own.insert(change.clone());
            if next.inputs.len() > 1 {
                return self
                    .rest_gathered(&run, &next, &change, &own, deposit, told)
                    .await;
            }
            if !self.new_address(&change).await? {
                return Ok(None);
            }
            run.push(next);
        }
        Ok(None)
    }

    /// Whether output `vout` of `last` goes on as the change of the wallet that made `first` and `last`
    /// does.
    async fn way_of_the_rest(
        &mut self,
        first: &UtxoTx,
        last: &UtxoTx,
        vout: usize,
        told: Told,
    ) -> Result<Way, StopReason> {
        let by_rate = told == Told::Rate;
        let o = &last.outputs[vout];
        let Some(change) = o.address.clone() else {
            return Ok(Way::Another);
        };
        if by_rate && last.inputs[0].script_type.as_ref() != Some(&o.script_type) {
            return Ok(Way::Another);
        }
        let spends = (self.spends_of(&last.txid).await).map_err(|e| unread(&e))?;
        let Some(by) = (spends.get(vout))
            .filter(|s| s.spent)
            .and_then(|s| s.spending_txid.clone())
        else {
            return Ok(Way::Another);
        };
        let both = (spends.iter()).all(|s| s.spending_txid.as_ref() == Some(&by));
        let Some(next) = self.home_tx(&by).await? else {
            return Ok(Way::Unread);
        };
        if both || !made_alike(first, &next) {
            return Ok(Way::Another);
        }
        if by_rate && (!same_rate(last, &next) || !self.new_address(&change).await?) {
            return Ok(Way::Another);
        }
        Ok(Way::On(change, next))
    }

    /// What `home`, which gathers the rest at `change` with other coins, says of whose wallet it is.
    async fn rest_gathered(
        &mut self,
        run: &[UtxoTx],
        home: &UtxoTx,
        change: &Address,
        own: &HashSet<Address>,
        deposit: &ScriptType,
        told: Told,
    ) -> Result<Option<Home>, StopReason> {
        let sweep = told == Told::Rate && home.inputs.len() > HOME_RATE_GATHERS;
        if sweep || joint_but_for_price(home).is_some() {
            return Ok(None);
        }
        let Some(label) = self.home_named(home, own, deposit) else {
            return Ok(None);
        };
        if self.names_another(own, &label) || !self.new_address(change).await? {
            return Ok(None);
        }
        let mut evidence = vec![
            match told {
                Told::Amount => {
                    "this payment spends the coin alone: a round amount to one address, and the uneven \
                     rest to a new address of the coin's own type, as change goes"
                }
                Told::Rate => {
                    "this payment spends the coin alone on two addresses, and only one goes on like the \
                     wallet's change: a new address of the coin's own type, spent next in a payment put \
                     together the same way at the same fee rate"
                }
            }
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

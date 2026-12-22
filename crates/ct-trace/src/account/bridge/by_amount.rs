//! Records that name no depositor (Hop, Synapse: ADR-0031, ADR-0032), paired by amount.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{AccountTx, Address, BridgeDeposit, Transfer};

use crate::account::report::Wrap;

/// What pairing by amount reads (ADR-0031, ADR-0032): the transaction, the bridge entity's
/// records in it, and which addresses are the entity's contracts.
pub(super) struct Entity<'a> {
    pub(super) tx: &'a AccountTx,
    pub(super) name: &'a str,
    pub(super) records: &'a [&'a BridgeDeposit],
    pub(super) same: &'a dyn Fn(&Address) -> bool,
}

impl<'a> Entity<'a> {
    /// The entity's records of `token` that cover `k` (the amount with its stated fee), when
    /// they can be paired by amount: none names a depositor, and each states its fee.
    pub(super) fn unnamed(
        &self,
        token: &Option<Address>,
        k: u128,
    ) -> Result<Vec<&'a BridgeDeposit>, String> {
        let records: Vec<&BridgeDeposit> = self
            .records
            .iter()
            .copied()
            .filter(|d| d.token == *token && d.fee.covers(d.amount, k))
            .collect();
        if records
            .iter()
            .any(|d| d.depositor.is_none() && d.fee.unstated)
        {
            return Err(format!(
                "a record of {} names neither the depositor nor the fee: which transfer paid \
                 it is not shown",
                self.name
            ));
        }
        if records.iter().any(|d| d.depositor.is_some()) {
            return Err(format!(
                "{} recorded deposits of this amount of the asset in the transaction that name \
                 the depositor and others that do not: which is this transfer's is not shown",
                self.name
            ));
        }
        Ok(records)
    }

    /// The transaction's transfers of `token`, of amount `k`, into the entity's contracts
    /// from an address that is not one of them.
    pub(super) fn into(&self, token: &Option<Address>, k: u128) -> Vec<&'a Transfer> {
        let same = self.same;
        self.tx
            .transfers
            .iter()
            .filter(|t| {
                t.asset.contract == *token && t.amount.raw == k && same(&t.to) && !same(&t.from)
            })
            .collect()
    }

    /// Why the entity's contracts are not seen to pass on what they took of `token` in the
    /// transaction (ADR-0032 point 2), if they are not. Its recording contracts (those that
    /// made its records of `token`) each received, amount for amount, what their records of it
    /// take (amount and stated fee), and sent none of it to its contracts; each of its other
    /// contracts passed on what it received, in order: each transfer out is of an amount it
    /// received earlier in the transaction and had not yet passed on, and it kept nothing.
    /// Order is the transaction's own (log index for tokens and WETH's wraps, call order for
    /// ether). A transfer to itself moves nothing and is not counted (as the trace skips it).
    /// Followed back, every record's amount then came from its own transfer into the entity
    /// from outside it.
    pub(super) fn passes_on(&self, token: &Option<Address>) -> Result<(), String> {
        let same = self.same;
        let name = self.name;
        let mut moves: Vec<&Transfer> = self
            .tx
            .transfers
            .iter()
            .filter(|t| {
                t.asset.contract == *token && t.from != t.to && (same(&t.from) || same(&t.to))
            })
            .collect();
        moves.sort_by_key(|t| t.index);
        let recording: BTreeSet<&Address> = self
            .records
            .iter()
            .filter(|d| d.token == *token)
            .map(|d| &d.contract)
            .collect();
        if let Some(t) = moves
            .iter()
            .find(|t| recording.contains(&t.from) && same(&t.to))
        {
            return Err(format!(
                "{name}'s contract {}, which made a record of the asset, sent some of it to its \
                 contract {} in the transaction: what paid the records is not shown",
                t.from, t.to
            ));
        }
        for c in &recording {
            let mut owed = Vec::new();
            for d in self
                .records
                .iter()
                .filter(|d| d.contract == **c && d.token == *token)
            {
                let take = d.amount.checked_add(d.fee.stated.unwrap_or(0));
                match take.filter(|_| !d.fee.unstated) {
                    Some(x) => owed.push(x),
                    None => {
                        return Err(format!(
                            "{name}'s contract {c} made a record of the asset that does not \
                             state what it took: what paid its records is not shown"
                        ));
                    }
                }
            }
            let mut paid: Vec<u128> = moves
                .iter()
                .filter(|t| t.to == **c)
                .map(|t| t.amount.raw)
                .collect();
            owed.sort_unstable();
            paid.sort_unstable();
            if owed != paid {
                return Err(format!(
                    "{name}'s contract {c} made {} record(s) of the asset and received {} \
                     transfer(s) of it in the transaction, not one of each record's amount: what \
                     paid its records is not shown",
                    owed.len(),
                    paid.len()
                ));
            }
        }
        let mut held: BTreeMap<&Address, Vec<u128>> = BTreeMap::new();
        for t in &moves {
            if same(&t.from) && !recording.contains(&t.from) {
                let h = held.entry(&t.from).or_default();
                match h.iter().position(|a| *a == t.amount.raw) {
                    Some(i) => {
                        h.swap_remove(i);
                    }
                    None => {
                        return Err(format!(
                            "{name}'s contract {}, which made no record of the asset, did not \
                             pass on what it received of it: it sent an amount it had not \
                             received before in the transaction (from a balance it held): what \
                             paid the records is not shown",
                            t.from
                        ));
                    }
                }
            }
            if same(&t.to) && !recording.contains(&t.to) {
                held.entry(&t.to).or_default().push(t.amount.raw);
            }
        }
        if let Some((c, _)) = held.iter().find(|(_, h)| !h.is_empty()) {
            return Err(format!(
                "{name}'s contract {c}, which made no record of the asset, did not pass on all it \
                 received of it in the transaction: what paid the records is not shown"
            ));
        }
        Ok(())
    }

    /// The entity's records of the asset (`token`) that a transfer of `k` from `from` to its
    /// contract `bridge` could have paid, paired by amount (ADR-0031, ADR-0032 point 2).
    pub(super) fn by_amount(
        &self,
        from: &Address,
        bridge: &Address,
        token: &Option<Address>,
        k: u128,
    ) -> Result<Vec<&'a BridgeDeposit>, String> {
        let records = self.unnamed(token, k)?;
        let chain = self.tx.chain.display_name();
        if token.is_none() && self.tx.internal_unlisted {
            return Err(format!(
                "{}'s record does not name the depositor, and the source lists no ether moved \
                 by contracts on {chain}: how many transfers of the amount went into it is not \
                 known",
                self.name
            ));
        }
        let into = self.into(token, k);
        if !into.iter().any(|t| t.from == *from && t.to == *bridge) {
            return Err(format!(
                "{}'s record does not name the depositor, and this transfer is not among the \
                 transaction's transfers of the asset into it from outside it",
                self.name
            ));
        }
        if into.len() != records.len() {
            return Err(format!(
                "{} recorded {} deposit(s) of this amount of the asset in the transaction, not \
                 naming the depositor, and the transaction made {} transfer(s) of that amount \
                 into it from outside it: a record that does not name the depositor is paired \
                 with a transfer only when there are as many of each",
                self.name,
                records.len(),
                into.len()
            ));
        }
        self.passes_on(token)?;
        Ok(records)
    }

    /// The entity's records of WETH that a transfer of `k` ether from `from` to its contract
    /// `bridge` paid once its contracts wrapped it (ADR-0032 point 3), and the wrap.
    pub(super) fn wrapped(
        &self,
        from: &Address,
        bridge: &Address,
        weth: &Address,
        k: u128,
    ) -> Result<(Vec<&'a BridgeDeposit>, Wrap), String> {
        let same = self.same;
        let token = Some(weth.clone());
        let records = self.unnamed(&token, k)?;
        let name = self.name;
        if self.tx.internal_unlisted {
            return Err(format!(
                "{name}'s record is of WETH and does not name the depositor, and the source \
                 lists no ether moved by contracts on {}: whether its contracts wrapped this \
                 ether is not known",
                self.tx.chain.display_name()
            ));
        }
        if same(weth) {
            return Err(format!(
                "{name}'s record is of WETH, and the WETH contract is labelled as one of its \
                 contracts: not paired"
            ));
        }
        let ether = self.into(&None, k);
        if !ether.iter().any(|t| t.from == *from && t.to == *bridge) {
            return Err(format!(
                "{name}'s record is of WETH and does not name the depositor, and this transfer \
                 is not among the transaction's transfers of ether into it from outside it"
            ));
        }
        // WETH9's `Deposit(dst, wad)`, which the reader lists as WETH moved from the WETH
        // contract to `dst` (it never sends WETH of its own).
        let wraps: Vec<&Transfer> = self
            .tx
            .transfers
            .iter()
            .filter(|t| {
                t.asset.contract == token && t.from == *weth && t.amount.raw == k && same(&t.to)
            })
            .collect();
        if wraps.len() != ether.len() {
            return Err(format!(
                "{name}'s record is of WETH, and its contracts were credited {} wrap(s) of this \
                 amount of ether in the transaction, which made {} transfer(s) of that amount \
                 of ether into it from outside it: ether is paired with a wrap only when there \
                 are as many of each",
                wraps.len(),
                ether.len()
            ));
        }
        // WETH9's `deposit` credits its caller exactly the ether it is paid in that call. The
        // ether a credited contract paid is followed back to the traced transfer only as an
        // intermediary's (`passes_on`), which a contract recording ether is not.
        for c in wraps.iter().map(|t| &t.to).collect::<BTreeSet<_>>() {
            if self
                .records
                .iter()
                .any(|d| d.token.is_none() && d.contract == *c)
            {
                return Err(format!(
                    "{name}'s contract {c} was credited a wrap of this amount and also recorded \
                     a deposit of ether in the transaction: whether the ether it wrapped is this \
                     transfer's is not shown"
                ));
            }
            let credited = wraps.iter().filter(|t| t.to == *c).count();
            let paid = self
                .tx
                .transfers
                .iter()
                .filter(|t| {
                    t.asset.contract.is_none() && t.from == *c && t.to == *weth && t.amount.raw == k
                })
                .count();
            if paid < credited {
                return Err(format!(
                    "{name}'s contract {c} was credited {credited} wrap(s) of this amount and \
                     paid the WETH contract {paid} transfer(s) of that amount of ether in the \
                     transaction: what it wrapped is not shown"
                ));
            }
        }
        self.passes_on(&None)?;
        let into = self.into(&token, k);
        if into.len() != records.len() {
            return Err(format!(
                "{name} recorded {} deposit(s) of this amount of WETH in the transaction, not \
                 naming the depositor, and the transaction made {} transfer(s) of that amount \
                 of WETH into it from outside it (its wraps among them): a record that does \
                 not name the depositor is paired only when there are as many of each",
                records.len(),
                into.len()
            ));
        }
        self.passes_on(&token)?;
        let first = wraps[0];
        Ok((
            records,
            Wrap {
                weth: weth.clone(),
                index: first.index,
                credited: first.to.clone(),
                others: (wraps.len() - 1) as u32,
                returned: None,
                message_fee: None,
            },
        ))
    }
}

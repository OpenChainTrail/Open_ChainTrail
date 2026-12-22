//! Wormhole's token bridge (ADR-0033): records that name their caller, and ether by the split its
//! code makes of what it is paid.

use std::collections::BTreeSet;

use ct_core::{Address, BridgeDeposit, BridgeProtocol, Transfer};

use crate::account::report::Wrap;

use super::by_amount::Entity;

/// A record of Wormhole's token bridge (ADR-0033).
pub(super) fn is_wormhole(d: &BridgeDeposit) -> bool {
    matches!(
        d.protocol,
        BridgeProtocol::Wormhole | BridgeProtocol::WormholeWithPayload
    )
}

/// Wormhole's units are 10^10 wei of ether (8 decimals): its token bridge sends the rest of
/// the ether it is paid back to its caller (ADR-0033).
const WORMHOLE_UNIT_WEI: u128 = 10_000_000_000;

/// The split of `a` wei paid into the token bridge at a message fee of `f`: (sent back, wrapped),
/// or `None` for too little to wrap (ether of exactly the fee is told apart before it).
fn split(a: u128, f: u128) -> Option<(u128, u128)> {
    let net = a.checked_sub(f)?;
    let r = net % WORMHOLE_UNIT_WEI;
    (net > r).then_some((r, net - r))
}

impl<'a> Entity<'a> {
    /// Wormhole's records of `token` that name their depositor (`TransferWithPayload`, ADR-0033)
    /// which a transfer of `k` from `from` to the entity's contract `bridge` could have paid:
    /// those naming `from`, only when `from`'s transfers of that amount of the asset into the
    /// entity from outside it are as many, every record of that amount names its depositor, the
    /// transaction's transfers of the amount into the entity are as many as its records of it,
    /// and its contracts pass on what they took (exact intake).
    pub(super) fn named(
        &self,
        from: &Address,
        bridge: &Address,
        token: &Option<Address>,
        k: u128,
    ) -> Result<Vec<&'a BridgeDeposit>, String> {
        let name = self.name;
        let records: Vec<&BridgeDeposit> = self
            .records
            .iter()
            .copied()
            .filter(|d| d.token == *token && d.fee.covers(d.amount, k))
            .collect();
        if records.iter().any(|d| d.depositor.is_none()) {
            return Err(format!(
                "{name} recorded deposits of this amount of the asset in the transaction that name \
                 the depositor and others that do not: which is this transfer's is not shown"
            ));
        }
        let mine: Vec<&BridgeDeposit> = records
            .iter()
            .copied()
            .filter(|d| d.depositor.as_ref() == Some(from))
            .collect();
        let into = self.into(token, k);
        if !into.iter().any(|t| t.from == *from && t.to == *bridge) {
            return Err(format!(
                "this transfer is not among the transaction's transfers of the asset into {name} \
                 from outside it"
            ));
        }
        let own = into.iter().filter(|t| t.from == *from).count();
        if own != mine.len() {
            return Err(format!(
                "{name} recorded {} deposit(s) of this amount of the asset naming this sender as \
                 its depositor, and the sender made {own} transfer(s) of that amount into it in \
                 the transaction: a record is paired with a transfer only when there are as many \
                 of each",
                mine.len()
            ));
        }
        if into.len() != records.len() {
            return Err(format!(
                "{name} recorded {} deposit(s) of this amount of the asset in the transaction, and \
                 the transaction made {} transfer(s) of that amount into it from outside it: a \
                 record is paired with a transfer only when there are as many of each",
                records.len(),
                into.len()
            ));
        }
        self.passes_on(token)?;
        Ok(mine)
    }

    /// Wormhole's records of WETH that a transfer of `k` ether from `from` to its token bridge
    /// `bridge` paid (ADR-0033), and the wrap. The token bridge's code takes the core's message
    /// fee `f` (read from the core at the block) out of the ether it is paid, sends the part of
    /// the rest below Wormhole's units back to its caller, wraps the rest, `w`, as WETH and
    /// records that; ether of exactly `f` is the fee alone, passed on to the core. Paired only
    /// when every move of ether into and out of the token bridge in the transaction is one of
    /// those its code makes for the ether paid into it (whatever their order), WETH credited the
    /// token bridge exactly the wraps that calls for, and the records of `w` of WETH are paired
    /// as other records are: by depositor for those that name it, else by amount.
    pub(super) fn wormhole_ether(
        &self,
        from: &Address,
        bridge: &Address,
        weth: &Address,
        k: u128,
    ) -> Result<(Vec<&'a BridgeDeposit>, Wrap), String> {
        let name = self.name;
        let wormhole: Vec<&BridgeDeposit> = self
            .records
            .iter()
            .copied()
            .filter(|d| is_wormhole(d))
            .collect();
        let tb = self.token_bridge(&wormhole, bridge, weth)?;
        let (core, f) = self.message_fee(&wormhole)?;
        let moves: Vec<&Transfer> = self
            .tx
            .transfers
            .iter()
            .filter(|t| {
                t.asset.contract.is_none() && t.from != t.to && (t.from == *tb || t.to == *tb)
            })
            .collect();
        let wraps = self.wraps_made(tb, weth, &core, f, &moves)?;
        let credits = self.wraps_credited(tb, weth, wraps)?;
        // Every transfer into the token bridge was split above, so this one, once among them,
        // is either the fee alone or split, and its wrap was credited.
        if !moves
            .iter()
            .any(|t| t.from == *from && t.to == *tb && t.amount.raw == k)
        {
            return Err(format!(
                "this transfer is not among the transaction's transfers of ether into {name}'s \
                 token bridge: not paired"
            ));
        }
        if f > 0 && k == f {
            return Err(format!(
                "this ether is the message fee of {name}'s core contract at the block ({f} wei, \
                 read from it), which the token bridge passed on to the core, as it does with a \
                 message it publishes: not a deposit"
            ));
        }
        let (r, w) = split(k, f).expect("each ether paid into the token bridge is split above");
        let paired = self.records_of_wrap(&wormhole, from, tb, weth, f, (r, w))?;
        let mine: Vec<&&Transfer> = credits.iter().filter(|t| t.amount.raw == w).collect();
        let first = mine
            .iter()
            .min_by_key(|t| t.index)
            .expect("this transfer's wrap of w is among the credits, checked above");
        Ok((
            paired,
            Wrap {
                weth: weth.clone(),
                index: first.index,
                credited: tb.clone(),
                others: (mine.len() - 1) as u32,
                returned: (r > 0).then_some(r),
                message_fee: (f > 0).then_some(f),
            },
        ))
    }

    /// The token bridge that made every one of `wormhole` (the entity's records in the
    /// transaction), when the traced ether went to it and its moves of ether and WETH are known.
    fn token_bridge(
        &self,
        wormhole: &[&'a BridgeDeposit],
        bridge: &Address,
        weth: &Address,
    ) -> Result<&'a Address, String> {
        let name = self.name;
        let same = self.same;
        let chain = self.tx.chain.display_name();
        let tb = &wormhole[0].contract;
        if wormhole.iter().any(|d| d.contract != *tb) {
            return Err(format!(
                "{name}'s records in the transaction were made by more than one contract: not \
                 paired"
            ));
        }
        if bridge != tb {
            return Err(format!(
                "{name}'s records are its token bridge's ({tb}), which wraps the ether paid into \
                 it; this ether went to {bridge}, another of its contracts: not paired"
            ));
        }
        if self.tx.internal_unlisted {
            return Err(format!(
                "the source lists no ether moved by contracts on {chain}: whether {name}'s token \
                 bridge wrapped this ether is not known"
            ));
        }
        if same(weth) {
            return Err(format!(
                "{name}'s records are of WETH, and the WETH contract is labelled as one of its \
                 contracts: not paired"
            ));
        }
        Ok(tb)
    }

    /// Wormhole's core contract and its message fee, read the same for every record.
    fn message_fee(&self, wormhole: &[&BridgeDeposit]) -> Result<(Address, u128), String> {
        let name = self.name;
        let fees: BTreeSet<Option<u128>> = wormhole
            .iter()
            .map(|d| d.wormhole.as_ref().and_then(|w| w.message_fee))
            .collect();
        let fees: Vec<Option<u128>> = fees.into_iter().collect();
        let (Some(core), [Some(f)]) = (wormhole[0].relay.clone(), &fees[..]) else {
            return Err(format!(
                "the message fee of {name}'s core contract at the block was not read the same \
                 before the block and after it: how much of the ether the token bridge passed \
                 on to it is not known"
            ));
        };
        Ok((core, *f))
    }

    /// The amounts the token bridge `tb` wrapped, one for each ether paid into it that is not the
    /// message fee `f` alone, when all of `moves` (every move of ether into and out of it in the
    /// transaction) are those its code makes for the ether paid into it.
    fn wraps_made(
        &self,
        tb: &Address,
        weth: &Address,
        core: &Address,
        f: u128,
        moves: &[&Transfer],
    ) -> Result<Vec<u128>, String> {
        let name = self.name;
        let same = self.same;
        let mut expected: Vec<(&Address, u128)> = Vec::new();
        let mut wraps: Vec<u128> = Vec::new();
        for t in moves.iter().filter(|t| t.to == *tb) {
            if same(&t.from) {
                return Err(format!(
                    "{name}'s contract {} sent ether to its token bridge in the transaction: how \
                     the token bridge's ether was used is not shown",
                    t.from
                ));
            }
            let a = t.amount.raw;
            if f > 0 && a == f {
                expected.push((core, f));
                continue;
            }
            let Some((r, w)) = split(a, f) else {
                return Err(format!(
                    "{name}'s token bridge was paid {a} wei by {} in the transaction, which it \
                     does not wrap (not more than one of Wormhole's units, 10^10 wei, beyond the \
                     core's message fee of {f} wei): how its ether was used is not shown",
                    t.from
                ));
            };
            if r > 0 {
                expected.push((&t.from, r));
            }
            expected.push((weth, w));
            if f > 0 {
                expected.push((core, f));
            }
            wraps.push(w);
        }
        let mut sent: Vec<(&Address, u128)> = moves
            .iter()
            .filter(|t| t.from == *tb)
            .map(|t| (&t.to, t.amount.raw))
            .collect();
        expected.sort_unstable();
        sent.sort_unstable();
        if expected != sent {
            return Err(format!(
                "{name}'s token bridge's moves of ether in the transaction are not those its code \
                 makes for the ether paid into it (to each caller the part below Wormhole's \
                 units of 10^10 wei, the core's message fee of {f} wei to the core, the rest to \
                 WETH): how its ether was used is not shown"
            ));
        }
        Ok(wraps)
    }

    /// The wraps WETH credited the entity's contracts, when they are the token bridge's alone and
    /// of exactly the amounts `wraps`.
    fn wraps_credited(
        &self,
        tb: &Address,
        weth: &Address,
        mut wraps: Vec<u128>,
    ) -> Result<Vec<&'a Transfer>, String> {
        let name = self.name;
        let same = self.same;
        // WETH9's `Deposit(dst, wad)`, which the reader lists as WETH moved from the WETH
        // contract to `dst` (it never sends WETH of its own).
        let token = Some(weth.clone());
        let credits: Vec<&Transfer> = self
            .tx
            .transfers
            .iter()
            .filter(|t| t.asset.contract == token && t.from == *weth && same(&t.to))
            .collect();
        let mut credited: Vec<u128> = credits.iter().map(|t| t.amount.raw).collect();
        credited.sort_unstable();
        wraps.sort_unstable();
        if credited != wraps || credits.iter().any(|t| t.to != *tb) {
            return Err(format!(
                "{name}'s contracts were credited {} wrap(s) by WETH in the transaction, not the \
                 {} its token bridge's code makes of the ether paid into it, of the same amounts: \
                 what it wrapped is not shown",
                credits.len(),
                wraps.len()
            ));
        }
        Ok(credits)
    }

    /// The entity's records of the wrap of `w` wei that the token bridge made of ether from
    /// `from`, sending `r` back: by depositor for those that name it, else by amount.
    fn records_of_wrap(
        &self,
        wormhole: &[&'a BridgeDeposit],
        from: &Address,
        tb: &Address,
        weth: &Address,
        f: u128,
        (r, w): (u128, u128),
    ) -> Result<Vec<&'a BridgeDeposit>, String> {
        let name = self.name;
        let token = Some(weth.clone());
        let records: Vec<&BridgeDeposit> = wormhole
            .iter()
            .copied()
            .filter(|d| d.token == token && d.fee.covers(d.amount, w))
            .collect();
        let wrapped = if r > 0 {
            format!("{name}'s token bridge sent {r} wei of this ether back and wrapped {w} wei")
        } else {
            format!("{name}'s token bridge wrapped {w} wei of this ether")
        };
        if records.is_empty() {
            return Err(format!(
                "{wrapped} as WETH, and none of its records in the transaction is of that amount \
                 of WETH (with its fee)"
            ));
        }
        let into = self.into(&token, w);
        let paired = if records.iter().any(|d| d.depositor.is_some()) {
            if records.iter().any(|d| d.depositor.is_none()) {
                return Err(format!(
                    "{wrapped} as WETH, and {name} recorded deposits of that amount of WETH that \
                     name the depositor and others that do not: which is this transfer's is not \
                     shown"
                ));
            }
            let mine: Vec<&BridgeDeposit> = records
                .iter()
                .copied()
                .filter(|d| d.depositor.as_ref() == Some(from))
                .collect();
            let wrapped_for = self
                .tx
                .transfers
                .iter()
                .filter(|t| {
                    t.asset.contract.is_none()
                        && t.from == *from
                        && t.to == *tb
                        && split(t.amount.raw, f).map(|s| s.1) == Some(w)
                })
                .count();
            let own = into.iter().filter(|t| t.from == *from).count() + wrapped_for;
            if own != mine.len() {
                return Err(format!(
                    "{wrapped} as WETH, and {name} recorded {} deposit(s) of that amount of WETH \
                     naming this sender as its depositor, which paid it {own} such amount(s) of \
                     ether or WETH in the transaction: a record is paired only when there are as \
                     many of each",
                    mine.len()
                ));
            }
            mine
        } else {
            records.clone()
        };
        if into.len() != records.len() {
            return Err(format!(
                "{wrapped} as WETH, and {name} recorded {} deposit(s) of that amount of WETH in \
                 the transaction, which made {} transfer(s) of that amount of WETH into it from \
                 outside it (its wraps among them): a record is paired only when there are as \
                 many of each",
                records.len(),
                into.len()
            ));
        }
        self.passes_on(&token)?;
        Ok(paired)
    }
}

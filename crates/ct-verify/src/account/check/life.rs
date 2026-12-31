//! A token's history on Tron, checked by the wallet's whole life (ADR-0179): no second company lists it
//! without a key, but everything that ever came in, less everything that went out, must be what the
//! token's contract says the wallet holds now. A list for which that holds lacks no transfer (but for
//! some that add up to nothing, or to what the token changed by itself), and the history the trace read must hold its part of it.

use std::collections::{BTreeMap, BTreeSet};

use crate::account::facts::{FactSource, LifeRow, Span};
use crate::account::tron::TRONGRID_NODE;

use super::claims::{MoveKey, kind_name};
use super::histories::History;
use super::history_check::CONFIRM_AT_MOST;
use super::missing::Missing;

/// Transfers of a token a wallet may have for its whole life to be read: 50 pages.
pub(super) const LIFE_AT_MOST: usize = 10_000;

/// What a wallet's whole life says of a history.
pub(super) enum Life {
    /// No source has both parts.
    NoSource,
    /// The whole list, proved: how, in words, and what of it the history lacks up to the block it
    /// was complete to, and after it.
    Read {
        how: String,
        missing: Missing<'static>,
        after: Missing<'static>,
    },
    /// Not checked, and why.
    Unchecked(String),
}

/// What the rows sum to: in, less out. `None` where the amounts are too large to add up.
fn net(rows: &[LifeRow], address: &str) -> Option<i128> {
    rows.iter().try_fold(0i128, |sum, r| {
        match (r.m.from == address, r.m.to == address) {
            (false, true) => sum.checked_add(i128::try_from(r.m.amount).ok()?),
            (true, false) => sum.checked_sub(i128::try_from(r.m.amount).ok()?),
            _ => Some(sum),
        }
    })
}

/// The history `h` of a token against the wallet's whole list of it, itself held against what the
/// contract says at a node of another company.
pub(super) async fn check_life(h: &History, sources: &[&dyn FactSource], span: Span) -> Life {
    let Some(token) = h.token.as_deref() else {
        return Life::NoSource;
    };
    let address = h.address.as_str();
    let mut why = Vec::new();
    let mut lister = None;
    let mut rows = Vec::new();
    for s in sources {
        match s.token_life(address, token, LIFE_AT_MOST).await {
            Ok(Some(r)) => {
                (lister, rows) = (Some(*s), r);
                break;
            }
            Ok(None) => {
                return Life::Unchecked(format!(
                    "its whole history of {token} cannot be checked: more than {LIFE_AT_MOST} transfers, too many to add up; each payment the trace read of it is checked on its own"
                ));
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => why.push(e.to_string()),
        }
    }
    let Some(lister) = lister else {
        return if why.is_empty() {
            Life::NoSource
        } else {
            Life::Unchecked(format!(
                "its whole history of {token} not checked: {}",
                why.join("; ")
            ))
        };
    };
    let mut held = None;
    for s in sources.iter().filter(|s| s.name() != TRONGRID_NODE) {
        match s.token_balance_now(address, token).await {
            Ok(b) => {
                held = Some((*s, b));
                break;
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => why.push(e.to_string()),
        }
    }
    let Some((node, mut balance)) = held else {
        return if why.is_empty() {
            Life::NoSource
        } else {
            Life::Unchecked(format!(
                "its whole history of {token} not checked: {}",
                why.join("; ")
            ))
        };
    };
    // A payment between the two questions is in one of them only: asked once more.
    if net(&rows, address).is_none_or(|sum| i128::try_from(balance) != Ok(sum))
        && let (Ok(Some(r)), Ok(b)) = (
            lister.token_life(address, token, LIFE_AT_MOST).await,
            node.token_balance_now(address, token).await,
        )
    {
        (rows, balance) = (r, b);
    }
    let Some(sum) = net(&rows, address) else {
        return Life::Unchecked(format!(
            "its whole history of {token} cannot be checked: its amounts are too large to add up"
        ));
    };
    if i128::try_from(balance) != Ok(sum) {
        return Life::Unchecked(format!(
            "its whole history of {token} is not confirmed by {}: the wallet holds {balance}, its {} transfers add up to {sum} (a token that charges on transfer or changes balances by itself can explain a difference)",
            node.name(),
            rows.len()
        ));
    }
    // Blocks by their times: a list of a token names none. The first block there is has no time.
    let ends: BTreeSet<u64> = [h.first, h.reach, span.to_block]
        .into_iter()
        .filter(|b| *b > 0)
        .collect();
    let times = match node.block_times(&ends).await {
        Ok(t) => t,
        Err(e) => return Life::Unchecked(format!("its whole history of {token} not checked: {e}")),
    };
    let at = |b: u64| times.get(&b).copied().unwrap_or(0);
    let (from, reach, end) = (at(h.first), at(h.reach), at(span.to_block));
    let missing = lacking(h, node, &rows, |t| from <= t && t <= reach).await;
    let after = lacking(h, node, &rows, |t| reach < t && t <= end).await;
    Life::Read {
        how: format!(
            "its history of {token} (blocks {} to {}) checked by the wallet's whole life: all its {} transfers add up to what the token's contract says it holds now ({}), so none is missing, unless the missing ones add up to nothing or the token changed the balance by itself",
            h.first,
            h.reach,
            rows.len(),
            node.name()
        ),
        missing,
        after,
    }
}

/// The rows at the times `within` keeps that the history does not hold, the first few with their
/// blocks as `node` gives them (else the history's last).
async fn lacking(
    h: &History,
    node: &dyn FactSource,
    rows: &[LifeRow],
    within: impl Fn(u64) -> bool,
) -> Missing<'static> {
    let mut need: BTreeMap<MoveKey, usize> = BTreeMap::new();
    for r in rows.iter().filter(|r| within(r.time) && r.m.amount > 0) {
        let m = &r.m;
        let key = (
            r.tx_hash.clone(),
            kind_name(&m.kind),
            m.from.clone(),
            m.to.clone(),
            m.token.clone(),
            m.amount,
        );
        *need.entry(key).or_default() += 1;
    }
    let mut moves = Vec::new();
    for (k, n) in need {
        let held = h.items.get(&k).copied().unwrap_or(0);
        if held >= n {
            continue;
        }
        let block = if moves.len() < CONFIRM_AT_MOST {
            node.tx(&k.0, None)
                .await
                .ok()
                .flatten()
                .map(|f| f.block_height)
        } else {
            None
        };
        moves.push((k, block.unwrap_or(h.reach), held));
    }
    Missing {
        moves,
        fees: Vec::new(),
        unaddressed: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::facts::Move;
    use ct_core::TransferKind;

    /// Amounts too large to add up give no sum, and not one cut short that could match.
    #[test]
    fn amounts_too_large_give_no_sum() {
        let row = |from: &str, to: &str, amount| LifeRow {
            tx_hash: "h".into(),
            time: 1,
            m: Move {
                kind: TransferKind::Token,
                from: from.into(),
                to: to.into(),
                token: Some("t".into()),
                amount,
            },
        };
        let most = i128::MAX as u128;
        assert_eq!(net(&[row("b", "a", 5), row("a", "b", 3)], "a"), Some(2));
        assert_eq!(
            net(&[row("b", "a", most + 1), row("a", "b", most)], "a"),
            None
        );
        assert_eq!(net(&[row("b", "a", most), row("b", "a", 1)], "a"), None);
    }
}

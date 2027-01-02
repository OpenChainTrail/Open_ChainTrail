//! A history no source lists, checked by the balance at its window's ends.

use std::collections::{HashMap, HashSet};

use ct_core::{Transfer, TransferKind};
use ct_trace::account::testing::AccountRecording;

use crate::account::facts::FactSource;

use super::claims::{Claim, transfer_key};
use super::compare::describe;
use super::histories::History;

/// A history the trace read against one source's balances at the window's ends: the balance
/// must have changed by what the history moved in, less what it moved out (and, native, its
/// fees); a native history's nonce by the transactions it sent (each paid a fee). `Ok(None)`:
/// they agree; `Ok(Some(gap))`: they do not, which balance changes in no list (mining
/// rewards, staking withdrawals, a self-destruct's refund, a token that rebases or charges on
/// transfer) or a contract's own nonce can explain, so it is a stated gap, never "wrong".
pub(super) async fn balance_check_history(
    h: &History,
    s: &dyn FactSource,
    to_block: u64,
) -> ct_providers::Result<Option<String>> {
    let a = h.address.as_str();
    let token = h.token.as_deref();
    // A history not read to its end is checked up to the block before its last (that block
    // may continue on the next page): what it holds of later blocks is left out.
    let within = |tx: &str| h.blocks.get(tx).is_none_or(|b| *b <= to_block);
    let (mut moved_in, mut moved_out) = (0i128, 0i128);
    for (k, n) in h.items.iter().filter(|(k, _)| within(&k.0)) {
        let same_asset = match token {
            Some(t) => k.1 == "token" && k.4.as_deref() == Some(t),
            None => k.1 != "token" && k.4.is_none(),
        };
        if !same_asset {
            continue;
        }
        let x = k.5 as i128 * *n as i128;
        if k.3 == a {
            moved_in += x;
        }
        if k.2 == a {
            moved_out += x;
        }
    }
    let balance = |b: u64| async move {
        match token {
            Some(t) => s.token_balance_at(a, t, b).await,
            None => s.balance_at(a, b).await,
        }
    };
    let before = match h.first.checked_sub(1) {
        Some(b) => balance(b).await?,
        None => 0,
    };
    let after = balance(to_block).await?;
    let changed = after as i128 - before as i128;
    if token.is_some() {
        let listed = moved_in - moved_out;
        if changed == listed {
            return Ok(None);
        }
        return Ok(Some(format!(
            "its history of {} (blocks {} to {to_block}) is not confirmed by {}: the token balance changed by {changed}, the history moved {listed} (in {moved_in}, out {moved_out}); the window is too wide to search transfer by transfer (a token that rebases or charges on transfer can explain a difference)",
            token.unwrap_or_default(),
            h.first,
            s.name()
        )));
    }
    let fees: i128 = h
        .fee_amounts
        .iter()
        .filter(|(tx, _)| within(tx))
        .map(|(_, f)| *f as i128)
        .sum();
    // Transactions it sent: those that paid a fee, its own transfers, and OP Stack deposits
    // it sent (they raise its nonce but pay no fee here; each mints to its sender, ADR-0026).
    const ZERO: &str = "0x0000000000000000000000000000000000000000";
    let mut sent_txs: HashSet<&str> = h
        .fee_amounts
        .keys()
        .map(String::as_str)
        .filter(|tx| within(tx))
        .collect();
    sent_txs.extend(
        h.items
            .keys()
            .filter(|k| {
                (k.1 == "native" && k.2 == a) || (k.1 == "internal" && k.2 == ZERO && k.3 == a)
            })
            .map(|k| k.0.as_str())
            .filter(|tx| within(tx)),
    );
    let sent = sent_txs.len() as u64;
    // TRX through a Bancor exchange, which names no address on the other side (ADR-0039).
    let stated: i128 = h
        .unaddressed
        .iter()
        .filter(|(tx, _, _)| within(tx))
        .map(|(_, inflow, x)| if *inflow { *x as i128 } else { -(*x as i128) })
        .sum();
    if s.chain() == ct_core::Chain::Tron {
        // No account on Tron counts what it sent.
        let listed = moved_in - moved_out - fees + stated;
        return Ok((changed != listed).then(|| {
            format!(
                "its TRX history (blocks {} to {to_block}) is not confirmed by {}: the balance changed by {changed}, the history moved {listed} (in {moved_in}, out {moved_out}, fees {fees}); TRX staked, unstaked or earned as a reward changes a balance and is in no list of payments",
                h.first,
                s.name()
            )
        }));
    }
    let nonce_before = match h.first.checked_sub(1) {
        Some(b) => s.nonce_at(a, b).await?,
        None => 0,
    };
    let nonce_after = s.nonce_at(a, to_block).await?;
    // Ether the reader reported unlisted (found by the balance, ADR-0026) counts as moved: it
    // was recorded as such, never as a listed transfer.
    // (A change found between two blocks that straddle the end counts: it cannot be split.)
    let unlisted_net: i128 = h
        .unlisted
        .iter()
        .filter(|(from, _, _)| *from <= to_block)
        .map(|(_, _, x)| *x)
        .sum();
    let listed = moved_in - moved_out - fees + unlisted_net;
    let rose = nonce_after.saturating_sub(nonce_before);
    if changed == listed && rose == sent {
        return Ok(None);
    }
    let unlisted = if unlisted_net == 0 {
        String::new()
    } else {
        format!(", unlisted {unlisted_net}")
    };
    Ok(Some(format!(
        "its native history (blocks {} to {to_block}) is not confirmed by {}: the balance changed by {changed} and the nonce rose by {rose}; the history moved {listed} (in {moved_in}, out {moved_out}, fees {fees}{unlisted}) in {sent} sent transactions (balance changes in no list, such as mining rewards or staking withdrawals, or a contract's own nonce, can explain this)",
        h.first,
        s.name()
    )))
}

/// The native moves of `address` in block `block` the trace knows, net: its native history
/// there when the trace read one covering the block (everything it did in the block), else
/// this transaction's moves and fee.
fn known_net_in_block(
    rec: &AccountRecording,
    histories: &[History],
    claim: &Claim<'_>,
    address: &str,
    block: u64,
) -> i128 {
    let native = |k: &TransferKind| *k != TransferKind::Token;
    let net = |t: &Transfer| {
        let mut x = 0i128;
        if t.to.as_str() == address {
            x += t.amount.raw as i128;
        }
        if t.from.as_str() == address {
            x -= t.amount.raw as i128;
        }
        x
    };
    if histories
        .iter()
        .any(|h| h.address == address && h.token.is_none() && h.covers(block))
    {
        let prefix = format!("{address}||");
        let mut sum = 0i128;
        for (key, page) in &rec.history {
            if !key.starts_with(&prefix) {
                continue;
            }
            sum += page
                .transfers
                .iter()
                .filter(|t| t.block_height == block && native(&t.kind))
                .map(net)
                .sum::<i128>();
            sum -= page
                .fees
                .iter()
                .filter(|f| f.block_height == block && f.payer.as_str() == address)
                .map(|f| f.amount as i128)
                .sum::<i128>();
        }
        return sum;
    }
    match claim.tx {
        Some(t) => {
            let moved: i128 = t
                .transfers
                .iter()
                .filter(|x| native(&x.kind))
                .map(net)
                .sum();
            moved
                - if t.from.as_str() == address {
                    t.fee as i128
                } else {
                    0
                }
        }
        None => {
            let moved: i128 = claim
                .transfers
                .iter()
                .filter(|x| native(&x.kind))
                .map(|x| net(x))
                .sum();
            moved
                - claim
                    .fees
                    .iter()
                    .filter(|f| f.payer.as_str() == address)
                    .map(|f| f.amount as i128)
                    .sum::<i128>()
        }
    }
}

/// An internal transfer from an address to itself: it changes no balance, so no balance can
/// confirm it, and the trace skips it (it moves nothing).
pub(super) fn to_itself(t: &Transfer) -> bool {
    t.kind == TransferKind::Internal && t.from == t.to
}

/// Internal transfers no source lists, checked by balance (ADR-0023). An address's balance
/// at the end of the block, less at the end of the one before, must equal what the trace
/// knows it moved in the block: one equation, so it confirms a transfer only when that is the
/// only unconfirmed internal transfer touching the address (else two wrong amounts could
/// cancel out, as through a contract that passes ether on); a transfer to itself, which
/// changes no balance, is not an unknown of it. Each confirmation can free the
/// next (the receiver confirms the last hop, the hop before is then the only unknown of the
/// contract it passed through), so it repeats until nothing more is confirmed. Returns why
/// the rest are not.
pub(super) async fn balance_confirm(
    rec: &AccountRecording,
    histories: &[History],
    claim: &Claim<'_>,
    confirmed: &mut [bool],
    sources: &[&dyn FactSource],
) -> Vec<String> {
    let open = |confirmed: &[bool]| -> Vec<usize> {
        claim
            .transfers
            .iter()
            .enumerate()
            .filter(|(k, t)| !confirmed[*k] && t.kind == TransferKind::Internal && !to_itself(t))
            .map(|(k, _)| k)
            .collect()
    };
    if open(confirmed).is_empty() {
        return Vec::new();
    }
    // A transfer read twice (in a history and in its transaction) is one unknown.
    let same =
        |a: usize, b: usize| transfer_key(claim.transfers[a]) == transfer_key(claim.transfers[b]);
    let mut deltas: HashMap<String, Result<(i128, String), String>> = HashMap::new();
    loop {
        let todo = open(confirmed);
        let mut progressed = false;
        for &k in &todo {
            let t = claim.transfers[k];
            for address in [t.to.as_str(), t.from.as_str()] {
                let others = todo.iter().any(|&j| {
                    !same(j, k) && {
                        let u = claim.transfers[j];
                        u.to.as_str() == address || u.from.as_str() == address
                    }
                });
                if others {
                    continue;
                }
                if !deltas.contains_key(address) {
                    let d = balance_delta(address, t.block_height, sources).await;
                    deltas.insert(address.to_string(), d);
                }
                let known = known_net_in_block(rec, histories, claim, address, t.block_height);
                if let Some(Ok((delta, _))) = deltas.get(address)
                    && *delta == known
                {
                    for (j, c) in confirmed.iter_mut().enumerate() {
                        if same(j, k) {
                            *c = true;
                        }
                    }
                    progressed = true;
                    break;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    let mut why = Vec::new();
    for k in open(confirmed) {
        let t = claim.transfers[k];
        let mut parts = Vec::new();
        for address in [t.to.as_str(), t.from.as_str()] {
            let known = known_net_in_block(rec, histories, claim, address, t.block_height);
            match deltas.get(address) {
                Some(Ok((delta, by))) => parts.push(format!(
                    "{by}: the balance of {address} changed by {delta} in block {}, the trace knows {known}",
                    t.block_height
                )),
                Some(Err(e)) => parts.push(e.clone()),
                None => parts.push(format!(
                    "{address} moved other unconfirmed internal transfers in it"
                )),
            }
        }
        why.push(format!(
            "{}: {}",
            describe(&t.kind, t.from.as_str(), t.to.as_str(), None, t.amount.raw),
            parts.join("; ")
        ));
    }
    why.dedup();
    why
}

/// How the balance of `address` changed in block `block`, from the first source that reads
/// past balances (and its name).
async fn balance_delta(
    address: &str,
    block: u64,
    sources: &[&dyn FactSource],
) -> Result<(i128, String), String> {
    let Some(prev) = block.checked_sub(1) else {
        return Err("no block before it".into());
    };
    let mut why = Vec::new();
    for s in sources {
        match (
            s.balance_at(address, block).await,
            s.balance_at(address, prev).await,
        ) {
            (Ok(after), Ok(before)) => {
                return Ok((after as i128 - before as i128, s.name().to_string()));
            }
            (Err(ct_providers::ProviderError::Unsupported(_)), _)
            | (_, Err(ct_providers::ProviderError::Unsupported(_))) => {}
            (Err(e), _) | (_, Err(e)) => why.push(e.to_string()),
        }
    }
    Err(if why.is_empty() {
        "no source reads past balances".into()
    } else {
        why.join("; ")
    })
}

/// A claimed WETH move from or to the zero address, as the WETH contract's own move: wrapping
/// is WETH from the contract, unwrapping WETH to it (`eth::WETH`); `None` for anything else.
pub(super) fn wrap_as_minted(
    token: Option<&str>,
    from: &str,
    to: &str,
) -> Option<(String, String)> {
    const ZERO: &str = "0x0000000000000000000000000000000000000000";
    let weth = crate::account::eth::WETH;
    if token != Some(weth) {
        return None;
    }
    match (from == ZERO, to == ZERO) {
        (true, false) => Some((weth.to_string(), to.to_string())),
        (false, true) => Some((from.to_string(), weth.to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use ct_core::UnlistedNative;

    use super::super::histories::histories;
    use super::super::ledger::*;
    use super::*;

    const NATIVE: TransferKind = TransferKind::Native;
    const INTERNAL: TransferKind = TransferKind::Internal;

    async fn check(rec: &AccountRecording, ledger: &Ledger, to: u64) -> Option<String> {
        let h = histories(rec, to);
        assert_eq!(h.len(), 1);
        balance_check_history(&h[0], ledger, to).await.unwrap()
    }

    /// A's native history from block 10 on: 100 in, then 30 out with a fee of 2.
    fn native() -> AccountRecording {
        let p = page(
            vec![
                transfer(1, NATIVE, B, A, 100, 10),
                transfer(2, NATIVE, A, C, 30, 15),
            ],
            vec![fee(2, A, 2, 15)],
        );
        // Not from its first movement: the balance and the nonce before block 10 count.
        read(A, "", "later", p)
    }

    /// The chain that agrees with [`native`]: 5 and three sent before it.
    fn agrees() -> Ledger {
        Ledger::default()
            .balance(A, "", 0, 5)
            .balance(A, "", 10, 105)
            .balance(A, "", 15, 73)
            .nonce(0, 3)
            .nonce(15, 4)
    }

    #[tokio::test]
    async fn a_native_history_needs_its_balance_and_its_nonce_to_agree() {
        assert_eq!(check(&native(), &agrees(), 20).await, None);
        // The balance fits, but it sent one transaction the history lacks (or did not send
        // the one it holds): not confirmed, whatever the balance says.
        for (nonce, rose) in [(5, "rose by 2"), (3, "rose by 0")] {
            let gap = check(&native(), &agrees().nonce(15, nonce), 20).await;
            let gap = gap.expect("a different nonce is a gap");
            assert!(
                gap.contains(rose) && gap.contains("in 1 sent transactions"),
                "{gap}"
            );
        }
        // The nonce fits, the balance does not.
        for after in [72, 74] {
            let gap = check(&native(), &agrees().balance(A, "", 15, after), 20).await;
            assert!(gap.is_some_and(|g| g.contains("not confirmed by ledger")));
        }
    }

    /// Tron counts no account's transactions: the balance alone has to fit, and the fee is money that left.
    #[tokio::test]
    async fn a_trx_history_needs_its_balance_to_agree_with_the_fees_taken_off() {
        let tron = |after| Ledger {
            on: Some(ct_core::Chain::Tron),
            ..Ledger::default()
                .balance(A, "", 0, 5)
                .balance(A, "", 15, after)
        };
        assert_eq!(check(&native(), &tron(73), 20).await, None);
        // 75 without the fee, 77 with it the wrong way round.
        for after in [72, 74, 75, 77] {
            let gap = check(&native(), &tron(after), 20).await;
            let gap = gap.expect("another balance is a gap");
            assert!(
                gap.contains("the history moved 68 (in 100, out 30, fees 2)"),
                "{gap}"
            );
        }
        // What a Bancor exchange paid it or took from it counts too, each its own way (ADR-0039).
        let mut h = histories(&native(), 20).remove(0);
        h.unaddressed.insert((hash(1), true, 9));
        h.unaddressed.insert((hash(2), false, 4));
        let fits = balance_check_history(&h, &tron(78), 20).await.unwrap();
        assert_eq!(fits, None);
        let wrong = balance_check_history(&h, &tron(68), 20).await.unwrap();
        assert!(wrong.is_some());
    }

    #[tokio::test]
    async fn what_the_history_holds_after_the_window_is_left_out() {
        let mut rec = native();
        let p = rec.history.values_mut().next().unwrap();
        p.transfers.push(transfer(3, NATIVE, A, C, 7, 21));
        p.fees.push(fee(3, A, 1, 21));
        assert_eq!(check(&rec, &agrees(), 20).await, None);
        // Up to its block they count.
        let later = agrees().balance(A, "", 21, 65).nonce(21, 5);
        assert_eq!(check(&rec, &later, 21).await, None);
    }

    #[tokio::test]
    async fn a_history_from_the_first_block_starts_from_nothing() {
        let p = page(vec![transfer(1, NATIVE, B, A, 100, 10)], Vec::new());
        let ledger = Ledger::default().balance(A, "", 10, 100).nonce(10, 0);
        assert_eq!(check(&read(A, "", "", p), &ledger, 20).await, None);
    }

    #[tokio::test]
    async fn what_counts_as_sent_by_it() {
        // A payment it sent whose fee is not listed, and an OP Stack deposit (a mint to itself).
        let p = page(
            vec![
                transfer(1, INTERNAL, ZERO, A, 50, 10),
                transfer(2, NATIVE, A, C, 20, 11),
                // Not sent by it: paid out through a contract, and received.
                transfer(3, INTERNAL, A, C, 5, 12),
                transfer(4, INTERNAL, B, A, 1, 13),
                transfer(5, NATIVE, B, A, 1, 14),
                // A mint to somebody else in its history.
                transfer(6, INTERNAL, ZERO, C, 9, 15),
                // One more deposit, and two more payments, the last of two equal transfers.
                transfer(7, INTERNAL, ZERO, A, 50, 16),
                transfer(8, NATIVE, A, C, 10, 17),
                transfer(9, NATIVE, A, C, 4, 18),
                transfer(9, NATIVE, A, C, 4, 18),
            ],
            Vec::new(),
        );
        let ledger = Ledger::default()
            .balance(A, "", 18, 27 + 50 - 10 - 8)
            .nonce(18, 5);
        assert_eq!(check(&read(A, "", "", p), &ledger, 20).await, None);
    }

    #[tokio::test]
    async fn ether_found_by_the_balance_counts_up_to_the_windows_end() {
        let mut rec = native();
        let found = |from_block, to_block, amount, inflow| UnlistedNative {
            from_block,
            to_block,
            inflow,
            amount,
        };
        let p = rec.history.values_mut().next().unwrap();
        p.unlisted = vec![
            found(12, 12, 40, true),
            found(20, 22, 3, false),
            found(21, 22, 500, true),
        ];
        let ledger = agrees().balance(A, "", 15, 73 + 40 - 3);
        assert_eq!(check(&rec, &ledger, 20).await, None);
        let gap = check(&rec, &agrees(), 20).await.unwrap();
        assert!(gap.contains("unlisted 37"), "{gap}");
    }

    #[tokio::test]
    async fn a_token_history_is_the_tokens_moves_alone() {
        const T: TransferKind = TransferKind::Token;
        let mut other = transfer(4, T, B, A, 1_000, 12);
        other.asset.contract = Some(addr(C));
        let p = page(
            vec![
                transfer(1, T, B, A, 100, 10),
                transfer(2, T, A, C, 30, 15),
                transfer(3, NATIVE, B, A, 9, 15),
                other,
            ],
            Vec::new(),
        );
        let rec = read(A, TOKEN, "later", p);
        let ledger = Ledger::default()
            .balance(A, TOKEN, 0, 5)
            .balance(A, TOKEN, 15, 75);
        assert_eq!(check(&rec, &ledger, 20).await, None);
        for after in [74, 76] {
            let gap = check(
                &rec,
                &Ledger::default()
                    .balance(A, TOKEN, 0, 5)
                    .balance(A, TOKEN, 15, after),
                20,
            )
            .await
            .unwrap();
            assert!(gap.contains("in 100, out 30"), "{gap}");
        }
    }

    /// An internal transfer no source lists, in a transaction the trace knows only from a
    /// history whose last block may continue: the balance confirms it with the fee counted for
    /// the one who paid it, and for nobody else.
    #[tokio::test]
    async fn a_fee_known_from_a_history_alone_counts_for_its_payer() {
        let mut p = page(
            vec![transfer(1, INTERNAL, C, A, 10, 15)],
            vec![fee(1, A, 2, 15)],
        );
        p.next = Some("more".into());
        let rec = read(A, "", "later", p);
        let claims = super::super::claims::claims_of(&rec);
        let claim = &claims[&hash(1)];
        let h = histories(&rec, 20);
        assert!(!h[0].covers(15));
        // A's balance rose by 10 less its fee of 2; C is not readable.
        for (after, agrees) in [(108, true), (110, false), (112, false)] {
            let ledger = Ledger::default()
                .balance(A, "", 0, 100)
                .balance(A, "", 15, after);
            let mut confirmed = [false];
            let why = balance_confirm(&rec, &h, claim, &mut confirmed, &[&ledger]).await;
            assert_eq!((confirmed[0], why.is_empty()), (agrees, agrees), "{after}");
        }
        // C's fell by 10: the fee is not C's.
        for (after, agrees) in [(90, true), (88, false), (92, false)] {
            let ledger = Ledger::default()
                .balance(C, "", 0, 100)
                .balance(C, "", 15, after);
            let mut confirmed = [false];
            balance_confirm(&rec, &h, claim, &mut confirmed, &[&ledger]).await;
            assert_eq!(confirmed[0], agrees, "{after}");
        }
    }

    #[test]
    fn wrapping_is_weth_from_its_contract_and_unwrapping_weth_to_it() {
        let weth = crate::account::eth::WETH;
        let pair = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(wrap_as_minted(Some(weth), ZERO, A), pair(weth, A));
        assert_eq!(wrap_as_minted(Some(weth), A, ZERO), pair(A, weth));
        assert_eq!(wrap_as_minted(Some(weth), A, B), None);
        assert_eq!(wrap_as_minted(Some(weth), ZERO, ZERO), None);
        assert_eq!(wrap_as_minted(Some(TOKEN), ZERO, A), None);
        assert_eq!(wrap_as_minted(None, ZERO, A), None);
    }
}

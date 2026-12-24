//! Change detection (ADR-0096): the rows measured on the payments the WBTC Factory contract
//! on Ethereum states, recomputed from `wbtc.json.gz`.
//!
//! The ledger says which output of a Bitcoin transaction is the payment (the one to the
//! request's address); in a transaction of two outputs the other is what the sender kept. The
//! rule fixed before any result was looked at is in ADR-0096 and in [`case`] below.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Confidence, UtxoTx};
use ct_heuristics::btc::change::{ChangeSignal, change_votes, combine_votes};
use ct_heuristics::btc::change_card::{Facts, decide, readable, with_card};
use ct_heuristics::btc::connect::joint;

use super::corpus::{WbtcCorpus, WbtcRequest, expand, wbtc_txid};
use super::{Row, date, plural, short};

/// What the score card reads for each payment it can judge (ADR-0123), by transaction id: read
/// from mempool.space by `examples/card_eval.rs`, which measures the same payments.
pub type CardFacts = BTreeMap<String, CardCase>;

#[derive(serde::Deserialize)]
pub struct CardCase {
    facts: [Facts; 2],
}

/// The request's address as the transaction's outputs and inputs would print it.
fn same_address(stated: &str, on_chain: &str) -> bool {
    let stated = stated.trim();
    if stated.len() >= 3 && stated[..3].eq_ignore_ascii_case("bc1") {
        stated.eq_ignore_ascii_case(on_chain)
    } else {
        stated == on_chain
    }
}

/// Whether the transaction is a case, by ADR-0096's rule: `(payment output, kept output)`, or
/// why it is left out.
pub fn case(tx: &UtxoTx, stated: &str) -> Result<(u32, u32), &'static str> {
    let outputs: Vec<&ct_core::TxOutput> = tx
        .outputs
        .iter()
        .filter(|o| o.script_type.is_spendable())
        .collect();
    let paying: Vec<&ct_core::TxOutput> = outputs
        .iter()
        .copied()
        .filter(|o| {
            o.address
                .as_ref()
                .is_some_and(|a| same_address(stated, a.as_str()))
        })
        .collect();
    if paying.is_empty() {
        return Err("the transaction does not pay the request's address");
    }
    if paying.len() > 1 {
        return Err("the transaction pays the request's address in more than one output");
    }
    if tx.inputs.iter().any(|i| {
        i.address
            .as_ref()
            .is_some_and(|a| same_address(stated, a.as_str()))
    }) {
        return Err("the transaction spends from the address it pays");
    }
    match outputs.len() {
        1 => Err("one output only: the sender kept nothing"),
        2 => {
            let payment = paying[0].index;
            let kept = outputs
                .iter()
                .find(|o| o.index != payment)
                .expect("two outputs")
                .index;
            Ok((payment, kept))
        }
        _ => Err(
            "more than two outputs: the ledger does not say which of the others the sender kept",
        ),
    }
}

struct Outcome<'a> {
    request: &'a WbtcRequest,
    txid: String,
    time: u64,
    /// The engine's guess: its level and whether it names the output the sender kept.
    guess: Option<(Confidence, bool, Vec<String>)>,
    /// No guess because the transaction is newly mined or meets a CoinJoin kind's rule (§3.2).
    barred: bool,
    /// Each signal's vote: whether it names the output the sender kept.
    votes: Vec<(ChangeSignal, bool)>,
    /// Distinct input addresses (the wallet the transaction was paid from).
    inputs: BTreeSet<String>,
    amount: Amount,
}

/// The payment output against the request's amount: the same, within 1% of it, or neither.
#[derive(PartialEq)]
enum Amount {
    Exact,
    Near,
    Other,
}

fn signal_name(s: ChangeSignal) -> &'static str {
    match s {
        ChangeSignal::AddressReuse => "address reuse",
        ChangeSignal::ScriptType => "script type",
        ChangeSignal::RoundPayment => "round payment",
        ChangeSignal::OptimalChange => "optimal change",
    }
}

fn level(c: Confidence) -> &'static str {
    match c {
        Confidence::Certain | Confidence::High => "High",
        Confidence::Medium => "Medium",
        Confidence::Low => "Low",
    }
}

struct Kind {
    id: &'static str,
    title: &'static str,
    /// "mint" or "burn".
    word: &'static str,
}

const KINDS: [Kind; 2] = [
    Kind {
        id: "change-wbtc-mints",
        title: "Change detection: payments to the WBTC custodian that mint requests name",
        word: "mint",
    },
    Kind {
        id: "change-wbtc-burns",
        title: "Change detection: the WBTC custodian's payments that burn requests name",
        word: "burn",
    },
];

pub fn wbtc_rows(c: &WbtcCorpus, card: &CardFacts, failures: &mut Vec<String>) -> Vec<Row> {
    // What is stored is exactly what the rule asks for: one transaction for every approved
    // request whose text is a transaction id no earlier request named (mints first, as the
    // builder reads them), or the reason there is none.
    let mut first: BTreeSet<String> = BTreeSet::new();
    for (word, list) in [("mint", &c.mints), ("burn", &c.burns)] {
        for (k, r) in list.iter().enumerate() {
            if r.nonce != k as u64 {
                failures.push(format!("wbtc: {word} request {k} is numbered {}", r.nonce));
            }
            let wanted = r.status == "approved"
                && wbtc_txid(&r.txid).is_some_and(|t| first.insert(t.clone()));
            let stored = wbtc_txid(&r.txid).is_some_and(|t| c.txs.contains_key(&t));
            if wanted && stored == r.unread.is_some() {
                failures.push(format!(
                    "wbtc: {word} request {k} has neither or both of a transaction and a reason"
                ));
            }
            if !wanted && r.unread.is_some() {
                failures.push(format!(
                    "wbtc: {word} request {k} has a reason without being read"
                ));
            }
        }
    }
    if c.txs.keys().any(|t| !first.contains(t)) {
        failures.push("wbtc: a stored transaction is not an approved request's".into());
    }
    for (txid, tx) in &c.txs {
        if &tx.txid != txid || tx.block.is_none() {
            failures.push(format!(
                "wbtc: {txid} is stored under another id or unconfirmed"
            ));
        }
    }

    KINDS
        .iter()
        .map(|kind| {
            let list = if kind.word == "mint" {
                &c.mints
            } else {
                &c.burns
            };
            row(c, card, kind, list, failures)
        })
        .collect()
}

fn row(
    c: &WbtcCorpus,
    card: &CardFacts,
    kind: &Kind,
    list: &[WbtcRequest],
    failures: &mut Vec<String>,
) -> Row {
    let mint = kind.word == "mint";
    let mut status: BTreeMap<&str, usize> = BTreeMap::new();
    let mut left_out: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut cases: Vec<Outcome> = Vec::new();
    let mut approved = 0;
    let (mut asked, mut named) = (0, 0);
    for r in list {
        *status.entry(r.status.as_str()).or_default() += 1;
        if r.status != "approved" {
            continue;
        }
        approved += 1;
        let mut out = |why: &str| *left_out.entry(why.to_string()).or_default() += 1;
        let Some(txid) = wbtc_txid(&r.txid) else {
            out("the request's text is not a transaction id");
            continue;
        };
        if !seen.insert(txid.clone()) {
            out("the transaction an earlier request names");
            continue;
        }
        let Some(stored) = c.txs.get(&txid) else {
            out(&format!(
                "no transaction to judge ({})",
                r.unread.as_deref().unwrap_or("read for the other row")
            ));
            continue;
        };
        let tx = expand(stored);
        let (payment, kept) = match case(&tx, &r.address) {
            Ok(x) => x,
            Err(why) => {
                out(why);
                continue;
            }
        };
        let votes = change_votes(&tx);
        let mut guess = votes.as_deref().and_then(combine_votes);
        // As the trace asks (§3.2): the card beside the signals wherever it reads the payment.
        if readable(&tx) && joint(&tx).is_none() {
            asked += 1;
            match card.get(&txid) {
                Some(k) => {
                    guess = {
                        named += usize::from(decide(k.facts).is_some());
                        with_card(guess, Some(k.facts))
                    }
                }
                None => failures.push(format!("wbtc: the card's facts of {txid} are missing")),
            }
        }
        cases.push(Outcome {
            request: r,
            txid,
            time: tx.block.as_ref().map(|b| b.time).unwrap_or(0),
            guess: guess.map(|g| (g.confidence, g.output == kept, g.evidence)),
            barred: votes.is_none(),
            votes: votes
                .unwrap_or_default()
                .iter()
                .map(|v| (v.signal, v.output == kept))
                .collect(),
            inputs: tx
                .inputs
                .iter()
                .filter_map(|i| i.address.as_ref().map(|a| a.as_str().to_string()))
                .collect(),
            amount: {
                let paid = tx
                    .outputs
                    .iter()
                    .find(|o| o.index == payment)
                    .map(|o| o.value as u128)
                    .unwrap_or(0);
                match r.amount.parse::<u128>() {
                    Ok(asked) if paid == asked => Amount::Exact,
                    Ok(asked) if paid.abs_diff(asked) * 100 <= asked => Amount::Near,
                    _ => Amount::Other,
                }
            },
        });
    }

    // Counts per level.
    let count = |want: Confidence, right: bool| {
        cases
            .iter()
            .filter(|o| matches!(&o.guess, Some((l, r, _)) if *l == want && *r == right))
            .count()
    };
    let used: Vec<&Outcome> = cases
        .iter()
        .filter(|o| matches!(&o.guess, Some((l, _, _)) if *l >= Confidence::Medium))
        .collect();
    let wrong: Vec<&&Outcome> = used
        .iter()
        .filter(|o| matches!(&o.guess, Some((_, false, _))))
        .collect();
    let (n, errors) = (used.len(), wrong.len());
    let none = cases.iter().filter(|o| o.guess.is_none()).count();
    let barred = cases.iter().filter(|o| o.barred).count();
    let per_level = [Confidence::High, Confidence::Medium, Confidence::Low]
        .iter()
        .map(|l| {
            format!(
                "{}{}: {} right, {} wrong",
                level(*l),
                if *l == Confidence::Low {
                    " (noted, not used)"
                } else {
                    ""
                },
                count(*l, true),
                count(*l, false)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let per_signal = ChangeSignal::ALL
        .iter()
        .map(|s| {
            let of = |right: bool| {
                cases
                    .iter()
                    .flat_map(|o| o.votes.iter())
                    .filter(|(v, r)| v == s && *r == right)
                    .count()
            };
            format!(
                "{} {} for the kept output, {} for the payment",
                signal_name(*s),
                of(true),
                of(false)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let wrong_list = if wrong.is_empty() {
        "none".to_string()
    } else {
        wrong
            .iter()
            .map(|o| {
                let (l, _, evidence) = o.guess.as_ref().expect("a guess");
                format!(
                    "{} ({} request {}, {}; {}: {})",
                    short(&o.txid),
                    kind.word,
                    o.request.nonce,
                    date(o.time),
                    level(*l),
                    evidence.join("; ")
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let period = match (
        cases.iter().map(|o| o.time).min(),
        cases.iter().map(|o| o.time).max(),
    ) {
        (Some(a), Some(b)) => format!(", confirmed from {} to {}", date(a), date(b)),
        _ => String::new(),
    };
    let exact = cases.iter().filter(|o| o.amount == Amount::Exact).count();
    let near = cases.iter().filter(|o| o.amount == Amount::Near).count();

    // Entities: the wallet that made the transaction. A mint's is the merchant's; merchants
    // whose transactions spend from a common address count as one (the lower bound).
    let mut entities: BTreeMap<String, usize> = BTreeMap::new();
    let mut independent: BTreeMap<String, usize> = BTreeMap::new();
    if mint {
        let mut group: BTreeMap<&str, String> = BTreeMap::new();
        for o in &used {
            group
                .entry(o.request.requester.as_str())
                .or_insert_with(|| o.request.requester.clone());
        }
        // Merge until no two groups share an input address (over every case, used or not).
        loop {
            let mut owner: BTreeMap<&str, String> = BTreeMap::new();
            let mut merge: Option<(String, String)> = None;
            for o in &cases {
                let Some(g) = group.get(o.request.requester.as_str()) else {
                    continue;
                };
                for a in &o.inputs {
                    match owner.get(a.as_str()) {
                        Some(other) if other != g => {
                            merge =
                                Some((other.clone().min(g.clone()), other.clone().max(g.clone())));
                        }
                        _ => {
                            owner.insert(a.as_str(), g.clone());
                        }
                    }
                }
                if merge.is_some() {
                    break;
                }
            }
            let Some((keep, drop)) = merge else {
                break;
            };
            for g in group.values_mut() {
                if *g == drop {
                    *g = keep.clone();
                }
            }
        }
        for o in &used {
            let m = o.request.requester.as_str();
            *entities
                .entry(format!("merchant `{}`", brief(m)))
                .or_default() += 1;
            *independent
                .entry(format!("merchant `{}`", brief(&group[m])))
                .or_default() += 1;
        }
    } else if n > 0 {
        entities.insert("the WBTC custodian".into(), n);
        independent = entities.clone();
    }

    let status_text = status
        .iter()
        .map(|(s, k)| format!("{k} {s}"))
        .collect::<Vec<_>>()
        .join(", ");
    let left_text = if left_out.is_empty() {
        "none left out".to_string()
    } else {
        format!(
            "left out: {}",
            left_out
                .iter()
                .map(|(why, k)| format!("{k}: {why}"))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let (payer, payee, who_says) = if mint {
        (
            "a merchant (or whoever pays for it)",
            "the custodian's deposit address for that merchant",
            "the merchant files the request with the transaction's id, the contract accepts it \
             only with the deposit address the custodian set for that merchant \
             (`addMintRequest`), and the custodian approves it after seeing the bitcoin \
             (`confirmMintRequest`)",
        )
    } else {
        (
            "the custodian",
            "the bitcoin address the merchant set on the contract",
            "only the custodian can write the transaction's id (`confirmBurnRequest`), and the \
             address is the one the merchant itself set (`burn`)",
        )
    };

    Row {
        id: kind.id,
        title: kind.title.to_string(),
        decision: "which output of a payment returns to the sender (§3.2: the signals of the \
                   transaction and the score card beside them, as the app's traces ask both of \
                   every transaction they follow). A guess of Medium \
                   or High names the \"change\" edge and can make a peel step (§3.4). An error \
                   names the payment as the change: the payee's coin is drawn as the sender's \
                   own, and where the transaction is a peel step the trace follows the payee \
                   along the chain as if it were the sender. No guess, or a Low one, states \
                   nothing: both outputs are drawn as payments."
            .into(),
        level: "Medium or High: the levels the engine uses. Low guesses and transactions with \
                no guess are counted under Result, per level, and are not in n."
            .into(),
        question: format!(
            "Where the engine names a change output at Medium or High, is it the output the \
             sender kept, and not the payment the {} request names? Naming the payment is an \
             error.",
            kind.word
        ),
        cases: format!(
            "One case is one Bitcoin transaction of exactly two outputs (OP_RETURN not counted) \
             that an approved {word} request names and that pays the request's address in one \
             of them, without spending from that address: the payment is that output, the \
             other is what the sender kept. Population: all {total} {word} requests of the \
             WBTC Factory contract (`{factory}`), read with `get{Word}Request` at Ethereum \
             block {block} from {nodes}, which gave the same bytes for every call: \
             {status_text}. Of the {approved} approved, {n_cases} are cases{period}; \
             {left_text}. Nobody chose among them: every request is a case or left out by the \
             rule above, fixed before any result was looked at (ADR-0096). Each transaction \
             was read from mempool.space and blockstream.info, which agreed; read {read}.",
            word = kind.word,
            Word = if mint { "Mint" } else { "Burn" },
            total = thousands_usize(list.len()),
            factory = c.factory,
            block = super::thousands(c.block),
            nodes = c.nodes.join(" and "),
            n_cases = cases.len(),
            read = c.read,
        ),
        truth: format!(
            "the WBTC Factory contract on Ethereum (source pinned in `SOURCES.md`): a request \
             holds a bitcoin address and a Bitcoin transaction id, and here {payer} pays \
             {payee}; {who_says}. So the ledger states which output is the payment. That the \
             other output is the sender's is not stated: it is taken so because a transaction \
             of two outputs that pays one party returns the rest. Limits: where the sender \
             paid two parties and kept nothing, a guess for the other output is counted right \
             though it is not change, so the errors here are certain and the right ones rest \
             on that reading; the request's amount is WBTC and need not be the bitcoin paid \
             (in {exact} of the {n_cases} cases the payment output is exactly that amount, in \
             {near} more within 1% of it), so what ties a transaction to its request is the \
             address and the id; the senders are institutions moving large amounts, not \
             people paying from a phone wallet. Independent of the rule: the signals read \
             only the transaction's addresses, script types and values, never the contract; \
             labels are off. The card reads what spent the two outputs and whether \
             their addresses were used before, never the contract; mempool.space alone was asked \
             for that (2026-12-24). No signal or weight was tuned on these transactions; the \
             card's points were fitted on payments of April and May 2025 drawn from the whole \
             chain (ADR-0120).",
            n_cases = cases.len(),
        ),
        result: format!(
            "{} of {n}: of the {n} guesses the engine uses, {errors} name the payment. All {} \
             cases, by the level of the guess: {per_level}; no guess: {none}{}. A guess was \
             used in {n} of the {} cases. The card reads {asked} of them and names an output in \
             {named}; elsewhere a guess of the signals is used only where the card leans to it. Each signal's votes (§3.2): {per_signal}. Wrong at Medium or High: \
             {wrong_list}.",
            plural(errors, "error", "errors"),
            cases.len(),
            if barred > 0 {
                format!(
                    " ({barred} of them because the transaction meets a CoinJoin kind's rule, \
                     §3.3, where no change is guessed)"
                )
            } else {
                String::new()
            },
            cases.len(),
        ),
        errors,
        n,
        entities,
        independent,
        entity_note: if mint {
            "the wallet that made the transaction, taken as the merchant's whose request names \
             it (the contract's members, by their Ethereum addresses, shortened; it gives no \
             names). The lower bound, which the \
             printing rule uses, counts as one the merchants whose cases spend from a common \
             address. Merchants can still share a wallet provider or pay from an exchange \
             account, which this cannot see."
                .into()
        } else {
            "every case is a payment from the custodian's own wallets, so the cases are one \
             wallet operator's practice."
                .into()
        },
        not_covered: "ordinary users' wallets (a wallet's own statement of its change, such as \
                      a published descriptor, was looked for and not found in useful numbers: \
                      see Not measured); transactions with more than two outputs; whether \
                      change is found at all on other kinds of payment (the share of cases \
                      with no usable guess is under Result); peel steps (§3.4)."
            .into(),
    }
}

/// A merchant's Ethereum address, shortened (the corpus holds it whole).
fn brief(address: &str) -> String {
    match (
        address.get(..6),
        address.get(address.len().saturating_sub(4)..),
    ) {
        (Some(a), Some(b)) if address.len() > 12 => format!("{a}…{b}"),
        _ => address.to_string(),
    }
}

fn thousands_usize(v: usize) -> String {
    super::thousands(v as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_compared_as_the_chain_prints_it() {
        assert!(same_address(" BC1QABC ", "bc1qabc"));
        assert!(same_address("3Abc", "3Abc"));
        assert!(!same_address("3Abc", "3abc"));
    }
}

//! What a trace request holds, checked and put in one form before anything is asked of a source.

use ct_core::{Address, Chain};
use ct_providers::account::normalize_tx_hash;
use ct_providers::bitcoin::normalize_txid;

use crate::error::{Result, ServiceError};
use crate::labels;

/// Continuations keep the chain of seeds back to the first trace ("first > … > previous").
/// Past this many, the first and the latest are kept.
pub(crate) const MAX_TRAIL: usize = 12;

/// A block to trace as of must exist: at or below the current tip (when the source says).
pub(crate) fn check_as_of(height: u64, tip: Option<u64>) -> Result<()> {
    match tip {
        Some(tip) if height > tip => Err(ServiceError::invalid(format!(
            "block {height} is not mined yet (the chain is at block {tip})"
        ))),
        _ => Ok(()),
    }
}

/// What a trail says beside a seed: how the trace went on from there. The words are the reader's
/// too: a saved trace and a report still know that its ends lie past a service, or past what is
/// possibly one, when the link that said so is gone (`TRAIL_MARKS` in the UI's `lib/route.ts`).
const TRAIL_MARKS: [&str; 3] = [
    " [through a service]",
    " [past a possible payout chain]",
    " [one step past a sweep]",
];

/// A trail's part without its mark, and the mark.
fn marked(part: &str) -> (&str, &'static str) {
    TRAIL_MARKS
        .iter()
        .find_map(|m| part.strip_suffix(m).map(|p| (p, *m)))
        .unwrap_or((part, ""))
}

/// The trail's parts as one text, the first and the latest kept past `MAX_TRAIL`. A mark on a part
/// left out moves to the first one: everything after it is still past that point.
fn joined(mut parts: Vec<(String, &'static str)>) -> String {
    if parts.len() > MAX_TRAIL {
        let out: Vec<_> = parts.drain(1..parts.len() - (MAX_TRAIL - 1)).collect();
        if parts[0].1.is_empty() {
            // Going through a service says more than going past what may be one.
            parts[0].1 = TRAIL_MARKS
                .into_iter()
                .find(|m| out.iter().any(|(_, o)| o == m))
                .unwrap_or("");
        }
    }
    let parts: Vec<String> = parts.into_iter().map(|(p, m)| p + m).collect();
    parts.join(" > ")
}

/// A chain of trace seeds separated by " > ", each normalised.
pub(crate) fn normalize_trail(text: &str) -> Result<String> {
    let parts = text
        .split(" > ")
        .map(|part| {
            let (seed, mark) = marked(part);
            Ok((normalize_seed(seed)?, mark))
        })
        .collect::<Result<_>>()?;
    Ok(joined(parts))
}

/// The longest token symbol kept in a continuation's trail, in characters.
pub(crate) const MAX_SEED_SYMBOL: usize = 64;

/// A chain of account-trace seeds ("hash → address (SYMBOL)", as reports write them)
/// separated by " > ", each checked and normalised, at most `MAX_TRAIL` long.
pub(crate) fn normalize_account_trail(chain: Chain, text: &str) -> Result<String> {
    let parts = text
        .split(" > ")
        .map(|part| {
            let (part, mark) = marked(part);
            let bad = || ServiceError::invalid(format!("not a trace seed: {part}"));
            // A trace from several starts (ADR-0095): its count, first start and symbol.
            let (count, one) = several_starts(part);
            let (hash, rest) = one.split_once('→').ok_or_else(bad)?;
            let rest = rest.trim();
            let (address, symbol) = match rest.split_once(' ') {
                Some((a, s)) => (a, Some(s.trim())),
                None => (rest, None),
            };
            let symbol = match (count, part.rsplit_once(" (")) {
                (Some(_), Some((_, s))) if symbol.is_none() => Some(format!("({s}")),
                _ => symbol.map(str::to_string),
            };
            let hash = normalize_tx_hash(chain, hash.trim())?;
            let address = Address::parse(chain, address.trim_end_matches(';'))?;
            let start = match count {
                Some(n) => format!("{n} starts: {hash} → {address}; …"),
                None => format!("{hash} → {address}"),
            };
            let seed = match symbol {
                None => start,
                // The symbol is the token contract's own text, as the trace wrote it in its
                // seed (`UNI-V2`, `USD₮0`, `?` for none): kept as it is, bounded and plain.
                Some(s) => {
                    let sym = s
                        .strip_prefix('(')
                        .and_then(|s| s.strip_suffix(')'))
                        .map(str::trim)
                        .filter(|s| {
                            !s.is_empty()
                                && s.chars().count() <= MAX_SEED_SYMBOL
                                && !s.chars().any(char::is_control)
                                && !labels::invisible_or_direction(s)
                        })
                        .ok_or_else(bad)?;
                    format!("{start} ({sym})")
                }
            };
            Ok((seed, mark))
        })
        .collect::<Result<_>>()?;
    Ok(joined(parts))
}

/// A seed text of a trace from several starts ("N starts: first; second; …", ADR-0095): the
/// count and the first start's text (an account seed's symbol, after the last start, is not
/// part of it). A trail keeps the count and the first start: "N starts: first; …".
fn several_starts(text: &str) -> (Option<u32>, &str) {
    let Some((count, starts)) = text.trim().split_once(" starts: ") else {
        return (None, text);
    };
    match count.parse::<u32>() {
        Ok(n) if n >= 2 => (
            Some(n),
            starts.split("; ").next().unwrap_or_default().trim(),
        ),
        _ => (None, text),
    }
}

/// A trace seed as written in reports ("txid", "txid:vout" or "txid → address"), checked and
/// normalised so only a real seed is recorded as the trace a continuation came from.
fn normalize_seed(text: &str) -> Result<String> {
    if let (Some(n), first) = several_starts(text) {
        return Ok(format!("{n} starts: {}; …", normalize_seed(first)?));
    }
    let (tx, address) = match text.split_once('→') {
        Some((tx, address)) => (tx.trim(), Some(address.trim())),
        None => (text.trim(), None),
    };
    let (txid, vout) = match tx.split_once(':') {
        Some((txid, vout)) => {
            let vout: u32 = vout
                .parse()
                .map_err(|_| ServiceError::invalid(format!("not an output number: {vout}")))?;
            (txid, Some(vout))
        }
        None => (tx, None),
    };
    let txid = normalize_txid(txid)?;
    Ok(match (vout, address) {
        (Some(_), Some(_)) => {
            return Err(ServiceError::invalid(format!("not a trace seed: {text}")));
        }
        (Some(vout), None) => format!("{txid}:{vout}"),
        (None, Some(address)) => format!(
            "{txid} → {}",
            Address::parse(Chain::Bitcoin, address)?.as_str()
        ),
        (None, None) => txid,
    })
}

/// An address on the chain named, or, without one, on the chain its form says (a `0x` address
/// is Ethereum's): labels are kept per chain (audit LA-11).
pub(crate) fn address_on(chain: Option<Chain>, text: &str) -> Result<Address> {
    Ok(match chain {
        Some(chain) => Address::parse(chain, text.trim())?,
        None => Address::detect(text)?,
    })
}

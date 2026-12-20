//! Deposit-address detection on Tron (ADR-0096 part B): the row measured on addresses OKX's
//! own reserve files list, recomputed from `okx-tron.json.gz` by replaying each recording.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, Chain, Confidence};
use ct_trace::NoLabels;
use ct_trace::account::deposit_probe;
use ct_trace::account::testing::AccountReplay;

use super::corpus::{OKX_TRON_SAMPLE, OkxTronCorpus, TRON_USDT};
use super::{Row, plural, thousands};

pub async fn okx_tron_row(c: &OkxTronCorpus, failures: &mut Vec<String>) -> Row {
    if c.sample_size != OKX_TRON_SAMPLE || c.drawn.len() != c.sample_size {
        failures.push(format!(
            "okx-tron: {} drawn for a sample of {}, ADR-0096 sets {OKX_TRON_SAMPLE}",
            c.drawn.len(),
            c.sample_size
        ));
    }
    if c.token != TRON_USDT {
        failures.push("okx-tron: not measured on USDT".into());
    }
    let keys: Vec<&str> = c
        .cases
        .iter()
        .map(|k| k.address.as_str())
        .chain(c.excluded.iter().map(|e| e.key.as_str()))
        .collect();
    if keys.len() != c.drawn.len()
        || keys.iter().copied().collect::<BTreeSet<_>>()
            != c.drawn.iter().map(|d| d.as_str()).collect::<BTreeSet<_>>()
    {
        failures.push("okx-tron: a drawn address is not exactly one of case or left out".into());
    }

    let stop = ct_trace::account::AccountTraceConfig::default().stop_confidence;
    let token = Address::parse(Chain::Tron, TRON_USDT).expect("USDT");
    let mut stopped: BTreeMap<String, usize> = BTreeMap::new();
    let mut missed: Vec<String> = Vec::new();
    let mut undecided: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut recipients: BTreeMap<usize, usize> = BTreeMap::new();
    let mut blocks: BTreeSet<u64> = BTreeSet::new();
    let mut checked_by: BTreeSet<&str> = BTreeSet::new();
    for case in &c.cases {
        let Ok(address) = Address::parse(Chain::Tron, &case.address) else {
            failures.push(format!("okx-tron: {} is not a Tron address", case.address));
            continue;
        };
        blocks.extend(case.config.as_of_height);
        checked_by.extend(case.checked_by.iter().map(|s| s.as_str()));
        let replay = AccountReplay::new(case.recording.clone());
        let probe = deposit_probe(
            &replay,
            &NoLabels,
            &address,
            Some(&token),
            case.config.clone(),
        )
        .await;
        if !replay.misses().is_empty() {
            failures.push(format!(
                "okx-tron: {}: the check now reads what the corpus does not hold ({}): rebuild",
                case.address,
                replay.misses().join(", ")
            ));
        }
        match (probe.outcome.as_str(), probe.confidence) {
            ("deposit", Some(level)) if level >= stop => {
                *stopped
                    .entry(
                        if level >= Confidence::High {
                            "high"
                        } else {
                            "medium"
                        }
                        .to_string(),
                    )
                    .or_default() += 1;
            }
            ("deposit", _) | ("not_deposit", _) => {
                *recipients.entry(probe.recipients.len()).or_default() += 1;
                missed.push(format!(
                    "`{}` ({})",
                    case.address,
                    if probe.outcome == "deposit" {
                        "a deposit address at Low: noted, followed".to_string()
                    } else {
                        format!(
                            "paid {}",
                            plural(probe.recipients.len(), "address", "addresses")
                        )
                    }
                ));
            }
            ("no_payment", _) => *undecided.entry("never paid USDT out").or_default() += 1,
            ("history_too_long", _) => {
                *undecided
                    .entry("a history past the trace's limit (a trace ends there as a busy wallet)")
                    .or_default() += 1
            }
            (other, _) => failures.push(format!("okx-tron: {}: outcome {other}", case.address)),
        }
    }
    let n_stopped: usize = stopped.values().sum();
    let errors = missed.len();
    let n = n_stopped + errors;
    let list = |m: &BTreeMap<String, usize>| {
        m.iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let left = if c.excluded.is_empty() {
        "none left out".to_string()
    } else {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        for e in &c.excluded {
            // The reason's first words: the rest names the address's own data.
            *by.entry(e.reason.split(':').next().unwrap_or(&e.reason))
                .or_default() += 1;
        }
        format!(
            "{} left out ({})",
            c.excluded.len(),
            by.iter()
                .map(|(r, k)| format!("{k}: {r}"))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let entities = if n > 0 {
        BTreeMap::from([("OKX".to_string(), n)])
    } else {
        BTreeMap::new()
    };
    let up_to = format!(
        "{} {}",
        if blocks.len() == 1 { "block" } else { "blocks" },
        blocks
            .iter()
            .map(|b| thousands(*b))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Row {
        id: "deposit-okx-tron",
        title: "Deposit-address detection on Tron: addresses OKX lists as its own".into(),
        decision: "whether a trace that reaches an address stops there by the deposit-address \
                   rule (§4.1, §4.5 rule 15: every payment of the asset to one busy or \
                   custodial wallet, at most 1% left behind, received from another address). \
                   An error lets the trace go on into the exchange's collecting wallets as if \
                   the customer still held the funds."
            .into(),
        level: "Medium or above (the engine's stop level); the stops per level are under Result."
            .into(),
        question: "Does the deposit check, run alone on the address's USDT history as a \
                   forward trace that reached it would run it (`deposit_probe`, the app's \
                   default settings, labels off), call it a deposit address at the stop level? \
                   Not a deposit address is an error; an address that never paid USDT out \
                   cannot be judged by a forwarding rule and is listed, not counted."
            .into(),
        cases: format!(
            "One case is one Tron address of the built-in set `okx-deposits` (ADR-0062): the \
             rows of OKX's reserve files, each signed \"I am an OKX address\", that held under \
             10,000 USDT when listed. Population: the set's {} addresses (the file's SHA-256 \
             is in the corpus). Drawn: the first {} in the order of \
             SHA-256(\"chaintrail/error-rates/v1/okx-tron/\" + the address's 20 bytes in hex); \
             {left}. Read {} through the app's own keyless reader up to {} (one block a run of the \
             builder), and checked \
             by \"Verify facts\" against {}{}; every case replays from its recording to the \
             same answer. This sample is not the one ADR-0053 measured the rule on, which stays out \
             of the repository as a held-out set.",
            thousands(c.population),
            c.drawn.len(),
            c.read,
            up_to,
            if checked_by.is_empty() {
                "no second source".to_string()
            } else {
                checked_by.iter().copied().collect::<Vec<_>>().join(" and ")
            },
            match c.cases.iter().filter(|k| k.checked_by.is_empty()).count() {
                0 => String::new(),
                k => format!(
                    " ({k} of the {} read were not checked: their recordings hold more \
                     transactions than the builder checks on a keyless source)",
                    c.cases.len()
                ),
            },
        ),
        truth: "OKX's own monthly reserve files (`tools/import_address_sets.py`, \
                `docs/LABEL_SOURCES.md`): the exchange states each address is its own. Limits: \
                the files do not say what an address is for; a row with a small balance is a \
                customer's deposit address as a rule, but OKX's operating wallets with a small \
                USDT balance are in the set too (ADR-0053 found such rows among the ether \
                ones); one exchange's practice on one chain and one token. Independent of the \
                rule: the rule reads only the address's payments and its destination's counts; \
                labels are off, so OKX's listed collecting wallets count only by their \
                activity. Not held out for the rule as it stands: ADR-0053 changed the rule \
                after measuring it on another sample of this list (with labels on)."
            .into(),
        result: format!(
            "{} of {n}. Stopped as a deposit address: {}. Not stopped: {}{}. Not decided, and \
             not in n: {}.",
            plural(errors, "error", "errors"),
            if stopped.is_empty() {
                "none".to_string()
            } else {
                list(&stopped)
            },
            if missed.is_empty() {
                "none".to_string()
            } else {
                missed.join("; ")
            },
            if recipients.is_empty() {
                String::new()
            } else {
                format!(
                    " (by the number of addresses paid: {})",
                    recipients
                        .iter()
                        .map(|(k, v)| format!("{k}: {v}"))
                        .collect::<Vec<_>>()
                        .join("; ")
                )
            },
            if undecided.is_empty() {
                "none".to_string()
            } else {
                undecided
                    .iter()
                    .map(|(k, v)| format!("{v}: {k}"))
                    .collect::<Vec<_>>()
                    .join("; ")
            },
        ),
        errors,
        n,
        independent: entities.clone(),
        entities,
        entity_note: "one exchange, whose wallets collect every deposit here.".into(),
        not_covered: "other exchanges; Ethereum (OKX's Ethereum deposit addresses were not \
                      read: it needs the user's keys); other tokens and TRX; the rule with \
                      labels on, where sweeps to several listed wallets of one exchange count \
                      (ADR-0053); whether the rule wrongly stops at a person's own wallet (see \
                      Not measured); a trace that reaches the address with other checks \
                      before the deposit rule (a contract, a busy wallet)."
            .into(),
    }
}

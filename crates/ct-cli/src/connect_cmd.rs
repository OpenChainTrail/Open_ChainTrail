//! `btc connect`: a handful of addresses compared (ADR-0115), as text or JSON.

use std::fmt::Write as _;

use anyhow::Result;
use ct_core::time::format_utc;
use ct_core::{Chain, Confidence};
use ct_labels::LabelIndex;
use ct_providers::{AccountProvider, BitcoinProvider};
use ct_service::connect::{
    AccountConnectRequest, ConnectAnswer, ConnectRequest, ConnectSearchEnd, ConnectSetAsideView,
    ConnectView, compare, compare_accounts,
};

/// Said once wherever wallets are given one owner.
const CAN_BE_WRONG: &str = "How this can be wrong: two people who build one transaction together (a trade, a PayJoin, a \
     Lightning channel), a payment to two other people whose second part looks like change, customers of a service that signs for them, and the victims of someone who stole the keys of \
     several people look the same as one owner.";

/// Of `count` transactions, those not listed.
fn more(count: u32, listed: &[String]) -> String {
    match count as usize - listed.len() {
        0 => String::new(),
        n => format!(" and {n} more"),
    }
}

pub async fn run(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    req: &ConnectRequest,
    json: bool,
) -> Result<String> {
    let v = compare(
        provider,
        labels,
        &req.addresses,
        req.limits()?,
        &mut |_| {},
        &std::sync::atomic::AtomicBool::new(false),
    )
    .await?;
    print(&v, json)
}

/// The same on an account chain, where only dealings are listed.
pub async fn run_account(
    provider: &dyn AccountProvider,
    labels: &LabelIndex,
    req: &AccountConnectRequest,
    json: bool,
) -> Result<String> {
    let stop = std::sync::atomic::AtomicBool::new(false);
    let v = compare_accounts(provider, labels, req, &mut |_| {}, &stop).await?;
    let mut out = print(&v, json)?;
    if !json {
        writeln!(
            out,
            "{}",
            if v.chain == Chain::Tron {
                "On Tron only one key that signed for two accounts joins them: proof of control, not of one person.".into()
            } else {
                format!(
                    "On {} OpenChainTrail has no tested sign that proves one owner: it lists only who dealt with whom.",
                    v.chain.display_name()
                )
            }
        )?;
    }
    Ok(out)
}

/// Which of them has full control over which (Tron, ADR-0142): a fact that joins nobody.
fn print_controls(out: &mut String, v: &ConnectView) -> Result<()> {
    for c in &v.controls {
        writeln!(
            out,
            "\n{} has full control over {}: its key alone can move everything there and change who may.{}",
            c.holder,
            c.over,
            if c.own_key {
                " The account's own key can too."
            } else {
                " The account's own key alone no longer has that right."
            }
        )?;
    }
    Ok(())
}

fn print_links(out: &mut String, v: &ConnectView) -> Result<()> {
    writeln!(out, "\nLinks")?;
    for l in &v.links {
        let kind = serde_json::to_value(l.kind)?;
        writeln!(
            out,
            "  {} ({}): {}{}, {}, tx {}{}",
            kind.as_str().unwrap_or_default().replace('_', " "),
            l.claim.confidence(),
            l.wallets.join(" and "),
            l.via
                .as_ref()
                .map(|a| format!(" via {a}"))
                .or(l
                    .change
                    .as_ref()
                    .map(|a| format!(" (the change went to {a})")))
                .unwrap_or_default(),
            format_utc(l.time),
            l.txids.join(", "),
            more(l.tx_count, &l.txids)
        )?;
    }
    Ok(())
}

fn print(v: &ConnectView, json: bool) -> Result<String> {
    let mut out = String::new();
    if json {
        writeln!(out, "{}", serde_json::to_string_pretty(v)?)?;
        return Ok(out);
    }
    let low = v
        .groups
        .iter()
        .any(|g| g.claim.confidence() == Confidence::Low);
    writeln!(
        out,
        "{}",
        match v.answer {
            ConnectAnswer::All if v.chain == Chain::Tron =>
                "Keys that signed for several of them join all of them.",
            ConnectAnswer::Some if v.chain == Chain::Tron =>
                "Keys that signed for several of them join some of them.",
            ConnectAnswer::All if low =>
                "Possibly one owner behind all of them (an inference of low confidence).",
            ConnectAnswer::Some if low =>
                "Some of them possibly have one owner (an inference of low confidence); the rest are not joined to them.",
            ConnectAnswer::All => "Probably one owner behind all of them (an inference).",
            ConnectAnswer::Some =>
                "Some of them probably have one owner (an inference); the rest are not joined to them.",
            _ if !v.controls.is_empty() =>
                "One of them has full control over another: a fact, read from the account. That does not show one owner.",
            ConnectAnswer::Weak =>
                "Only weak links: they dealt with each other or with the same address, which does not show one owner.",
            ConnectAnswer::NoneFound =>
                "No link found in what was read. That does not mean they are unconnected.",
        }
    )?;
    for (n, g) in v.groups.iter().enumerate() {
        writeln!(
            out,
            "\nGroup {} ({} confidence)",
            n + 1,
            g.claim.confidence()
        )?;
        for a in &g.members {
            writeln!(out, "  {a}")?;
        }
        for a in &g.between {
            writeln!(out, "  {a}  (not asked about; found between them)")?;
        }
        if g.maybe_service {
            writeln!(
                out,
                "  The owner can be a service: then its customers are different people."
            )?;
        }
        if let Some(s) = &g.swept_into {
            writeln!(
                out,
                "  Their coins were swept together into {}, a busy address ({} transactions), as a service gathers \
                 deposits: the holder is possibly a service, and its customers are different people.",
                s.address, s.tx_count
            )?;
        }
    }
    for n in v.groups.iter().filter_map(|g| g.emptied_among) {
        writeln!(
            out,
            "\n{n} wallets were emptied in one go: the holder is possibly a service, and its customers are different people."
        )?;
    }
    if !v.groups.is_empty() && v.chain == Chain::Bitcoin {
        writeln!(out, "\n{CAN_BE_WRONG}")?;
    }
    print_controls(&mut out, v)?;
    print_links(&mut out, v)?;
    for w in &v.waves {
        writeln!(
            out,
            "\n{} addresses were emptied into {} from {} to {}; {} of them were asked about.",
            w.count,
            w.to,
            format_utc(w.from_time),
            format_utc(w.to_time),
            w.asked.len()
        )?;
    }
    if let Some(s) = &v.search {
        writeln!(
            out,
            "\nLooked further out: {} other wallets read; {}.",
            s.read,
            match s.end {
                ConnectSearchEnd::Joined => "all of them are joined".into(),
                ConnectSearchEnd::Limit => format!(
                    "--max-wallets {} was reached: a higher one looks further",
                    s.max_wallets
                ),
                ConnectSearchEnd::StepLimit => format!(
                    "--max-steps {} was reached: a higher one looks further",
                    s.max_steps
                ),
                ConnectSearchEnd::NothingLeft => "no strong sign leads further".into(),
                ConnectSearchEnd::Stopped => "stopped before the end".into(),
                ConnectSearchEnd::Refused => "the data source stopped answering".into(),
            }
        )?;
        for o in &s.others {
            writeln!(
                out,
                "  {} the same holder, who can be a service, as {} ({} confidence, an inference): {} more, such as {}",
                if o.claim.confidence() == Confidence::Low {
                    "Possibly"
                } else {
                    "Probably"
                },
                o.of.join(", "),
                o.claim.confidence(),
                o.count,
                o.others[..o.others.len().min(3)].join(", ")
            )?;
        }
        if v.groups.is_empty() && !s.others.is_empty() {
            writeln!(out, "  {CAN_BE_WRONG}")?;
        }
    }
    writeln!(out, "\nLooked at and not counted")?;
    for s in &v.set_aside {
        match s {
            ConnectSetAsideView::Named {
                address,
                entity,
                used_by,
            } => writeln!(
                out,
                "  {address}: labelled {entity}, used by {}",
                used_by.len()
            )?,
            ConnectSetAsideView::Busy {
                address,
                tx_count,
                at_least,
                used_by,
            } => writeln!(
                out,
                "  {address}: busy ({}{tx_count} transactions), used by {}",
                if *at_least { "at least " } else { "" },
                used_by.len()
            )?,
            ConnectSetAsideView::Contract { address, used_by } => {
                writeln!(out, "  {address}: a contract, used by {}", used_by.len())?
            }
            ConnectSetAsideView::Payer { address, used_by } => {
                writeln!(out, "  {address}: paid {} of them", used_by.len())?
            }
            ConnectSetAsideView::CoinJoin {
                txids, tx_count, ..
            } => writeln!(
                out,
                "  {}{}: a CoinJoin",
                txids.join(", "),
                more(*tx_count, txids)
            )?,
            ConnectSetAsideView::Trade {
                txids, tx_count, ..
            } => writeln!(
                out,
                "  {}{}: a purchase between two parties",
                txids.join(", "),
                more(*tx_count, txids)
            )?,
            ConnectSetAsideView::Deposit {
                txids, tx_count, ..
            } => writeln!(
                out,
                "  {}{}: a deposit two traders lock up together",
                txids.join(", "),
                more(*tx_count, txids)
            )?,
        }
    }
    print_limits(&mut out, v)?;
    Ok(out)
}

/// What was not read, and so can hold a link that is not said.
fn print_limits(out: &mut String, v: &ConnectView) -> Result<()> {
    for a in v.addresses.iter().filter(|a| !a.whole) {
        if v.chain != Chain::Bitcoin && a.read == 0 {
            writeln!(
                out,
                "None of the newest movements read of {} is a payment that counts here.",
                a.address
            )?;
            continue;
        }
        if v.chain != Chain::Bitcoin {
            writeln!(
                out,
                "Only the newest {} movements of {} were read.",
                a.read, a.address
            )?;
            continue;
        }
        writeln!(
            out,
            "Only the newest {} of {} transactions of {} were read.",
            a.read, a.tx_count, a.address
        )?;
    }
    if v.not_looked_at > 0 {
        writeln!(
            out,
            "{} more address{} that several of them used {} not looked at.",
            v.not_looked_at,
            if v.not_looked_at == 1 { "" } else { "es" },
            if v.not_looked_at == 1 { "was" } else { "were" }
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn addresses_left_out_at_the_limit_are_said() {
        let of = |n: u32| {
            let v = serde_json::json!({
                "chain": "bitcoin", "answer": "none_found", "addresses": [], "groups": [],
                "controls": [], "links": [], "waves": [], "set_aside": [],
                "not_looked_at": n, "search": null, "source": "test",
            });
            super::print(&serde_json::from_value(v).unwrap(), false).unwrap()
        };
        assert!(of(2).contains("2 more addresses that several of them used were not looked at."));
        assert!(of(1).contains("1 more address that several of them used was not looked at."));
        assert!(!of(0).contains("not looked at"));
    }
}

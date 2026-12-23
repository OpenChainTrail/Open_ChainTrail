//! `btc connect`: a handful of addresses compared (ADR-0115), as text or JSON.

use std::fmt::Write as _;

use anyhow::Result;
use ct_core::time::format_utc;
use ct_labels::LabelIndex;
use ct_providers::BitcoinProvider;
use ct_service::connect::{ConnectAnswer, ConnectSearchEnd, ConnectSetAsideView, compare};

pub async fn run(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    addresses: &[String],
    json: bool,
) -> Result<String> {
    let v = compare(
        provider,
        labels,
        addresses,
        &mut |_| {},
        &std::sync::atomic::AtomicBool::new(false),
    )
    .await?;
    let mut out = String::new();
    if json {
        writeln!(out, "{}", serde_json::to_string_pretty(&v)?)?;
        return Ok(out);
    }
    writeln!(
        out,
        "{}",
        match v.answer {
            ConnectAnswer::All => "Probably one owner behind all of them (an inference).",
            ConnectAnswer::Some =>
                "Some of them probably have one owner (an inference); the rest are not joined to them.",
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
    }
    writeln!(out, "\nLinks")?;
    for l in &v.links {
        let kind = serde_json::to_value(l.kind)?;
        writeln!(
            out,
            "  {} ({}): {} and {}{}, {}, tx {}",
            kind.as_str().unwrap_or_default().replace('_', " "),
            l.claim.confidence(),
            l.a,
            l.b,
            l.via
                .as_ref()
                .map(|a| format!(" via {a}"))
                .unwrap_or_default(),
            format_utc(l.time),
            l.txids.join(", ")
        )?;
    }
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
                ConnectSearchEnd::Joined => "all of them are joined",
                ConnectSearchEnd::Limit => "the limit was reached",
                ConnectSearchEnd::NothingLeft => "no strong sign leads further",
                ConnectSearchEnd::Stopped => "stopped before the end",
                ConnectSearchEnd::Refused => "the data source stopped answering",
            }
        )?;
        for o in &s.others {
            writeln!(
                out,
                "  Probably the same owner as {}: {} more, such as {}",
                o.of.join(", "),
                o.count,
                o.others[..o.others.len().min(3)].join(", ")
            )?;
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
                used_by,
            } => writeln!(
                out,
                "  {address}: busy ({tx_count} transactions), used by {}",
                used_by.len()
            )?,
            ConnectSetAsideView::Payer { address, used_by } => {
                writeln!(out, "  {address}: paid {} of them", used_by.len())?
            }
            ConnectSetAsideView::CoinJoin { txid, .. } => writeln!(out, "  {txid}: a CoinJoin")?,
            ConnectSetAsideView::Trade { txid, .. } => {
                writeln!(out, "  {txid}: a purchase between two parties")?
            }
        }
    }
    for a in v.addresses.iter().filter(|a| !a.whole) {
        writeln!(
            out,
            "Only the newest {} of {} transactions of {} were read.",
            a.read, a.tx_count, a.address
        )?;
    }
    Ok(out)
}

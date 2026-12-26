//! `labels`: look up, list, add and update address labels.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use ct_core::{Address, Chain, Confidence, EntityCategory};
use ct_labels::LabelIndex;
use ct_service::views::{LabelLookOutcome, LabelLookView, LabelUpdateView};

/// The labels fetched last or the built-in ones, then the user's folder, then any extra folder
/// given on the command line.
pub fn load_index(extra: Option<&Path>) -> Result<LabelIndex> {
    let (labels, problems) = ct_service::labels::load_index(extra).context("loading labels")?;
    for p in problems {
        eprintln!("warning: {p}");
    }
    Ok(labels.index)
}

/// The addresses a lookup asks about: on the chain named, or, without one, on the chain the
/// address's form says; a `0x` address then on Ethereum and every rollup, since labels are kept
/// per chain and one hex address is often another party's on each.
fn lookup_addresses(input: &str, chain: Option<&str>) -> Result<Vec<Address>> {
    if let Some(c) = chain {
        return Ok(vec![Address::parse(parse_chain(c)?, input.trim())?]);
    }
    let address = Address::detect(input)?;
    if address.chain() != Chain::Ethereum {
        return Ok(vec![address]);
    }
    std::iter::once(Chain::Ethereum)
        .chain(Chain::ROLLUPS)
        .map(|c| Ok(Address::parse(c, address.as_str())?))
        .collect()
}

/// The address a label is added for: a `0x` address needs its chain named.
fn add_address(input: &str, chain: Option<&str>) -> Result<Address> {
    match chain {
        Some(c) => Ok(Address::parse(parse_chain(c)?, input.trim())?),
        None => {
            let address = Address::detect(input)?;
            if address.chain().is_evm() {
                anyhow::bail!(
                    "a 0x address is used on Ethereum, Arbitrum One, OP Mainnet and Base, often by \
                     different parties: say which with --chain ethereum|arbitrum|optimism|base"
                );
            }
            Ok(address)
        }
    }
}

fn parse_chain(s: &str) -> Result<Chain> {
    s.parse::<Chain>()
        .map_err(|e| anyhow::anyhow!("{e} (bitcoin, ethereum, tron, arbitrum, optimism or base)"))
}

pub fn lookup(index: &LabelIndex, input: &str, chain: Option<&str>, json: bool) -> Result<String> {
    let addresses = lookup_addresses(input, chain)?;
    let mut out = String::new();
    if json {
        let rows: Vec<_> = addresses
            .iter()
            .flat_map(|a| index.all(a).into_iter().map(move |r| (a.chain(), r)))
            .map(|(chain, r)| {
                serde_json::json!({
                    "chain": chain, "entity": r.entity, "category": r.category,
                    "confidence": r.confidence, "pack": r.pack_id, "source": r.source,
                    "as_of": r.as_of, "note": r.note,
                })
            })
            .collect();
        writeln!(out, "{}", serde_json::to_string_pretty(&rows)?)?;
        return Ok(out);
    }
    for address in &addresses {
        lookup_text(&mut out, index, address)?;
    }
    Ok(out)
}

fn lookup_text(out: &mut String, index: &LabelIndex, address: &Address) -> Result<()> {
    let labels = index.all(address);
    writeln!(out, "{} address {address}", address.chain())?;
    if labels.is_empty() {
        writeln!(
            out,
            "No labels. (Absence of a label means unknown, not innocent.)"
        )?;
    }
    // Labels that read the same (name, category, confidence, who stands behind it, whether the
    // source still lists it) are one line with their sources counted; each source is listed
    // under it (before: one Binance wallet printed five times, once per pack).
    let mut groups: Vec<Vec<&ct_labels::LabelRecord>> = Vec::new();
    for r in &labels {
        let same = |g: &&mut Vec<&ct_labels::LabelRecord>| {
            let h = g[0];
            h.entity == r.entity
                && h.category == r.category
                && h.confidence == r.confidence
                && h.basis == r.basis
                && h.listed_to.is_some() == r.listed_to.is_some()
        };
        match groups.iter_mut().find(same) {
            Some(g) => g.push(r),
            None => groups.push(vec![r]),
        }
    }
    for g in groups {
        let r = g[0];
        if g.len() == 1 {
            writeln!(
                out,
                "  {} [{:?}] · {} confidence · pack {}{}",
                r.entity,
                r.category,
                r.confidence,
                r.pack_id,
                as_of(r)
            )?;
            source_lines(out, r, "    ")?;
            continue;
        }
        writeln!(
            out,
            "  {} [{:?}] · {} confidence · {} sources",
            r.entity,
            r.category,
            r.confidence,
            g.len()
        )?;
        for s in &g {
            writeln!(out, "    pack {}{}", s.pack_id, as_of(s))?;
            source_lines(out, s, "      ")?;
        }
    }
    Ok(())
}

fn as_of(r: &ct_labels::LabelRecord) -> String {
    r.as_of
        .as_deref()
        .map(|d| format!(" (as of {d})"))
        .unwrap_or_default()
}

/// One source's caution, note, listing dates and where to check it, each on its own line.
fn source_lines(out: &mut String, r: &ct_labels::LabelRecord, indent: &str) -> Result<()> {
    if let Some(c) = &r.caution {
        writeln!(out, "{indent}caution {c}")?;
    }
    if let Some(n) = &r.note {
        writeln!(out, "{indent}note   {n}")?;
    }
    match (&r.listed_from, &r.listed_to) {
        (Some(from), Some(to)) => writeln!(out, "{indent}listed {from} to {to}")?,
        (Some(from), None) => writeln!(out, "{indent}listed since {from}")?,
        (None, Some(to)) => writeln!(out, "{indent}listed until {to}")?,
        (None, None) => {}
    }
    writeln!(out, "{indent}source {}", r.source)?;
    for l in ct_labels::links_of(&r.entity) {
        writeln!(out, "{indent}linked {}", l.text)?;
        writeln!(out, "{indent}       {}", l.sources.join(" "))?;
    }
    Ok(())
}

pub fn packs(index: &LabelIndex) -> Result<String> {
    let mut out = String::new();
    writeln!(
        out,
        "{} labelled addresses in {} packs",
        index.len(),
        index.packs().len()
    )?;
    for p in index.packs() {
        // A list of contract codes, of keys, of change addresses or of wallets that pay fees
        // names no address (ADR-0127, ADR-0132, ADR-0149, ADR-0150).
        let (count, what) = match (p.labels, p.codes, p.keys) {
            (0, 0, 0) if p.changes > 0 => (p.changes, "change"),
            (0, codes, _) if codes > 0 => (codes, "codes "),
            (0, _, keys) if keys > 0 => (keys, "keys  "),
            (0, ..) if p.lenders > 0 => (p.lenders, "payers"),
            (labels, ..) => (labels, "labels"),
        };
        writeln!(
            out,
            "  {:<28} {count:>7} {what}  {}{}",
            p.meta.id,
            p.meta.title,
            p.meta
                .as_of
                .as_deref()
                .map(|d| format!(" (as of {d})"))
                .unwrap_or_default()
        )?;
        writeln!(
            out,
            "  {:<28} {:>7}         source {}",
            "", "", p.meta.source
        )?;
        writeln!(
            out,
            "  {:<28} {:>7}         licence {} · loaded from {}",
            "", "", p.meta.licence, p.origin
        )?;
    }
    Ok(out)
}

pub struct AddArgs {
    pub address: String,
    pub chain: Option<String>,
    pub entity: String,
    pub category: String,
    pub confidence: String,
    pub note: Option<String>,
    pub source: Option<String>,
}

/// Add a label to the user's own pack (`<data dir>/labels/user.toml`).
pub fn add(args: AddArgs) -> Result<String> {
    let address = add_address(&args.address, args.chain.as_deref())?;
    let category: EntityCategory = parse_enum(&args.category, "category")?;
    let confidence: Confidence = parse_enum(&args.confidence, "confidence")?;
    let dir = ct_service::labels::user_labels_dir().context("no user data folder found")?;
    let path = ct_service::labels::add_user_label(
        &dir,
        &address,
        &args.entity,
        category,
        confidence,
        args.note,
        args.source,
    )?;
    Ok(format!(
        "Labelled {address} as {} ({category:?}, {confidence}) in {}\n",
        args.entity,
        path.display()
    ))
}

/// Remove the user's own labels of an address that give it `entity` (their pack only).
pub fn remove(address: &str, chain: Option<&str>, entity: &str) -> Result<String> {
    let address = add_address(address, chain)?;
    let dir = ct_service::labels::user_labels_dir().context("no user data folder found")?;
    let n = ct_service::labels::remove_user_label(&dir, &address, entity)?;
    Ok(format!(
        "Removed {n} label{} \"{}\" of {address} from your labels\n",
        if n == 1 { "" } else { "s" },
        entity.trim()
    ))
}

/// "My own exchange withdrawal" (ADR-0050): show, and with `save` write, the labels.
pub async fn from_withdrawal(
    service: &ct_service::AppService,
    chain: &str,
    hash: String,
    to: String,
    exchange: String,
    save: bool,
    json: bool,
) -> Result<String> {
    let view = service
        .label_from_withdrawal(ct_service::views::WithdrawalSeedRequest {
            chain: parse_enum(chain, "chain")?,
            hash,
            to,
            exchange,
            save,
        })
        .await?;
    if json {
        return Ok(serde_json::to_string_pretty(&view)?);
    }
    let mut out = String::new();
    writeln!(
        out,
        "{} withdrawal {}{}: paid {} from",
        view.exchange,
        view.hash,
        view.day
            .as_deref()
            .map(|d| format!(" of {d}"))
            .unwrap_or_default(),
        view.to
    )?;
    for w in &view.wallets {
        let state = match w.status.as_str() {
            "new" if save => "labelled now (your label)".to_string(),
            "new" => "no label yet".to_string(),
            "known" => format!("already labelled {}", view.exchange),
            _ => format!(
                "NOT labelled: already labelled {} (pack {})",
                w.labels.first().map(|l| l.entity.as_str()).unwrap_or("?"),
                w.labels.first().map(|l| l.pack.as_str()).unwrap_or("?")
            ),
        };
        writeln!(out, "  {}  {state}", w.address)?;
    }
    if save {
        writeln!(out, "{} label(s) written to your own labels.", view.saved)?;
    } else {
        writeln!(
            out,
            "Nothing written. Add --save to label the addresses without a label as {}.",
            view.exchange
        )?;
    }
    Ok(out)
}

fn parse_enum<T: serde::de::DeserializeOwned>(s: &str, what: &str) -> Result<T> {
    serde_json::from_value(serde_json::Value::String(
        s.to_lowercase().replace([' ', '-'], "_"),
    ))
    .with_context(|| format!("unknown {what}: {s}"))
}

/// Look for labels newer than those in use, on the project's releases page or in a folder.
pub async fn update(from: Option<&Path>) -> Result<String> {
    let updates = ct_service::label_update::LabelUpdates::of_this_user();
    let look = updates.look(from).await;
    update_text(&look, &updates.view(false))
}

fn update_text(look: &LabelLookView, now: &LabelUpdateView) -> Result<String> {
    let day = |t: Option<u64>| match t {
        Some(t) => format!("of {}", &ct_core::time::format_utc(t)[..10]),
        None => "built into this version".to_string(),
    };
    let mut msg = String::new();
    match look.outcome {
        LabelLookOutcome::New => {
            let f = now
                .in_use
                .as_ref()
                .context("the new labels are not in use")?;
            writeln!(
                msg,
                "New labels {} are in use: {} packs, {} of them changed since this version was built (commit {}).",
                day(Some(f.labels_of)),
                f.packs,
                f.changed,
                f.commit
            )?;
            if f.kept_built_in > 0 {
                writeln!(
                    msg,
                    "{} of them can only be read by a newer version of OpenChainTrail; here the built-in ones stay in use.",
                    f.kept_built_in
                )?;
            }
        }
        LabelLookOutcome::NoNewer => {
            writeln!(
                msg,
                "Nothing newer: the labels in use are {}.",
                day(now.labels_of)
            )?;
        }
        LabelLookOutcome::NeedsNewerVersion => {
            writeln!(
                msg,
                "Newer labels need a newer version of OpenChainTrail; the labels in use stay as they are, {}.",
                day(now.labels_of)
            )?;
        }
        LabelLookOutcome::Failed => anyhow::bail!(
            "no new labels: {}. The labels in use stay as they are, {}.",
            look.detail.as_deref().unwrap_or("the look for them failed"),
            day(now.labels_of)
        ),
    }
    if let Some(v) = &now.newer_version {
        writeln!(msg, "OpenChainTrail {} is out: {}", v.version, v.page)?;
    }
    Ok(msg)
}

/// Build the OFAC pack from a local `SDN.XML` or a fresh download, and write it.
pub async fn update_ofac(file: Option<&Path>, out: Option<&Path>) -> Result<String> {
    let xml = match file {
        Some(f) => {
            std::fs::read_to_string(f).with_context(|| format!("reading {}", f.display()))?
        }
        None => ct_service::labels::download_ofac().await?,
    };
    let path = match out {
        Some(p) => p.to_path_buf(),
        None => ct_service::labels::user_labels_dir()
            .context("no user data folder found; use --out")?
            .join("ofac-sdn.toml"),
    };
    let (pack, stats) = ct_service::labels::write_ofac_pack(&xml, &path)?;
    let mut msg = format!(
        "OFAC SDN list of {}: {} addresses from {} entries written to {}\n",
        pack.pack.as_of.as_deref().unwrap_or("?"),
        stats.addresses,
        stats.entries,
        path.display()
    );
    if !stats.unsupported.is_empty() {
        let skipped: Vec<String> = stats
            .unsupported
            .iter()
            .map(|(c, n)| format!("{c} {n}"))
            .collect();
        writeln!(
            msg,
            "Skipped (chains not supported yet): {}",
            skipped.join(", ")
        )?;
    }
    for r in &stats.reassigned {
        writeln!(msg, "Kept on the chain its format shows: {r}")?;
    }
    for i in &stats.invalid {
        writeln!(msg, "Skipped invalid address: {i}")?;
    }
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX: &str = "0x00000000000000000000000000000000000000aa";

    /// What `labels update` prints: the date of the labels in use whatever the look came to, and
    /// a failure as one.
    #[test]
    fn an_update_says_which_labels_are_in_use() {
        let look = |outcome, detail: Option<&str>| LabelLookView {
            at: 0,
            outcome,
            detail: detail.map(str::to_string),
        };
        let mut now = LabelUpdateView {
            available: true,
            automatic: false,
            by_itself: false,
            labels_of: Some(1_798_329_600),
            in_use: None,
            looking: false,
            last_look: None,
            next_look: None,
            to_say: false,
            newer_version: None,
        };
        let same = update_text(&look(LabelLookOutcome::NoNewer, None), &now).unwrap();
        assert_eq!(
            same,
            "Nothing newer: the labels in use are of 2026-12-27.\n"
        );
        let failed = look(
            LabelLookOutcome::Failed,
            Some("GitHub has no file labels.json there"),
        );
        let e = update_text(&failed, &now).unwrap_err().to_string();
        assert!(
            e.contains("no file labels.json") && e.contains("of 2026-12-27"),
            "{e}"
        );
        now.in_use = Some(ct_service::views::LabelFileView {
            edition: 1_798_500_000,
            labels_of: 1_798_329_600,
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            packs: 137,
            changed: 5,
            kept_built_in: 1,
        });
        now.newer_version = Some(ct_service::views::NewerVersionView {
            version: "0.2.0".into(),
            published: None,
            page: "https://example.org/releases".into(),
        });
        let new = update_text(&look(LabelLookOutcome::New, None), &now).unwrap();
        for part in [
            "of 2026-12-27 are in use",
            "137 packs, 5 of them",
            "1 of them can only",
            "OpenChainTrail 0.2.0 is out",
        ] {
            assert!(new.contains(part), "{new}");
        }
        let later = update_text(&look(LabelLookOutcome::NeedsNewerVersion, None), &now).unwrap();
        assert!(
            later.contains("need a newer version of OpenChainTrail"),
            "{later}"
        );
    }

    fn chains(v: Vec<Address>) -> Vec<Chain> {
        v.into_iter().map(|a| a.chain()).collect()
    }

    #[test]
    fn a_0x_lookup_asks_every_evm_chain_unless_one_is_named() {
        assert_eq!(
            chains(lookup_addresses(HEX, None).unwrap()),
            [
                Chain::Ethereum,
                Chain::Arbitrum,
                Chain::Optimism,
                Chain::Base
            ]
        );
        assert_eq!(
            chains(lookup_addresses(HEX, Some("base")).unwrap()),
            [Chain::Base]
        );
        assert_eq!(
            chains(lookup_addresses("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", None).unwrap()),
            [Chain::Bitcoin]
        );
        assert!(lookup_addresses(HEX, Some("tron")).is_err());
        assert!(lookup_addresses(HEX, Some("polygon")).is_err());
    }

    #[test]
    fn a_0x_label_needs_its_chain() {
        assert!(add_address(HEX, None).is_err());
        assert_eq!(
            add_address(HEX, Some("optimism")).unwrap().chain(),
            Chain::Optimism
        );
        assert_eq!(
            add_address("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", None)
                .unwrap()
                .chain(),
            Chain::Bitcoin
        );
    }

    #[test]
    fn each_answer_names_its_chain() {
        let dir = std::env::temp_dir().join(format!("ct-cli-labels-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("p.toml"),
            format!(
                "[pack]\nid = \"p\"\ntitle = \"t\"\nsource = \"s\"\nlicence = \"l\"\n\
                 category = \"exchange\"\nconfidence = \"medium\"\n\n[[group]]\n\
                 entity = \"Party on Base\"\nbase = [\"{HEX}\"]\n"
            ),
        )
        .unwrap();
        let mut index = LabelIndex::new();
        index.load_dir(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let text = lookup(&index, HEX, None, false).unwrap();
        assert!(text.contains("base address"), "{text}");
        assert!(text.contains("Party on Base"), "{text}");
        assert_eq!(text.matches("No labels.").count(), 3, "{text}");
        let json: serde_json::Value =
            serde_json::from_str(&lookup(&index, HEX, None, true).unwrap()).unwrap();
        assert_eq!(json[0]["chain"], "base");
        assert_eq!(json.as_array().unwrap().len(), 1);
    }

    #[test]
    fn labels_that_read_the_same_are_one_line_with_every_source() {
        let mut index = LabelIndex::new();
        for (id, entity) in [
            ("p1", "Binance"),
            ("p2", "Binance"),
            ("p3", "Binance"),
            ("p4", "Other"),
        ] {
            index
                .add_pack_text(
                    &format!(
                        "[pack]\nid = \"{id}\"\ntitle = \"t\"\nsource = \"https://example.org/{id}\"\n\
                         licence = \"l\"\ncategory = \"exchange\"\nconfidence = \"high\"\n\n\
                         [[group]]\nentity = \"{entity}\"\nnote = \"from {id}\"\nbitcoin = \
                         [\"1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa\"]\n"
                    ),
                    &format!("{id}.toml"),
                    "extra",
                )
                .unwrap();
        }
        let text = lookup(&index, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", None, false).unwrap();
        assert_eq!(text.matches("Binance [").count(), 1, "{text}");
        assert!(
            text.contains("Binance [Exchange] · high confidence · 3 sources"),
            "{text}"
        );
        for id in ["p1", "p2", "p3"] {
            assert!(
                text.contains(&format!(
                    "    pack {id}\n      note   from {id}\n      source https://example.org/{id}\n"
                )),
                "{text}"
            );
        }
        // A label another name gives keeps its own line, as before.
        assert!(
            text.contains("  Other [Exchange] · high confidence · pack p4\n    note   from p4\n"),
            "{text}"
        );
        // The JSON answer keeps one row per label.
        let json: serde_json::Value = serde_json::from_str(
            &lookup(&index, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", None, true).unwrap(),
        )
        .unwrap();
        assert_eq!(json.as_array().unwrap().len(), 4);
    }
}

//! Companies that have to do with each other (ADR-0151): what is said beside a label's name.
//!
//! The list is `data/linked-services.toml`, written by hand, each row with its source. It says
//! something about companies and nothing about addresses: a label keeps its name, its
//! confidence and its place in a trace whatever the list says.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// How the companies are connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanyLinkKind {
    /// The first trades its customers' coins at the others.
    TradesThrough,
    /// The ledger does not tell the two apart at this wallet.
    SharesWallet,
    /// One company or group stands behind the names.
    OneCompany,
    /// One business under a later name.
    Renamed,
    /// Closed or bought; another company took its customers.
    TakenOver,
    /// Holds coins for customers of other companies.
    HoldsFor,
    /// A like name or a common past, but its own company.
    Separate,
}

/// One connection as it is said at the names it lists.
#[derive(Debug, Clone)]
pub struct CompanyLink {
    pub id: String,
    pub kind: CompanyLinkKind,
    names: Vec<String>,
    pub text: String,
    /// Who is to be asked, where that is not the named company alone; empty otherwise.
    pub ask: Vec<String>,
    pub sources: Vec<String>,
    /// The day the sources were read.
    pub checked: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    link: Vec<Row>,
}

/// How a row's source was read.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Read {
    Page,
    Search,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    kind: CompanyLinkKind,
    #[serde(rename = "between")]
    _between: Vec<String>,
    sources: Vec<String>,
    checked: String,
    #[serde(rename = "read")]
    _read: Read,
    side: Vec<Side>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Side {
    names: Vec<String>,
    #[serde(default)]
    ask: Vec<String>,
    text: String,
}

fn parse(text: &str) -> Result<Vec<CompanyLink>, toml::de::Error> {
    let file: File = toml::from_str(text)?;
    Ok(file
        .link
        .into_iter()
        .flat_map(|row| {
            let Row {
                id,
                kind,
                sources,
                checked,
                side,
                ..
            } = row;
            side.into_iter().map(move |s| CompanyLink {
                id: id.clone(),
                kind,
                names: s.names.iter().map(|n| key(n)).collect(),
                text: s.text,
                ask: s.ask,
                sources: sources.clone(),
                checked: checked.clone(),
            })
        })
        .collect())
}

/// Every connection in the built-in list.
pub fn company_links() -> &'static [CompanyLink] {
    static LINKS: LazyLock<Vec<CompanyLink>> = LazyLock::new(|| {
        parse(include_str!("../../../data/linked-services.toml"))
            .expect("the built-in list of linked companies parses (tested)")
    });
    &LINKS
}

/// A name as compared: letter case aside, and without the number an explorer gives a
/// company's wallets ("Bitstamp 3").
fn key(entity: &str) -> String {
    let e = entity.trim();
    let e = match e.rsplit_once(' ') {
        Some((name, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => e,
    };
    e.to_ascii_lowercase()
}

/// What the list says at a label's name.
pub fn links_of(entity: &str) -> impl Iterator<Item = &'static CompanyLink> + use<> {
    let key = key(entity);
    company_links()
        .iter()
        .filter(move |l| l.names.contains(&key))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn ids(entity: &str) -> Vec<&'static str> {
        links_of(entity).map(|l| l.id.as_str()).collect()
    }

    #[test]
    fn a_name_is_met_with_its_wallet_number_and_never_by_a_part_of_it() {
        assert_eq!(ids("Bitstamp 3"), ["bitstamp-robinhood"]);
        assert_eq!(ids("bitstamp"), ["bitstamp-robinhood"]);
        assert!(ids("Bitstamp: Deployer").is_empty());
        assert!(ids("Bter hack").is_empty());
        assert!(ids("Huobi Korea").is_empty(), "a company of its own");
        assert!(ids("BitMax: Old Token").is_empty());
        assert!(ids("").is_empty());
        assert!(ids("3").is_empty());
    }

    #[test]
    fn changelly_and_hitbtc_are_said_three_ways() {
        let one = |e: &str| links_of(e).next().expect("listed");
        assert_eq!(one("Changelly").kind, CompanyLinkKind::TradesThrough);
        assert!(one("Changelly").text.contains("HitBTC"));
        assert!(one("Changelly").ask.is_empty(), "Changelly itself is asked");
        assert!(one("HitBTC 2").text.contains("Changelly"));
        assert_eq!(
            one("HitBTC or Changelly").kind,
            CompanyLinkKind::SharesWallet
        );
        assert_eq!(one("HitBTC or Changelly").ask, ["HitBTC", "Changelly"]);
    }

    #[test]
    fn every_row_has_a_source_a_day_and_plain_words() {
        let mut seen = HashSet::new();
        for l in company_links() {
            assert!(!l.names.is_empty() && !l.sources.is_empty(), "{}", l.id);
            assert!(l.sources.iter().all(|s| s.starts_with("https://")));
            assert!(l.checked.len() == 10, "{}: a day", l.id);
            assert!(l.text.ends_with('.') && l.text.len() < 240, "{}", l.id);
            assert!(!l.text.contains(['—', '–', '“']), "{}", l.id);
            assert_eq!(
                l.kind == CompanyLinkKind::SharesWallet,
                l.ask.len() > 1,
                "{}: only a shared wallet asks two",
                l.id
            );
            for n in &l.names {
                assert!(
                    seen.insert((l.id.clone(), n.clone())),
                    "{}: {n} twice",
                    l.id
                );
            }
        }
    }

    /// A name nothing in the label data carries would never be shown: a spelling to correct.
    #[test]
    fn every_name_listed_is_one_the_labels_use() {
        let entities: HashSet<String> = crate::builtin_packs()
            .iter()
            .flat_map(|(_, text)| text.lines())
            .filter_map(|l| l.strip_prefix("entity = \"")?.strip_suffix('"'))
            .map(key)
            .collect();
        for l in company_links() {
            assert!(
                l.names.iter().any(|n| entities.contains(n)),
                "{}: {:?}",
                l.id,
                l.names
            );
        }
    }
}

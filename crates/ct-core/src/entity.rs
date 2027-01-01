//! Real-world entities and the labels that tie addresses to them.

use serde::{Deserialize, Serialize};

use crate::address::Address;
use crate::chain::Chain;
use crate::claim::Claim;

/// What kind of service or actor an address belongs to. Determines whether tracing stops
/// there (see `docs/TRACING.md` §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityCategory {
    Exchange,
    /// Issuer of a token (e.g. the USDT contract owner): issued tokens start there and
    /// redeemed tokens end there. An endpoint: the issuer can be asked for records.
    TokenIssuer,
    Mixer,
    Bridge,
    Dex,
    Defi,
    SwapService,
    PaymentProcessor,
    WalletService,
    MiningPool,
    Gambling,
    Darknet,
    Scam,
    Ransomware,
    Hack,
    TerroristFinancing,
    Sanctioned,
    Individual,
    /// Named in a forfeiture or seizure case as the property itself, where the case as read
    /// states no crime (a case caption). Says what a court record says and no more: not who
    /// holds the keys, and not what the funds were. Followed through like an individual's.
    Forfeiture,
    /// Behaves like a service but we do not know which one.
    UnknownService,
}

impl EntityCategory {
    /// Human-readable name, e.g. "swap service".
    pub fn as_str(self) -> &'static str {
        match self {
            EntityCategory::Exchange => "exchange",
            EntityCategory::TokenIssuer => "token issuer",
            EntityCategory::Mixer => "mixer",
            EntityCategory::Bridge => "bridge",
            EntityCategory::Dex => "DEX",
            EntityCategory::Defi => "DeFi protocol",
            EntityCategory::SwapService => "swap service",
            EntityCategory::PaymentProcessor => "payment processor",
            EntityCategory::WalletService => "wallet service",
            EntityCategory::MiningPool => "mining pool",
            EntityCategory::Gambling => "gambling",
            EntityCategory::Darknet => "darknet market",
            EntityCategory::Scam => "scam",
            EntityCategory::Ransomware => "ransomware",
            EntityCategory::Hack => "hack / theft",
            EntityCategory::TerroristFinancing => "terrorist financing",
            EntityCategory::Sanctioned => "sanctioned",
            EntityCategory::Individual => "individual",
            EntityCategory::Forfeiture => "named in a forfeiture case",
            EntityCategory::UnknownService => "unidentified service",
        }
    }

    /// Whether funds reaching this category are a lead (and tracing stops there by default).
    /// Custodial services and protocols are where an investigator acts next: request records,
    /// ask for a freeze, or continue on another chain. Wallets of perpetrators (ransomware,
    /// hacks, scams, terrorist financing), individuals and addresses named in a forfeiture case
    /// are not: the funds are followed through them, and the label is reported on the way.
    pub fn is_endpoint(self) -> bool {
        !matches!(
            self,
            EntityCategory::Individual
                | EntityCategory::Forfeiture
                | EntityCategory::Ransomware
                | EntityCategory::Hack
                | EntityCategory::Scam
                | EntityCategory::TerroristFinancing
        )
    }

    /// Whether funds can be followed through this kind of entity on-chain
    /// (value continues in another asset or on another chain).
    pub fn is_pass_through(self) -> bool {
        matches!(self, EntityCategory::Bridge | EntityCategory::Dex)
    }
}

/// A statement that an address belongs to an entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub address: Address,
    /// Entity name, e.g. "Binance". Empty when only the category is known.
    pub entity: String,
    pub category: EntityCategory,
    /// Always an `Attribution` (from a source) or an `Inference` (from behaviour).
    pub claim: Claim,
    /// Free-text note, e.g. "hot wallet 3".
    pub note: Option<String>,
}

/// How a label's role says that the wallet is the company's account at another company:
/// "Nexo's account at Kraken; it collects customers' deposits" (ADR-0196).
pub fn account_elsewhere<'a>(entity: &str, said: &'a str) -> Option<&'a str> {
    if entity.is_empty() {
        return None;
    }
    let at = said.find(&format!("{entity}'s account at "))?;
    let name = said[at..].split(';').next().unwrap_or_default();
    Some(name.trim_end().trim_end_matches('.'))
}

impl Label {
    /// The name to show: the company's, or "Nexo's account at Kraken" where its role says so.
    /// Rules compare [`Label::entity`], the company, and never this.
    pub fn shown(&self) -> &str {
        self.note
            .as_deref()
            .and_then(|n| account_elsewhere(&self.entity, n))
            .unwrap_or(&self.entity)
    }

    /// The label as it speaks of the wallet that spends the address's coins. An address that is a
    /// company's account at another one is in the other one's wallet, which spends it together with its
    /// other customers' addresses: "Garantex's account at Binance" says Binance there (ADR-0196).
    pub fn of_the_wallet(mut self) -> Label {
        let Some(at) = (self.note.as_deref())
            .and_then(|n| account_elsewhere(&self.entity, n))
            .and_then(|name| name.split_once("'s account at "))
            .map(|(_, at)| at.to_string())
        else {
            return self;
        };
        self.note = Some(format!("holds an account of {}", self.entity));
        self.entity = at;
        self.category = EntityCategory::Exchange;
        self
    }
}

/// Contracts that all hold one code and pay one wallet (ADR-0127), as the ledger showed them.
/// A service that gives each customer a small contract as their deposit address makes them all
/// alike, so one more contract with the code is one more of its deposit addresses. It names
/// nobody: the name is the label of the wallet the contracts pay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeFamily {
    /// The wallet most of them paid.
    pub pays: Address,
    /// Contracts with this code when they were counted.
    pub contracts: u64,
    /// How many of them were seen paying anyone.
    pub paying: u64,
    /// The pack that lists the code, and its date.
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<String>,
}

/// Addresses on Bitcoin that several keys share, some of which are the same in all of them
/// (ADR-0132): a company that gives each customer a shared-signature address puts its own keys
/// into every one. It names nobody: the name is the label of one such address or of the wallet
/// they are emptied into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyFamily {
    /// The keys every such address has: their x coordinates, 64 lowercase hex digits each.
    pub keys: Vec<String>,
    /// How many of an address's keys must sign.
    pub needs: usize,
    /// How many keys an address has.
    pub of: usize,
    /// The address whose label is the company's name.
    pub named_by: Address,
    /// Addresses seen with these keys when they were counted.
    pub addresses: u64,
    /// How many of those had a name already, all the same one.
    pub named: u64,
    /// The pack that lists the keys, and its date.
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<String>,
}

/// The part of a label's note that says the ledger shows a wallet's change coming back to this
/// address (ADR-0149): counted payments, not the service's own word, so a trace asks more of a
/// payment than where a note says `change address`.
pub const CHANGE_COMES_BACK: &str = "its wallet's change comes back here";

/// The part of a service's label's note that says a sanctions list gives the same address for a
/// person, whose deposit address at the service it is (ADR-0165).
pub const LISTED_PERSONS_DEPOSIT: &str = "on a sanctions list for the person paying in here";

/// Something that can say who an address belongs to. Implemented by the label index
/// (`ct-labels`) and by test doubles.
pub trait LabelLookup: Send + Sync {
    /// The single best label for `address`, if any.
    fn lookup(&self, address: &Address) -> Option<Label>;

    /// The sanctions list's entry for a person at an address [`LabelLookup::lookup`] names as
    /// that person's deposit address at a service, to be said first (ADR-0165).
    fn listed(&self, _address: &Address) -> Option<Label> {
        None
    }

    /// The name to show for `address`: its label's, a person's listing said before it.
    fn shown_name(&self, address: &Address) -> Option<String> {
        let entity = self.lookup(address)?.shown().to_string();
        Some(match self.listed(address) {
            Some(person) => format!("On a sanctions list ({}): {entity}", person.entity),
            None => entity,
        })
    }

    /// What is known of the contracts on `chain` whose code has this keccak-256 hash
    /// (`AccountSummary::code_hash`), if anything (ADR-0127).
    fn by_code(&self, _chain: Chain, _code_hash: &str) -> Option<CodeFamily> {
        None
    }

    /// The shared-signature addresses that all have the key with this x coordinate (64
    /// lowercase hex digits), if such are listed (ADR-0132).
    fn by_key(&self, _x: &str) -> Option<KeyFamily> {
        None
    }

    /// The label of `twin`, an address the same key runs as the one in hand (ADR-0133): an index
    /// that records what a trace was told keeps these apart.
    fn of_twin(&self, twin: &Address) -> Option<Label> {
        self.lookup(twin)
    }

    /// [`LabelLookup::lookup`] to plan ahead, not for a result: an index that records what a
    /// trace was told leaves this out.
    fn glance(&self, address: &Address) -> Option<Label> {
        self.lookup(address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_issuers_are_endpoints_with_a_stable_name() {
        let c: EntityCategory = serde_json::from_str("\"token_issuer\"").unwrap();
        assert_eq!(c, EntityCategory::TokenIssuer);
        assert!(c.is_endpoint() && !c.is_pass_through());
        assert_eq!(c.as_str(), "token issuer");
    }

    /// ADR-0196: the company's name stays the entity; the name shown says where the account is.
    #[test]
    fn an_account_at_another_company_is_shown_as_one() {
        let of = |entity, said| account_elsewhere(entity, said);
        let role = "Nexo's account at Kraken; it collects customers' deposits";
        assert_eq!(of("Nexo", role), Some("Nexo's account at Kraken"));
        let cautioned = "Low: one sign only.; SimpleSwap's account at Crypto.com.";
        assert_eq!(
            of("SimpleSwap", cautioned),
            Some("SimpleSwap's account at Crypto.com")
        );
        assert_eq!(of("Kraken", role), None);
        assert_eq!(of("", role), None);
        assert_eq!(of("Nexo", "hot wallet"), None);
    }

    /// The other company holds the keys: it spends the address's coins with its other customers'.
    #[test]
    fn who_spends_from_an_account_at_another_company() {
        let label = |note: &str| Label {
            address: Address::parse(Chain::Bitcoin, "1BoatSLRHtKNngkdXEeobR76b53LETtpyT").unwrap(),
            entity: "Nexo".into(),
            category: EntityCategory::WalletService,
            claim: Claim::Fact,
            note: Some(note.into()),
        };
        let spends =
            label("Nexo's account at Kraken; it collects customers' deposits").of_the_wallet();
        assert_eq!(
            (spends.entity.as_str(), spends.shown()),
            ("Kraken", "Kraken")
        );
        assert_eq!(spends.category, EntityCategory::Exchange);
        assert_eq!(label("hot wallet").of_the_wallet(), label("hot wallet"));
    }
}

//! A payment into NEAR Intents and what left the service for it, as NEAR's public ledger
//! states it (ADR-0125).
//!
//! NEAR Intents takes a coin on one chain and pays another coin out on another. Its balances
//! are kept by one contract of the NEAR ledger (`intents.near`), and every step of a swap is
//! written there: the payment in, credited to an account of its own with the paying
//! transaction's id; the coin that account gives and the one it gets; and the withdrawal, with
//! the chain and the address to pay. This module holds the ledger's types, its names of coins
//! and chains, and the one rule that decides which withdrawals are a payment's own
//! ([`follow_intents`]). Reading the ledger is `ct_providers::near`'s part.

use std::collections::BTreeMap;

use crate::{Asset, Chain};

/// The service's name as its label data gives it.
pub const NEAR_INTENTS: &str = "NEAR Intents";
/// The wallet the service collects payments in with, and pays out from, on Ethereum and its
/// rollups (published by the service: docs.near-intents.org, "Treasury Addresses").
pub const INTENTS_TREASURY_EVM: &str = "0x2cff890f0378a11913b6129b2e97417a2c302680";
/// The same on Tron.
pub const INTENTS_TREASURY_TRON: &str = "TX5XiRXdyz7sdFwF5mnhT1QoGCpbkncpke";
/// The same on Bitcoin, for the service's own bridge (`nep141:btc.omft.near`). The bridge that
/// carries Bitcoin for it now (`nep141:nbtc.bridge.near`) has no such wallet: it pays out of the
/// deposit addresses themselves.
pub const INTENTS_OLD_TREASURY_BTC: &str = "1C6XJtNXiuXvk4oUAVMkKF57CRpaTrN5Ra";
/// The account through which the service settles swaps: a payment's account gives it the coin
/// paid in, and gets the other coin from it in a transaction of its own some seconds later.
pub const INTENTS_SETTLEMENT: &str =
    "51e8f94d77b5e90dc9852ca6113771e11e8382ce69473a75e313e41665de7cbe";

/// A thousandth: what an account holds of a coin beside a payment is taken for rounding up to
/// this part of the payment, and for other money above it.
pub const INTENTS_DUST_PART: u128 = 1_000;
/// What an account gives another inside the service and gets nothing for is a fee up to this
/// share of the coin (percent), where the rest left the service. Above it, it is said.
pub const INTENTS_FEE_MAX_PCT: u128 = 5;

/// A payment into the service as the ledger credited it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentsCredit {
    /// The ledger's own transaction, and when (Unix seconds).
    pub tx: String,
    pub at: u64,
    /// The account inside the service it was credited to: made for one deposit address, or a
    /// customer's own.
    pub account: String,
    /// The coin as the ledger names it (`nep141:eth.omft.near`).
    pub token: String,
    pub amount: u128,
}

/// One movement of a coin into or out of an account inside the service, in the ledger's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentsMove {
    pub tx: String,
    pub at: u64,
    pub token: String,
    pub amount: u128,
    pub incoming: bool,
    /// The account on the other side; `None` where the coin came in from outside the service,
    /// or left it.
    pub other: Option<String>,
    /// What the account held of the coin when the block of this movement began.
    pub held_before: u128,
    /// The coin's decimals, where the source states the amount in whole coins too.
    pub decimals: Option<u8>,
}

/// Where a payment went inside its account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentsRun {
    /// Everything that moved between the payment and the moment nothing of it was left is this
    /// payment's: indexes into the movements.
    Followed {
        /// Movements out of the service.
        left: Vec<usize>,
        /// Movements to another account inside it that nothing came back for.
        inside: Vec<usize>,
        /// Something of it is still in the account, or given for a swap that is not settled.
        pending: bool,
    },
    /// The account held or received other money of the same coins meanwhile: which movement
    /// out is this payment's is not known.
    Mixed,
    /// The movements end before the payment has left: more of them must be read.
    ReadOn,
    /// The movements do not hold the payment at all.
    NotThere,
}

/// What an account holds of one coin of the payment being followed.
#[derive(Default)]
struct Holding {
    left: u128,
    /// Everything that came in of it, which is what rounding is measured against.
    came: u128,
}

impl Holding {
    fn dust(&self) -> u128 {
        self.came / INTENTS_DUST_PART
    }
    fn empty(&self) -> bool {
        self.left <= self.dust()
    }
}

/// Follows one payment through its account: from its credit, over the coins it was given for,
/// to the movements by which it left. `more`: the source holds later movements than these.
///
/// The answer is `Followed` only while the account holds nothing but this payment in the coins
/// it passes through. An account that already held one of them, that was paid again before the
/// payment had left, or that spent a coin the payment never was, gives `Mixed`: nothing is
/// allocated, and nothing is guessed from amounts.
pub fn follow_intents(credit: &IntentsCredit, moves: &[IntentsMove], more: bool) -> IntentsRun {
    let Some(start) = moves.iter().position(|m| {
        m.incoming
            && m.other.is_none()
            && m.tx == credit.tx
            && m.token == credit.token
            && m.amount == credit.amount
    }) else {
        return IntentsRun::NotThere;
    };
    // Money it held already, or a swap of earlier money still open: what that brings could not
    // be told from what this payment brings.
    if held_then(moves, start) > credit.amount / INTENTS_DUST_PART
        || open_swaps(&moves[..start]) > 0
    {
        return IntentsRun::Mixed;
    }
    let mut held: BTreeMap<&str, Holding> = BTreeMap::new();
    held.insert(
        &credit.token,
        Holding {
            left: credit.amount,
            came: credit.amount,
        },
    );
    let (mut left, mut given): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut over = false;
    for (i, m) in moves.iter().enumerate().skip(start + 1) {
        let last_out = left.last().max(given.last());
        // The settlement account may pay in parts: a coin that comes from it before the
        // account is paid anew is still for what this payment gave it.
        let settled = m.incoming
            && m.other.as_deref() == Some(INTENTS_SETTLEMENT)
            && given.iter().any(|&g| moves[g].other == m.other);
        if last_out.is_some_and(|&l| moves[l].tx != m.tx)
            && !settled
            && held.values().all(Holding::empty)
            && !given.iter().any(|&g| awaited(moves, g, i))
        {
            over = true;
            break;
        }
        if m.incoming {
            match &m.other {
                // A withdrawal the other side did not take comes back in its own transaction.
                None => match left.iter().rposition(|&l| came_back(&moves[l], m)) {
                    Some(k) => {
                        left.remove(k);
                    }
                    None => return IntentsRun::Mixed,
                },
                // A coin is this payment's when it came in exchange for one: in a transaction
                // that took one, or from the account that settles swaps after it got one.
                Some(_) => {
                    let in_exchange = moves[start..]
                        .iter()
                        .any(|o| !o.incoming && o.tx == m.tx && o.other.is_some());
                    let held_already = !held.contains_key(m.token.as_str())
                        && held_then(moves, i) > m.amount / INTENTS_DUST_PART;
                    if !(settled || in_exchange) || held_already {
                        return IntentsRun::Mixed;
                    }
                }
            }
            let h = held.entry(&m.token).or_default();
            h.left = h.left.saturating_add(m.amount);
            h.came = h.came.saturating_add(m.amount);
        } else {
            // A coin this payment never was, or more of one than it was.
            let Some(h) = held.get_mut(m.token.as_str()) else {
                return IntentsRun::Mixed;
            };
            if m.amount > h.left.saturating_add(h.dust()) {
                return IntentsRun::Mixed;
            }
            h.left = h.left.saturating_sub(m.amount);
            match m.other {
                None => left.push(i),
                Some(_) => given.push(i),
            }
        }
    }
    let empty = held.values().all(Holding::empty);
    let waiting = given.iter().any(|&g| awaited(moves, g, moves.len()));
    let gone = !left.is_empty() || !given.is_empty();
    if more && !over && !(gone && empty && !waiting) {
        return IntentsRun::ReadOn;
    }
    // What went to another account for nothing is said, unless it is a fee taken from what left.
    let fee = |g: usize| {
        let came = held.get(moves[g].token.as_str()).map_or(0, |h| h.came);
        !left.is_empty() && moves[g].amount <= came / 100 * INTENTS_FEE_MAX_PCT
    };
    let inside = given
        .into_iter()
        .filter(|&g| moves[g].other.as_deref() != Some(INTENTS_SETTLEMENT))
        .filter(|&g| !exchanged(moves, g) && !fee(g))
        .collect();
    IntentsRun::Followed {
        inside,
        pending: !empty || waiting,
        left,
    }
}

/// Whether movement `back` is withdrawal `out` returned.
fn came_back(out: &IntentsMove, back: &IntentsMove) -> bool {
    out.tx == back.tx && out.token == back.token && out.amount == back.amount
}

/// Whether the account got something in the transaction in which it gave movement `g` away.
fn exchanged(moves: &[IntentsMove], g: usize) -> bool {
    moves
        .iter()
        .any(|m| m.incoming && m.other.is_some() && m.tx == moves[g].tx)
}

/// What the account held of the coin just before movement `i`: the ledger's figure is of the
/// block's beginning, so what moved in the block since is added.
fn held_then(moves: &[IntentsMove], i: usize) -> u128 {
    let m = &moves[i];
    let since = moves[..i]
        .iter()
        .rev()
        .filter(|o| o.token == m.token)
        .take_while(|o| (o.at, o.held_before) == (m.at, m.held_before));
    let (came, went) = since.fold((m.held_before, 0u128), |(came, went), o| {
        if o.incoming {
            (came.saturating_add(o.amount), went)
        } else {
            (came, went.saturating_add(o.amount))
        }
    });
    came.saturating_sub(went)
}

/// Whether movement `g` gave a coin to the account that settles swaps and, before movement
/// `now`, nothing came back for it: what comes back is for what was given first.
fn awaited(moves: &[IntentsMove], g: usize, now: usize) -> bool {
    let given = |i: usize, m: &IntentsMove| {
        !m.incoming && m.other.as_deref() == Some(INTENTS_SETTLEMENT) && !exchanged(moves, i)
    };
    if !given(g, &moves[g]) {
        return false;
    }
    let mut before = 0_usize;
    for (i, m) in moves[..now.max(g + 1)].iter().enumerate() {
        if i <= g && given(i, m) {
            before += 1;
        } else if m.incoming && m.other.as_deref() == Some(INTENTS_SETTLEMENT) {
            before = before.saturating_sub(1);
        }
    }
    before > 0
}

/// Coins given to the account that settles swaps in these movements for which nothing has come
/// back from it.
fn open_swaps(moves: &[IntentsMove]) -> usize {
    let mut open = 0_usize;
    for (i, m) in moves.iter().enumerate() {
        if m.other.as_deref() != Some(INTENTS_SETTLEMENT) {
            continue;
        }
        if m.incoming {
            open = open.saturating_sub(1);
        } else if !exchanged(moves, i) {
            open += 1;
        }
    }
    open
}

/// Where a withdrawal says its coin is to be paid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentsTo {
    /// An address on another chain, by the ledger's code of the chain.
    Chain { code: String, address: String },
    /// An account or contract on NEAR itself.
    Near(String),
    /// The withdrawal states no address this reader understands.
    Unread,
}

/// One payment out of the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentsOut {
    /// The ledger's transaction of the withdrawal, and when.
    pub tx: String,
    pub at: u64,
    pub token: String,
    pub amount: u128,
    pub decimals: Option<u8>,
    pub to: IntentsTo,
    /// The paying transaction on the other chain, where a later step of the ledger names it
    /// (Bitcoin): lower-case hex.
    pub paid_by: Option<String>,
}

/// What the ledger states of one payment into the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentsRecord {
    pub credit: IntentsCredit,
    pub way: IntentsWay,
}

/// What became of the payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentsWay {
    /// The payments out are this payment's own.
    Followed {
        outs: Vec<IntentsOut>,
        /// Accounts inside the service that got a part of it for nothing, more than a fee.
        inside: Vec<String>,
        pending: bool,
    },
    /// Its account held other money, or moves more than is read: which payment out is this
    /// one's is not known.
    Mixed,
}

/// A coin of the ledger taken apart: the chain it is a claim on and its contract there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentsCoin {
    /// The ledger's code of the chain (`eth`, `tron`, `sol`; `near` for NEAR's own coins).
    pub chain: String,
    /// The token's contract on that chain where the name states it, else what the name holds;
    /// `None` for the chain's own coin.
    pub contract: Option<String>,
}

/// USDT on Tron: the bridge writes a hash of the contract, not the contract.
const TRON_USDT: (&str, &str) = (
    "d28a265909efecdcee7c5028585214ea0b96f015",
    "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
);
/// The contract of the second bridge, whose coins are numbered by chain id.
const HOT_BRIDGE: &str = "nep245:v2_1.omni.hot.tg:";
/// Twenty zero bytes in base 58: that bridge's name of a chain's own coin.
const HOT_NATIVE: &str = "11111111111111111111";

/// Takes a coin's name in the ledger apart; `None` for a name of another form.
pub fn intents_coin(token: &str) -> Option<IntentsCoin> {
    let coin = |chain: &str, contract: Option<String>| IntentsCoin {
        chain: chain.to_string(),
        contract,
    };
    if let Some(id) = token.strip_prefix(HOT_BRIDGE) {
        let (chain, asset) = id.split_once('_')?;
        let code = hot_chain(chain)?;
        if asset.is_empty() || asset == HOT_NATIVE {
            return Some(coin(code, None));
        }
        let contract = hot_address(code, asset).unwrap_or_else(|| asset.to_string());
        return Some(coin(code, Some(contract)));
    }
    let name = token.strip_prefix("nep141:")?;
    if name == "nbtc.bridge.near" {
        return Some(coin("btc", None));
    }
    if name == "wrap.near" {
        return Some(coin("near", None));
    }
    if let Some(hex) = name.strip_suffix(".factory.bridge.near") {
        return Some(coin("eth", Some(format!("0x{hex}"))));
    }
    let bridged = name
        .strip_suffix(".omft.near")
        .or_else(|| name.strip_suffix(".omdep.near"));
    Some(match bridged {
        Some(stem) => match stem.split_once('-') {
            Some(("tron", id)) if id == TRON_USDT.0 => coin("tron", Some(TRON_USDT.1.into())),
            Some((chain, id)) => coin(chain, Some(id.to_string())),
            None => coin(stem, None),
        },
        None => coin("near", Some(name.to_string())),
    })
}

/// The names the ledger may credit a payment of this coin under, the newer first; empty for a
/// coin the service does not take, as far as this reader knows.
pub fn intents_tokens(asset: &Asset) -> Vec<String> {
    let prefix = match asset.chain {
        Chain::Bitcoin => {
            return vec![
                "nep141:nbtc.bridge.near".into(),
                "nep141:btc.omft.near".into(),
            ];
        }
        Chain::Tron => {
            return match &asset.contract {
                None => vec!["nep141:tron.omft.near".into()],
                Some(c) if c.as_str() == TRON_USDT.1 => {
                    vec![format!("nep141:tron-{}.omft.near", TRON_USDT.0)]
                }
                Some(_) => Vec::new(),
            };
        }
        Chain::Ethereum => "eth",
        Chain::Arbitrum => "arb",
        Chain::Base => "base",
        // Credited by the second bridge, which does not name the payment.
        Chain::Optimism => return Vec::new(),
    };
    vec![match &asset.contract {
        None => format!("nep141:{prefix}.omft.near"),
        Some(c) => format!("nep141:{prefix}-{c}.omft.near"),
    }]
}

/// The chain of this app a code of the ledger stands for; `None` for a chain it does not read.
pub fn intents_chain(code: &str) -> Option<Chain> {
    match code {
        "btc" => Some(Chain::Bitcoin),
        "eth" => Some(Chain::Ethereum),
        "arb" => Some(Chain::Arbitrum),
        "op" => Some(Chain::Optimism),
        "base" => Some(Chain::Base),
        "tron" => Some(Chain::Tron),
        _ => None,
    }
}

/// The address that pays this coin out on its own chain, where the service's own bridge carries
/// it: the wallet the service publishes for that chain. `None` for a coin another bridge
/// carries, for a coin on NEAR itself, and for a chain without such a wallet.
pub fn intents_payer(token: &str) -> Option<(Chain, &'static str)> {
    if !token.ends_with(".omft.near") {
        return None;
    }
    let chain = intents_chain(&intents_coin(token)?.chain)?;
    let payer = match chain {
        Chain::Bitcoin => INTENTS_OLD_TREASURY_BTC,
        Chain::Tron => INTENTS_TREASURY_TRON,
        Chain::Ethereum | Chain::Arbitrum | Chain::Optimism | Chain::Base => INTENTS_TREASURY_EVM,
    };
    Some((chain, payer))
}

/// A chain code in words, for a chain the app reads or not.
pub fn intents_chain_name(code: &str) -> String {
    if let Some(c) = intents_chain(code) {
        return c.display_name().to_string();
    }
    let known = CHAIN_NAMES.iter().find(|(c, _)| *c == code);
    known.map_or_else(|| code.to_uppercase(), |(_, name)| (*name).to_string())
}

const CHAIN_NAMES: &[(&str, &str)] = &[
    ("aleo", "Aleo"),
    ("aptos", "Aptos"),
    ("avax", "Avalanche"),
    ("bch", "Bitcoin Cash"),
    ("bera", "Berachain"),
    ("bnb", "BNB Smart Chain"),
    ("bsc", "BNB Smart Chain"),
    ("cardano", "Cardano"),
    ("dash", "Dash"),
    ("doge", "Dogecoin"),
    ("gnosis", "Gnosis Chain"),
    ("hood", "Robinhood Chain"),
    ("ltc", "Litecoin"),
    ("monad", "Monad"),
    ("near", "NEAR"),
    ("plasma", "Plasma"),
    ("pol", "Polygon"),
    ("scroll", "Scroll"),
    ("sol", "Solana"),
    ("starknet", "Starknet"),
    ("stellar", "Stellar"),
    ("sui", "Sui"),
    ("ton", "TON"),
    ("xlayer", "X Layer"),
    ("xrp", "the XRP Ledger"),
    ("zcash", "Zcash"),
    ("zec", "Zcash"),
];

/// The chains the second bridge numbers, by the codes used here.
fn hot_chain(id: &str) -> Option<&'static str> {
    Some(match id {
        "10" => "op",
        "56" => "bnb",
        "137" => "pol",
        "143" => "monad",
        "196" => "xlayer",
        "1100" => "stellar",
        "1117" => "ton",
        "43114" => "avax",
        _ => return None,
    })
}

/// An address as the second bridge writes it for a chain with Ethereum's address form: its 20
/// bytes in base 58. `None` for another chain or another length.
pub fn hot_address(code: &str, base58: &str) -> Option<String> {
    if !matches!(code, "op" | "bnb" | "pol" | "monad" | "xlayer" | "avax") {
        return None;
    }
    let bytes = bs58::decode(base58).into_vec().ok()?;
    (bytes.len() == 20).then(|| format!("0x{}", hex::encode(bytes)))
}

/// The coin's usual symbol, where its name says which coin it is: a chain's own coin, and the
/// tokens that leave the service most (which coin each contract is was read from the contract
/// on NEAR on 2026-12-24, where there is one). `None` for any other: a symbol is never made up.
pub fn intents_symbol(token: &str) -> Option<&'static str> {
    let coin = intents_coin(token)?;
    let list = match &coin.contract {
        None => return NATIVE.iter().find(|n| n.0 == coin.chain).map(|n| n.1),
        Some(c) => (coin.chain.as_str(), c.as_str()),
    };
    TOKENS
        .iter()
        .find(|t| t.0 == list.0 && t.1.eq_ignore_ascii_case(list.1))
        .map(|t| t.2)
}

const NATIVE: &[(&str, &str)] = &[
    ("aleo", "ALEO"),
    ("aptos", "APT"),
    ("arb", "ETH"),
    ("avax", "AVAX"),
    ("base", "ETH"),
    ("bch", "BCH"),
    ("bera", "BERA"),
    ("bnb", "BNB"),
    ("bsc", "BNB"),
    ("btc", "BTC"),
    ("cardano", "ADA"),
    ("dash", "DASH"),
    ("doge", "DOGE"),
    ("eth", "ETH"),
    ("gnosis", "xDAI"),
    ("hood", "ETH"),
    ("ltc", "LTC"),
    ("monad", "MON"),
    ("near", "NEAR"),
    ("op", "ETH"),
    ("plasma", "XPL"),
    ("pol", "POL"),
    ("sol", "SOL"),
    ("starknet", "STRK"),
    ("stellar", "XLM"),
    ("sui", "SUI"),
    ("ton", "TON"),
    ("tron", "TRX"),
    ("xlayer", "OKB"),
    ("xrp", "XRP"),
    ("zec", "ZEC"),
];

/// Chain code, contract (or what the name holds in its place), symbol.
const TOKENS: &[(&str, &str, &str)] = &[
    ("tron", "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "USDT"),
    ("eth", "0xdac17f958d2ee523a2206206994597c13d831ec7", "USDT"),
    ("eth", "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", "USDC"),
    ("eth", "0x2260fac5e5542a773aa44fbcfedf7c193bc2c599", "WBTC"),
    ("arb", "0xaf88d065e77c8cc2239327c5edb3a432268e5831", "USDC"),
    ("arb", "0xfd086bc7cd5c481dcc9c85ebe478a1c0b69fcbb9", "USDT"),
    ("base", "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913", "USDC"),
    ("sol", "5ce3bf3a31af18be40ba30f721101b4341690186", "USDC"),
    ("sol", "c800a4bd850783ccb82c2b2c7e84175443606352", "USDT"),
    ("bnb", "0x55d398326f99059ff775485246999027b3197955", "USDT"),
    ("bnb", "0x8ac76a51cc950d9822d68b83fe1ad97b32cd580d", "USDC"),
    ("pol", "0x3c499c542cef5e3811e1192ce70d8cc03d5c3359", "USDC"),
    ("pol", "0xc2132d05d31c914a87c6611c10748aeb04b58e8f", "USDT"),
    ("near", "usdt.tether-token.near", "USDT"),
    (
        "near",
        "17208628f84f5d6ad33f0da3bbbeb27ffcb398eac501a31bd6ad2011e36133a1",
        "USDC",
    ),
];

#[cfg(test)]
mod tests;

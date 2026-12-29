//! Deterministic synthetic account graphs (xorshift, fixed seeds) for the reference
//! comparison: each case is a list of transactions served to the engine by the testing
//! provider (`MemoryAccount`) and, as plain data (every history page of the graph), to the
//! reference.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;
use ct_core::{
    AccountSummary, AccountTx, Address, Amount, ArrivalRef, Asset, BlockRef, BridgeDeposit,
    BridgeProtocol, Chain, Claim, Confidence, DepositFee, EntityCategory, HistoryPage, Label,
    LabelLookup, Transfer, TransferKind, WithdrawalRef, WormholeMessage,
};
use ct_providers::{AccountProvider, ProviderError};
use ct_trace::Direction;
use ct_trace::account::testing::MemoryAccount;
use ct_trace::account::{AccountSeed, AccountStart, AccountTraceConfig, AllocationRule};

use super::reference::{Data, SAFE_PROXY_CODE_HASHES, history_key};

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }

    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.below(hi - lo + 1)
    }

    pub fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }

    pub fn pick<T: Clone>(&mut self, v: &[T]) -> T {
        v[self.below(v.len() as u64) as usize].clone()
    }

    /// `below` for amounts past 2^64 (the same draws as `below` up to it).
    pub fn below128(&mut self, n: u128) -> u128 {
        if n <= u64::MAX as u128 {
            self.below(n as u64) as u128
        } else {
            (((self.next() as u128) << 64) | self.next() as u128) % n
        }
    }

    pub fn range128(&mut self, lo: u128, hi: u128) -> u128 {
        lo + self.below128(hi - lo + 1)
    }
}

/// One synthetic trace: the graph, the seed, the settings and how the source numbers rows.
#[derive(Clone)]
pub struct Case {
    pub name: String,
    pub chain: Chain,
    pub txs: Vec<AccountTx>,
    pub seed: AccountSeed,
    pub config: AccountTraceConfig,
    pub failing: Vec<Address>,
    pub page: usize,
    /// Histories give transaction position 0 (Ethereum token lists).
    pub strip_positions: bool,
    /// Histories number an address's own token transfers per transaction (TronGrid).
    pub ordinals: bool,
    /// A transfer to the seed address that the transaction lookup lists and no history does
    /// (a credit the history does not show, §4.5 rules 5 and 10).
    pub ghost: Option<Transfer>,
    /// Address facts on top of what the graph gives (rule 13): contracts, names and where they
    /// came from, extra activity, counts that are lower bounds.
    pub facts: BTreeMap<Address, FactPatch>,
    /// Lookups name this token differently from histories (contract, symbol, decimals): the
    /// same asset (§4.5 Terms, "same asset").
    pub rename: Option<(Address, String, u8)>,
    /// Token histories give transaction position 0 (native histories keep it): an Ethereum
    /// source with several assets.
    pub token_positions_stripped: bool,
    /// The graph has several assets: the reference gets every asset's histories.
    pub multi: bool,
    /// Labels on (§4.5 rules 19 to 24): each address's label; `None`: labels off.
    pub labels: Option<BTreeMap<Address, Label>>,
    /// A rollup source (rules 26 to 29): native histories leave out internal transfers and
    /// list them as unlisted ether; the reference gets balances.
    pub unlisted: bool,
}

/// The labels a case gives the engine (rule 19: at most one label an address).
pub struct CaseLabels(pub BTreeMap<Address, Label>);

impl LabelLookup for CaseLabels {
    fn lookup(&self, address: &Address) -> Option<Label> {
        self.0.get(address).cloned()
    }
}

/// What a case adds to an address's facts (rule 13).
#[derive(Debug, Clone, Default)]
pub struct FactPatch {
    pub contract: bool,
    pub name: Option<String>,
    pub name_source: Option<String>,
    pub extra_txs: u64,
    pub extra_tokens: u64,
    pub txs_at_least: bool,
    pub tokens_at_least: bool,
    pub code_hash: Option<String>,
}

/// The testing provider, with the seed transaction's lookup patched (`Case::ghost`), address
/// facts patched (`Case::facts`), lookups' token names patched (`Case::rename`) and token
/// histories' positions stripped (`Case::token_positions_stripped`).
pub struct CaseProvider {
    inner: MemoryAccount,
    seed_tx: Option<AccountTx>,
    facts: BTreeMap<Address, FactPatch>,
    rename: Option<(Address, String, u8)>,
    token_positions_stripped: bool,
}

impl CaseProvider {
    fn renamed(&self, mut t: AccountTx) -> AccountTx {
        if let Some((c, sym, dec)) = &self.rename {
            for x in &mut t.transfers {
                if x.asset.contract.as_ref() == Some(c) {
                    x.asset.symbol = sym.clone();
                    x.asset.decimals = *dec;
                    x.amount = Amount::new(x.amount.raw, *dec);
                }
            }
        }
        t
    }
}

#[async_trait]
impl AccountProvider for CaseProvider {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn chain(&self) -> Chain {
        self.inner.chain()
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        self.inner.tip_height().await
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary, ProviderError> {
        let mut s = self.inner.account(address).await?;
        if let Some(f) = self.facts.get(address) {
            s.is_contract |= f.contract;
            if f.name.is_some() {
                s.contract_name = f.name.clone();
            }
            s.contract_name_source = f.name_source.clone();
            s.tx_count += f.extra_txs;
            s.token_transfer_count += f.extra_tokens;
            s.tx_count_at_least = f.txs_at_least;
            s.token_transfer_count_at_least = f.tokens_at_least;
            if f.code_hash.is_some() {
                s.code_hash = f.code_hash.clone();
            }
        }
        Ok(s)
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        let mut page = self.inner.history(address, token, cursor).await?;
        if self.token_positions_stripped && token.is_some() {
            for t in &mut page.transfers {
                t.tx_index = 0;
            }
        }
        Ok(page)
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx, ProviderError> {
        let t = match &self.seed_tx {
            Some(t) if t.hash == hash => t.clone(),
            _ => self.inner.tx(hash).await?,
        };
        Ok(self.renamed(t))
    }

    async fn recent(
        &self,
        address: &Address,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        self.inner.recent(address, cursor).await
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128, ProviderError> {
        self.inner.balance_at(address, block).await
    }
}

impl Case {
    /// The seed transaction as lookups show it.
    pub fn seed_tx(&self) -> Option<AccountTx> {
        let g = self.ghost.as_ref()?;
        let mut t = self
            .txs
            .iter()
            .find(|t| t.hash == self.seed.tx_hash)?
            .clone();
        t.transfers.push(g.clone());
        Some(t)
    }

    /// The label index the engine is given (an empty one with labels off: no lookup answers).
    pub fn label_lookup(&self) -> CaseLabels {
        CaseLabels(self.labels.clone().unwrap_or_default())
    }

    pub fn provider(&self) -> CaseProvider {
        CaseProvider {
            inner: self.memory(),
            seed_tx: self.seed_tx(),
            facts: self.facts.clone(),
            rename: self.rename.clone(),
            token_positions_stripped: self.token_positions_stripped,
        }
    }

    fn memory(&self) -> MemoryAccount {
        let mut p = MemoryAccount::new(self.txs.clone()).with_page(self.page);
        if self.chain != Chain::Ethereum {
            p = p.with_chain(self.chain);
        }
        if self.unlisted {
            p = p.without_internal();
        }
        if self.strip_positions {
            p = p.without_history_tx_index();
        }
        if self.ordinals {
            p = p.with_history_ordinals();
        }
        for f in &self.failing {
            p = p.with_failing(f);
        }
        p
    }

    /// Every history page of every address of the graph, as the provider serves it: the data
    /// the reference reads.
    pub async fn data(&self) -> Data {
        let p = self.provider();
        let mut d = Data {
            chain: Some(self.chain),
            ..Default::default()
        };
        let mut addrs: BTreeSet<Address> = BTreeSet::new();
        let mut tokens: BTreeSet<Option<Address>> = BTreeSet::new();
        tokens.insert(self.seed.token.clone());
        for t in &self.txs {
            d.txs.insert(
                t.hash.clone(),
                p.tx(&t.hash).await.expect("a graph's transaction"),
            );
            addrs.insert(t.from.clone());
            for x in &t.transfers {
                addrs.insert(x.from.clone());
                addrs.insert(x.to.clone());
                if self.multi {
                    tokens.insert(x.asset.contract.clone());
                }
            }
        }
        if self.multi {
            tokens.insert(None);
        }
        addrs.insert(zero(self.chain));
        for t in &self.txs {
            for r in t.bridge_deposits.iter().flatten() {
                addrs.insert(r.contract.clone());
                addrs.extend(r.relay.clone());
            }
        }
        if let Some(t) = self.seed_tx() {
            for x in &t.transfers {
                addrs.insert(x.from.clone());
            }
            d.txs.insert(t.hash.clone(), p.renamed(t));
        }
        if let Some(l) = &self.labels {
            addrs.extend(l.keys().cloned());
            // Rule 19: every address looked up has an answer (a label or none).
            d.labels = Some(
                addrs
                    .iter()
                    .map(|a| (a.to_string(), l.get(a).cloned()))
                    .collect(),
            );
        }
        d.source = Some(p.name().to_string());
        if self.unlisted {
            // Rule 28: balances after every block near a movement, the as-of block and the
            // last block (the runs placing reads start and end there).
            let mut blocks: BTreeSet<u64> = BTreeSet::new();
            for t in &self.txs {
                if let Some(b) = &t.block {
                    blocks.extend([b.height.saturating_sub(1), b.height, b.height + 1]);
                }
            }
            if let Some(h) = self.config.as_of_height {
                blocks.extend([h.saturating_sub(1), h, h + 1]);
            }
            for a in &addrs {
                for &blk in &blocks {
                    if let Ok(v) = p.balance_at(a, blk).await {
                        d.balances.insert(format!("{a}|{blk}"), v.to_string());
                    }
                }
            }
        }
        for a in addrs {
            if self.config.check_addresses || self.unlisted {
                match p.account(&a).await {
                    Ok(s) => {
                        d.accounts.insert(a.to_string(), s);
                    }
                    Err(e) => {
                        d.failing.insert(a.to_string(), e.to_string());
                    }
                }
            }
            for token in &tokens {
                let mut cursor: Option<String> = None;
                loop {
                    match p.history(&a, token.as_ref(), cursor.as_deref()).await {
                        Ok(page) => {
                            let next = page.next.clone();
                            d.history
                                .insert(history_key(&a, token.as_ref(), cursor.as_deref()), page);
                            match next {
                                Some(c) => cursor = Some(c),
                                None => break,
                            }
                        }
                        Err(e) => {
                            d.failing.insert(a.to_string(), e.to_string());
                            break;
                        }
                    }
                }
            }
        }
        d
    }
}

pub fn address(chain: Chain, n: u64) -> Address {
    match chain {
        Chain::Tron => Address::tron_from_hex(&format!("{n:040x}")).expect("a Tron address"),
        c => Address::parse(c, &format!("0x{n:040x}")).expect("an Ethereum address"),
    }
}

pub fn zero(chain: Chain) -> Address {
    address(chain, 0)
}

fn tx_hash(chain: Chain, rng: &mut Rng) -> String {
    let h = format!(
        "{:016x}{:016x}{:016x}{:016x}",
        rng.next(),
        rng.next(),
        rng.next(),
        rng.next()
    );
    if chain == Chain::Tron {
        h
    } else {
        format!("0x{h}")
    }
}

/// A graph being built: balances follow the chain order of generation.
struct Builder {
    chain: Chain,
    asset: Asset,
    token: bool,
    block: u64,
    next_tx_index: u32,
    next_log: u32,
    block_wide_logs: bool,
    txs: Vec<AccountTx>,
    bal: BTreeMap<Address, u128>,
    unit: u128,
}

/// One move: (from, to, amount).
type Mv = (Address, Address, u128);

impl Builder {
    fn new_block(&mut self, rng: &mut Rng) {
        self.block += rng.range(1, 3);
        self.next_tx_index = rng.below(3) as u32;
        self.next_log = rng.below(4) as u32;
    }

    fn tx(&mut self, rng: &mut Rng, from: &Address, moves: &[Mv], success: bool) -> String {
        let hash = tx_hash(self.chain, rng);
        let step = if self.chain == Chain::Tron { 3 } else { 12 };
        let time = 1_600_000_000 + self.block * step;
        let tx_index = if self.chain == Chain::Tron {
            0
        } else {
            self.next_tx_index
        };
        self.next_tx_index += rng.range(1, 2) as u32;
        let mut per_tx = 0u32;
        let mut transfers = Vec::new();
        if success {
            for (i, (f, t, a)) in moves.iter().enumerate() {
                let index = if self.token && self.block_wide_logs {
                    let x = self.next_log;
                    self.next_log += rng.range(1, 2) as u32;
                    x
                } else {
                    let x = per_tx;
                    per_tx += 1;
                    x
                };
                transfers.push(Transfer {
                    tx_hash: hash.clone(),
                    index,
                    block_height: self.block,
                    tx_index,
                    time,
                    from: f.clone(),
                    to: t.clone(),
                    asset: self.asset.clone(),
                    amount: Amount::new(*a, self.asset.decimals),
                    kind: if self.token {
                        TransferKind::Token
                    } else if f == from && i == 0 {
                        TransferKind::Native
                    } else {
                        TransferKind::Internal
                    },
                });
                let fb = self.bal.entry(f.clone()).or_default();
                *fb = fb.saturating_sub(*a);
                *self.bal.entry(t.clone()).or_default() += a;
            }
        }
        let fee = if self.token || rng.chance(15) {
            if self.token {
                rng.range(1, 900) as u128
            } else {
                0
            }
        } else {
            rng.range(1, 2_000) as u128 * self.unit / 10_000
        };
        if !self.token && fee > 0 {
            let fb = self.bal.entry(from.clone()).or_default();
            *fb = fb.saturating_sub(fee);
        }
        self.txs.push(AccountTx {
            chain: self.chain,
            hash: hash.clone(),
            block: Some(BlockRef {
                height: self.block,
                hash: format!("{:064x}", self.block),
                time,
            }),
            tx_index,
            from: from.clone(),
            to: moves.first().map(|m| m.1.clone()),
            success,
            fee,
            method: None,
            transfers,
            bridge_deposits: None,
            internal_unlisted: false,
        });
        hash
    }

    fn balance(&self, a: &Address) -> u128 {
        self.bal.get(a).copied().unwrap_or(0)
    }

    /// An amount a sender pays: part of its balance, all of it, or (rarely) more.
    fn amount(&self, rng: &mut Rng, from: &Address) -> u128 {
        let b = self.balance(from);
        match rng.below(10) {
            _ if b == 0 => rng.range(1, 50) as u128 * self.unit / 7,
            0 => b,
            1 => b + rng.range(1, 30) as u128 * self.unit / 13,
            2 => rng.range(1, 999) as u128,
            _ => (b / 1000).max(1) * rng.range(1, 999) as u128 + rng.below(1000) as u128,
        }
        .max(1)
        .min(b.max(1) * 2)
    }
}

/// Hand-made cases, each the smallest graph for a disagreement (DISAGREEMENTS.md), a rule
/// the random graphs reach rarely, or a rule whose choice they never make decisive (each with
/// the mutation it catches).
pub fn fixed_cases() -> Vec<Case> {
    vec![
        d1_case(),
        hop_lead_emptied_case(),
        route_tie_case(),
        poison_tie_case(),
        match_amount_case(),
        two_payments_case([30, 70], Direction::Backward),
        two_payments_case([50, 50], Direction::Backward),
        two_payments_case([30, 70], Direction::Forward),
        rest_mixing_case(),
        hop_lead_dropped_case(false),
        hop_lead_dropped_case(true),
        rest_route_case(),
        ended_over_allocated_case(),
        wide_split_case(),
        seed_self_transfer_case(false),
        seed_self_transfer_case(true),
        seed_other_assets_case(),
        refused_case(Refused::Failed),
        refused_case(Refused::UnconfirmedAsOf),
        refused_case(Refused::AfterAsOf),
        refused_case(Refused::NoTransfer),
        refused_case(Refused::ShareZero),
        refused_case(Refused::ShareAbove),
        refused_case(Refused::Unconfirmed),
        refused_case(Refused::NotMined),
    ]
    .into_iter()
    .chain(checked_fixed_cases())
    .collect()
}

/// Graphs past the default count that reach rules the first ones reach rarely (found by
/// `search_rare_rules`): `over_allocated` (12050, 25415, 23157), a key taken past the
/// work-step budget after it had ended (14598, 29136), the forward graphs of D1 found in
/// 30,000 (24875, Ethereum native, Poison; 19362, Tron native, FIFO: an ended key's lead
/// recomputed with an earlier time; the mutation "a recomputed ended lead keeps its time"
/// differs on them), an apportioning over weights that are all 0 that leaves funds at rest
/// with an equivalent and no amount, so that rule 8 takes the first traced inflow's route
/// (41402; the first of 220,000), and a hop-limit lead emptied into the lead of a key that
/// ends "budget used up" (129685; the first of 220,000).
pub const EXTRA_CASES: &[u64] = &[
    12050, 25415, 23157, 14598, 29136, 24875, 19362, 41402, 129685,
];

/// Wide graphs past the default count (`generate_wide`), for the same purpose: a hop-limit
/// lead emptied into a "budget used up" lead (863; the only one of 30,000).
pub const EXTRA_WIDE_CASES: &[u64] = &[863];

fn fixed_builder(chain: Chain, token: bool, seed: u64) -> (Builder, Rng) {
    fixed_builder_decimals(chain, token, 6, seed)
}

fn fixed_builder_decimals(chain: Chain, token: bool, decimals: u8, seed: u64) -> (Builder, Rng) {
    let asset = if token {
        Asset::token(chain, address(chain, 0xC0FFEE), "TOK", decimals)
    } else {
        Asset::native(chain)
    };
    (
        Builder {
            chain,
            asset,
            token,
            block: 100,
            next_tx_index: 0,
            next_log: 0,
            block_wide_logs: true,
            txs: Vec::new(),
            bal: BTreeMap::new(),
            unit: 1_000_000,
        },
        Rng::new(seed),
    )
}

/// D1: backward, the seed sender A ends at its first step (its history cannot be read); a
/// traced outflow of A from an earlier block reaches it later, from C's history.
fn d1_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 1);
    let (a, bb, c) = (
        address(chain, 0xA),
        address(chain, 0xB),
        address(chain, 0xC),
    );
    b.tx(&mut rng, &a, &[(a.clone(), c.clone(), 50)], true);
    b.block += 1;
    let seed = b.tx(
        &mut rng,
        &a,
        &[(a.clone(), bb.clone(), 100), (c.clone(), bb.clone(), 40)],
        true,
    );
    Case {
        name: "fixed D1 (backward key ended, then reached from an earlier block)".into(),
        chain,
        txs: b.txs,
        seed: AccountSeed {
            tx_hash: seed,
            to: bb,
            token: Some(address(chain, 0xC0FFEE)),
            more: Vec::new(),
        },
        config: AccountTraceConfig {
            direction: Direction::Backward,
            max_hops: 2,
            max_addresses: 8,
            max_history: 20,
            min_amount: None,
            rule: AllocationRule::ProRata,
            check_addresses: false,
            ..AccountTraceConfig::default()
        },
        failing: vec![a],
        page: 10,
        strip_positions: true,
        ordinals: false,
        ghost: None,
        facts: BTreeMap::new(),
        rename: None,
        token_positions_stripped: false,
        multi: false,
        labels: None,
        unlisted: false,
    }
}

/// Rule 6 and rule 9: K's only traced inflow is at the hop limit (a hop-limit lead), then one
/// below it arrives by a shorter route, K's history is read and K is busy: the hop-limit lead
/// is emptied into the busy wallet's lead.
fn hop_lead_emptied_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 2);
    let a = |n| address(chain, n);
    let (f, s, aa, bb, c, k, d) = (a(0xF), a(0x5), a(0xA), a(0xB), a(0xC), a(0x1C), a(0xD));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 1000)], true);
    for (from, to, amount) in [
        (&s, &aa, 700),
        (&s, &c, 300),
        (&aa, &bb, 700),
        (&bb, &k, 700),
        (&c, &k, 300),
        (&d, &k, 1),
        (&d, &k, 2),
        (&d, &k, 3),
    ] {
        b.block += 1;
        b.tx(&mut rng, from, &[(from.clone(), to.clone(), amount)], true);
    }
    Case {
        name: "fixed: hop-limit lead emptied into a busy wallet".into(),
        chain,
        txs: b.txs,
        seed: AccountSeed {
            tx_hash: seed,
            to: s,
            token: Some(address(chain, 0xC0FFEE)),
            more: Vec::new(),
        },
        config: AccountTraceConfig {
            direction: Direction::Forward,
            max_hops: 3,
            max_addresses: 8,
            max_history: 3,
            min_amount: None,
            rule: AllocationRule::ProRata,
            check_addresses: false,
            ..AccountTraceConfig::default()
        },
        failing: Vec::new(),
        page: 10,
        strip_positions: true,
        ordinals: false,
        ghost: None,
        facts: BTreeMap::new(),
        rename: None,
        token_positions_stripped: false,
        multi: false,
        labels: None,
        unlisted: false,
    }
}

fn config(direction: Direction, rule: AllocationRule, max_hops: u32) -> AccountTraceConfig {
    AccountTraceConfig {
        direction,
        max_hops,
        max_addresses: 8,
        max_history: 20,
        min_amount: None,
        rule,
        check_addresses: false,
        ..AccountTraceConfig::default()
    }
}

/// A fixed case from a built graph (token cases: the token at 0xC0FFEE).
fn fixed(name: &str, b: Builder, seed_tx: String, to: Address, config: AccountTraceConfig) -> Case {
    let (chain, token) = (b.chain, b.token);
    Case {
        name: format!("fixed: {name}"),
        chain,
        txs: b.txs,
        seed: AccountSeed {
            tx_hash: seed_tx,
            to,
            token: token.then(|| address(chain, 0xC0FFEE)),
            more: Vec::new(),
        },
        config,
        failing: Vec::new(),
        page: 10,
        strip_positions: chain == Chain::Ethereum && token,
        ordinals: false,
        ghost: None,
        facts: BTreeMap::new(),
        rename: None,
        token_positions_stripped: false,
        multi: false,
        labels: None,
        unlisted: false,
    }
}

/// Each payment in a block of its own, in order.
fn payments(b: &mut Builder, rng: &mut Rng, moves: &[(&Address, &Address, u128)]) -> Vec<String> {
    moves
        .iter()
        .map(|(from, to, amount)| {
            b.block += 1;
            b.tx(
                rng,
                from,
                &[((*from).clone(), (*to).clone(), *amount)],
                true,
            )
        })
        .collect()
}

/// Rule 7 (mutation "payment route from the first of equal largest parts"): K holds 50 from S
/// (hop 1) and 50 by way of A (hop 2) and pays all 100 on: equal parts, the latest (A's, hop 2)
/// gives the payment its route.
fn route_tie_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 3);
    let a = |n| address(chain, n);
    let (f, s, k, aa, z) = (a(0xF), a(0x5), a(0x1C), a(0xA), a(0x2A));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 100)], true);
    payments(
        &mut b,
        &mut rng,
        &[(&s, &k, 50), (&s, &aa, 50), (&aa, &k, 50), (&k, &z, 100)],
    );
    let cfg = config(Direction::Forward, AllocationRule::ProRata, 5);
    fixed("rule 7, equal largest parts in a payment", b, seed, s, cfg)
}

/// §5.1 Poison (mutation "other funds join the first of equal holdings"): K holds 50 from S
/// and 50 by way of A when 30 other funds arrive: they join the latest (A's), whose larger part
/// of K's payment of 65 (40 of it) then gives the payment its route.
fn poison_tie_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 4);
    let a = |n| address(chain, n);
    let (f, s, k, aa, d, z) = (a(0xF), a(0x5), a(0x1C), a(0xA), a(0xD), a(0x2A));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 100)], true);
    payments(
        &mut b,
        &mut rng,
        &[
            (&s, &k, 50),
            (&s, &aa, 50),
            (&aa, &k, 50),
            (&d, &k, 30),
            (&k, &z, 65),
        ],
    );
    let cfg = config(Direction::Forward, AllocationRule::Poison, 5);
    fixed("Poison, other funds and equal holdings", b, seed, s, cfg)
}

/// Rule 5 (mutation "second matching pass ignores the amount"): Tron token histories number an
/// address's own transfers per transaction, so X's payment of 100 to S (X's third transfer)
/// matches S's history only in the second pass, where S's earlier transfer of 10 from X in the
/// same transaction is passed over for being of another amount.
fn match_amount_case() -> Case {
    let chain = Chain::Tron;
    let (mut b, mut rng) = fixed_builder(chain, true, 5);
    let a = |n| address(chain, n);
    let (f, x, y, s) = (a(0xF), a(0x10), a(0x11), a(0x5));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), x.clone(), 115)], true);
    b.block += 1;
    b.tx(
        &mut rng,
        &x,
        &[
            (x.clone(), y.clone(), 5),
            (x.clone(), s.clone(), 10),
            (x.clone(), s.clone(), 100),
        ],
        true,
    );
    let cfg = AccountTraceConfig {
        min_amount: Some(50),
        ..config(Direction::Forward, AllocationRule::ProRata, 4)
    };
    let mut c = fixed("rule 5, the second pass's amount", b, seed, x, cfg);
    c.ordinals = true;
    c
}

/// Rules 5 and 10 step 5: X pays S twice in one Tron transaction, after another transfer, so the
/// lookup numbers the payments 1 and 2 and the histories 0 and 1. X had `amounts` from C and
/// from D before. Each payment is an outgoing (incoming) transfer of its own: of its amount, and
/// of two alike, not the same one twice.
fn two_payments_case(amounts: [u128; 2], direction: Direction) -> Case {
    let chain = Chain::Tron;
    let (mut b, mut rng) = fixed_builder(chain, true, 5);
    let a = |n| address(chain, n);
    let (c, d, x, y, s, z) = (a(0xC), a(0xD), a(0x10), a(0x11), a(0x5), a(0x2A));
    payments(
        &mut b,
        &mut rng,
        &[(&c, &x, amounts[0]), (&d, &x, amounts[1])],
    );
    b.block += 1;
    let seed = b.tx(
        &mut rng,
        &x,
        &[
            (y.clone(), c.clone(), 5),
            (x.clone(), s.clone(), amounts[0]),
            (x.clone(), s.clone(), amounts[1]),
        ],
        true,
    );
    payments(&mut b, &mut rng, &[(&s, &z, amounts[0] + amounts[1])]);
    let cfg = config(direction, AllocationRule::Fifo, 4);
    let name = format!("rules 5 and 10, two payments of {amounts:?} in one, {direction:?}");
    let mut case = fixed(&name, b, seed, s, cfg);
    case.ordinals = true;
    case
}

/// §6 funds at rest (mutation "funds-at-rest mixing point from the first inflow"): K's first
/// traced inflow is spent before other funds arrive; the second is held with them (FIFO), so
/// the mixing point is the held inflow's transaction, not the first's.
fn rest_mixing_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 6);
    let a = |n| address(chain, n);
    let (f, s, k, d, z) = (a(0xF), a(0x5), a(0x1C), a(0xD), a(0x2A));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 100)], true);
    payments(
        &mut b,
        &mut rng,
        &[(&s, &k, 50), (&k, &z, 50), (&d, &k, 20), (&s, &k, 50)],
    );
    let cfg = config(Direction::Forward, AllocationRule::Fifo, 5);
    fixed(
        "§6, funds at rest mixed after the first inflow left",
        b,
        seed,
        s,
        cfg,
    )
}

/// Rule 6 (`hop.lead_dropped`): X's payment to K first carries funds 3 hops from the seed
/// (K's traced inflow at the hop limit 4: a hop-limit lead), then, once W's payment to X is
/// traced (2 hops), mostly W's (FIFO): the same transfer reaches K by a route of 3 hops, joins
/// the first and takes its route, and the hop-limit lead drops to nothing. With `second`, X
/// also pays K 100 more at the hop limit, which stays there: the lead then holds only that and
/// takes its route (transaction, path, time), not the followed payment's (DISAGREEMENTS.md D3;
/// mutation "the hop-limit lead keeps the route it was made with").
fn hop_lead_dropped_case(second: bool) -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 7);
    let a = |n| address(chain, n);
    let (f, s, aa, bb, w, x, k) = (a(0xF), a(0x5), a(0xA), a(0xB), a(0x3), a(0x10), a(0x1C));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 1_800)], true);
    let mut moves = vec![
        (&s, &aa, 800),
        (&s, &w, 400),
        (&s, &k, 500),
        (&aa, &bb, 800),
        (&w, &x, 400),
        (&bb, &x, 800),
        (&x, &k, 700),
    ];
    if second {
        moves.push((&x, &k, 100));
    }
    payments(&mut b, &mut rng, &moves);
    let cfg = config(Direction::Forward, AllocationRule::Fifo, 4);
    let name = if second {
        "rule 6, a hop-limit lead takes the route of an inflow it still holds"
    } else {
        "rule 6, a hop-limit lead drops to nothing"
    };
    fixed(name, b, seed, s, cfg)
}

/// Rule 8 (mutation "the funds-at-rest lead's route recomputed at each step"), pro rata: S pays
/// K 2 and A 1; A pays K 1, D (not traced) pays K 1, and K pays Z 2. K's first step (A's
/// payment not traced yet) splits the 2 over S's 2 and other funds 2: S's inflow keeps 1, and
/// the funds-at-rest lead takes its route. K's second step splits it over S's 2, A's 1 and D's
/// 1: the remainder goes to the largest weight, S's, which is now all spent, so only A's
/// inflow is held. The lead keeps S's route (rule 8): A's inflow (2 hops, another transaction,
/// path, time and sender) would give another.
fn rest_route_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 18);
    let a = |n| address(chain, n);
    let (f, s, k, aa, d, z) = (a(0xF), a(0x5), a(0x1C), a(0xA), a(0xD), a(0x2A));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 3)], true);
    payments(
        &mut b,
        &mut rng,
        &[
            (&s, &k, 2),
            (&s, &aa, 1),
            (&aa, &k, 1),
            (&d, &k, 1),
            (&k, &z, 2),
        ],
    );
    let cfg = config(Direction::Forward, AllocationRule::ProRata, 5);
    fixed(
        "rule 8, funds at rest keep their route when the inflow it came from is spent",
        b,
        seed,
        s,
        cfg,
    )
}

/// Rule 9 (mutation "an ending key's over_allocated part left at 0"), Poison, `max-addresses`
/// 4 (32 work steps): P first pays the zero address 500 and 1,000 out of S's 990 and the other
/// funds they absorb (equivalents 165 and 330). Q's payment of 1,000 to P carries only 50 of
/// the seed (Q's 50 absorbed 950 other funds); traced on P's second step, it absorbs the other
/// funds that follow it, takes most of the 1,000 and brings 20 of equivalent where S's funds
/// brought 330: the payment already sent on carries 216 now (P's part of `over_allocated`
/// 114). K2 then pays P 1 and 29 other addresses 1 each; those end "budget used up" (no history
/// left to read) and use up the work steps, so P is taken past them and ends "budget used up":
/// its part is what it sent on and holds (830 + 324) less all that reached it (1,041), 113.
fn ended_over_allocated_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 12);
    let a = |n| address(chain, n);
    let (f, s, q, e, p, d, k2, z) = (
        a(0xF),
        a(0x5),
        a(0x9),
        a(0xE),
        a(0x1C),
        a(0xD),
        a(0x2C),
        zero(chain),
    );
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 2_000)], true);
    payments(
        &mut b,
        &mut rng,
        &[
            (&s, &q, 50),
            (&e, &q, 950),
            (&s, &p, 990),
            (&p, &z, 500),
            (&q, &p, 1_000),
            (&d, &p, 1_000),
            (&p, &z, 1_000),
            (&s, &k2, 30),
        ],
    );
    let mut fan = vec![(k2.clone(), p.clone(), 1)];
    fan.extend((0..29).map(|i| (k2.clone(), a(0x500 + i), 1)));
    b.block += 1;
    b.tx(&mut rng, &k2, &fan, true);
    let cfg = AccountTraceConfig {
        max_addresses: 4,
        max_history: 100,
        min_amount: Some(1),
        ..config(Direction::Forward, AllocationRule::Poison, 3)
    };
    fixed(
        "rule 9, an ending key's part of over_allocated",
        b,
        seed,
        s,
        cfg,
    )
}

/// §5.1 (mutations "products wrap at 128 bits", "wide products divided first"): an 18-decimal
/// token, S holding 50,000 tokens of other funds and 30,000 traced pays 70,000 on: each part's
/// product is past 2^128.
fn wide_split_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder_decimals(chain, true, 18, 8);
    let a = |n| address(chain, n);
    let (f, s, d, z) = (a(0xF), a(0x5), a(0xD), a(0x2A));
    b.tx(
        &mut rng,
        &d,
        &[(d.clone(), s.clone(), 50_000_000_000_000_000_000_017)],
        true,
    );
    b.block += 1;
    let seed = b.tx(
        &mut rng,
        &f,
        &[(f.clone(), s.clone(), 30_000_000_000_000_000_000_011)],
        true,
    );
    payments(
        &mut b,
        &mut rng,
        &[(&s, &z, 70_000_000_000_000_000_000_003)],
    );
    let cfg = config(Direction::Forward, AllocationRule::ProRata, 3);
    fixed("§5.1, products past 128 bits", b, seed, s, cfg)
}

/// Rule 1: a seed transaction in which the seed address also pays itself (left out of the seed
/// transfers); with `only`, that is its only transfer to the seed address (refused).
fn seed_self_transfer_case(only: bool) -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 9);
    let a = |n| address(chain, n);
    let (f, s, z) = (a(0xF), a(0x5), a(0x2A));
    let mut moves = vec![(s.clone(), s.clone(), 30)];
    if !only {
        moves.push((f.clone(), s.clone(), 70));
    }
    let seed = b.tx(&mut rng, &f, &moves, true);
    payments(&mut b, &mut rng, &[(&s, &z, 50)]);
    let cfg = config(Direction::Forward, AllocationRule::ProRata, 3);
    let name = if only {
        "rule 1, the seed address only pays itself (refused)"
    } else {
        "rule 1, the seed address also pays itself"
    };
    fixed(name, b, seed, s, cfg)
}

/// Rule 1: the seed transaction also pays the seed address ether and another token; only the
/// traced token's transfer is a seed transfer.
fn seed_other_assets_case() -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 10);
    let a = |n| address(chain, n);
    let (f, s, z) = (a(0xF), a(0x5), a(0x2A));
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), 100)], true);
    let t = b.txs.last_mut().unwrap();
    let first = t.transfers[0].clone();
    let other = Asset::token(chain, a(0xBEEF), "OTH", 6);
    for (i, (asset, amount, kind)) in [
        (
            Asset::native(chain),
            5_000_000_000_000_000_000,
            TransferKind::Native,
        ),
        (other, 7, TransferKind::Token),
    ]
    .into_iter()
    .enumerate()
    {
        t.transfers.push(Transfer {
            index: first.index + 1 + i as u32,
            amount: Amount::new(amount, asset.decimals),
            asset,
            kind,
            ..first.clone()
        });
    }
    payments(&mut b, &mut rng, &[(&s, &z, 60)]);
    let cfg = config(Direction::Forward, AllocationRule::ProRata, 3);
    fixed(
        "rule 1, a seed transaction with other assets too",
        b,
        seed,
        s,
        cfg,
    )
}

/// Seeds rule 1 refuses.
#[derive(Debug, Clone, Copy)]
pub enum Refused {
    /// The seed transaction failed (its transfers still listed).
    Failed,
    /// The seed transaction is not in a block, traced as of a block.
    UnconfirmedAsOf,
    /// The seed transaction is in a block after the as-of block.
    AfterAsOf,
    /// The seed transaction is not in a block, and no as-of block (D2: refused since rule 1
    /// asks for a confirmed seed also without one; its transfers still listed, so that
    /// tracing it would give a report).
    Unconfirmed,
    /// D2 as the data sources report a transaction not mined yet: in no block, not succeeded,
    /// nothing moved (no as-of block).
    NotMined,
    /// No transfer of the asset to the seed address.
    NoTransfer,
    /// A share of 0.
    ShareZero,
    /// A share above the seed transfers' sum.
    ShareAbove,
}

fn refused_case(kind: Refused) -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 11);
    let a = |n| address(chain, n);
    let (f, s, other, z) = (a(0xF), a(0x5), a(0x6), a(0x2A));
    let to = if matches!(kind, Refused::NoTransfer) {
        other
    } else {
        s.clone()
    };
    let seed = b.tx(&mut rng, &f, &[(f.clone(), to, 100)], true);
    payments(&mut b, &mut rng, &[(&s, &z, 60)]);
    let seed_block = b.txs[0].block.as_ref().map(|x| x.height).unwrap_or(0);
    match kind {
        Refused::Failed => b.txs[0].success = false,
        Refused::Unconfirmed | Refused::UnconfirmedAsOf => b.txs[0].block = None,
        Refused::NotMined => {
            let t = &mut b.txs[0];
            t.block = None;
            t.success = false;
            t.transfers.clear();
        }
        _ => {}
    }
    let cfg = AccountTraceConfig {
        seed_share: match kind {
            Refused::ShareZero => Some(0),
            Refused::ShareAbove => Some(101),
            _ => None,
        },
        as_of_height: match kind {
            Refused::UnconfirmedAsOf => Some(b.block),
            Refused::AfterAsOf => Some(seed_block - 1),
            _ => None,
        },
        ..config(Direction::Forward, AllocationRule::ProRata, 3)
    };
    let name = match kind {
        Refused::Unconfirmed => {
            "D2: an unconfirmed seed without an as-of block (rule 1 refuses)".to_string()
        }
        Refused::NotMined => {
            "D2 as sources report it: not mined, not succeeded, nothing moved".to_string()
        }
        _ => format!("rule 1 refuses: {kind:?}"),
    };
    fixed(&name, b, seed, s, cfg)
}

/// Case number `n` (deterministic).
pub fn generate(n: u64) -> Case {
    generate_in(n, false)
}

/// Wide case number `n`: an 18-decimal token whose amounts are past 2^64, so that the
/// products of §5.1's splits need more than 128 bits.
pub fn generate_wide(n: u64) -> Case {
    generate_in(n, true)
}

fn generate_in(n: u64, wide: bool) -> Case {
    let mut rng = Rng::new(if wide { n + 1 + (1 << 40) } else { n + 1 });
    let chain = if rng.chance(50) {
        Chain::Ethereum
    } else {
        Chain::Tron
    };
    let token = rng.chance(50) || wide;
    let contract = address(chain, 0xC0FFEE);
    let asset = if token {
        Asset::token(chain, contract.clone(), "TOK", if wide { 18 } else { 6 })
    } else {
        Asset::native(chain)
    };
    let unit: u128 = match (chain, token) {
        _ if wide => 100_000_000_000_000_000_000,
        (Chain::Ethereum, false) => 1_000_000_000_000_000,
        _ => 1_000_000,
    };
    let mut b = Builder {
        chain,
        asset,
        token,
        block: 1_000 + rng.below(50),
        next_tx_index: 0,
        next_log: 0,
        block_wide_logs: rng.chance(80),
        txs: Vec::new(),
        bal: BTreeMap::new(),
        unit,
    };
    let n_part = rng.range(3, 7);
    let parts: Vec<Address> = (0..n_part).map(|i| address(chain, 0x1000 + i)).collect();
    let externals: Vec<Address> = (0..rng.range(1, 3))
        .map(|i| address(chain, 0x2000 + i))
        .collect();
    let faucet = address(chain, 0xFA0CE7);
    let strangers: Vec<Address> = (0..2).map(|i| address(chain, 0x3000 + i)).collect();
    let z = zero(chain);
    let mut motifs: Vec<String> = Vec::new();

    // Funding.
    for p in &parts {
        if rng.chance(85) {
            if rng.chance(40) {
                b.new_block(&mut rng);
            }
            let a = rng.range(5, 500) as u128 * unit + rng.below128(unit);
            let src = if token && rng.chance(15) {
                z.clone()
            } else {
                faucet.clone()
            };
            b.tx(&mut rng, &faucet, &[(src, p.clone(), a)], true);
        }
    }
    // Activity.
    let n_tx = rng.range(6, 26);
    for _ in 0..n_tx {
        if rng.chance(60) {
            b.new_block(&mut rng);
        }
        let s = rng.pick(&parts);
        let others: Vec<Address> = parts
            .iter()
            .chain(externals.iter())
            .filter(|a| **a != s)
            .cloned()
            .collect();
        let r = rng.pick(&others);
        let motif = rng.below(100);
        match motif {
            0..=54 => {
                let a = b.amount(&mut rng, &s);
                let to = if rng.chance(3) { z.clone() } else { r };
                b.tx(&mut rng, &s, &[(s.clone(), to, a)], true);
            }
            55..=62 => {
                // One sender pays two.
                let r2 = rng.pick(&others);
                let a1 = b.amount(&mut rng, &s) / 2 + 1;
                let a2 = b.amount(&mut rng, &s) / 3 + 1;
                b.tx(
                    &mut rng,
                    &s,
                    &[(s.clone(), r.clone(), a1), (s.clone(), r2, a2)],
                    true,
                );
                motifs.push("multi_pay".into());
            }
            63..=69 => {
                // Two senders pay one address in one transaction.
                let s2 = rng.pick(&others);
                let a1 = b.amount(&mut rng, &s);
                let a2 = b.amount(&mut rng, &s2);
                let to = if r == s2 { rng.pick(&externals) } else { r };
                if s2 != to {
                    b.tx(
                        &mut rng,
                        &s,
                        &[(s.clone(), to.clone(), a1), (s2.clone(), to, a2)],
                        true,
                    );
                    motifs.push("multi_sender".into());
                }
            }
            70..=76 => {
                // Dust from a stranger.
                let d = rng.pick(&strangers);
                let a = rng.range(1, 900) as u128;
                let to = rng.pick(&parts);
                b.tx(&mut rng, &d, &[(d.clone(), to, a)], true);
                motifs.push("dust".into());
            }
            77..=81 => {
                // Ping-pong in one block.
                let a = b.amount(&mut rng, &s);
                b.tx(&mut rng, &s, &[(s.clone(), r.clone(), a)], true);
                let back = (a / rng.range(1, 3) as u128).max(1);
                b.tx(&mut rng, &r, &[(r.clone(), s.clone(), back)], true);
                motifs.push("ping_pong".into());
            }
            82..=85 => {
                // Round trip in one transaction: s→r, r→x, x→r.
                let x = rng.pick(&others);
                if x != r {
                    let a = b.amount(&mut rng, &s);
                    let a2 = (a / 2).max(1);
                    let a3 = (a2 / rng.range(1, 2) as u128).max(1);
                    b.tx(
                        &mut rng,
                        &s,
                        &[
                            (s.clone(), r.clone(), a),
                            (r.clone(), x.clone(), a2),
                            (x.clone(), r.clone(), a3),
                        ],
                        true,
                    );
                    motifs.push("round_trip".into());
                }
            }
            86..=88 => {
                // Mint (tokens) or a payment to the zero address.
                if token {
                    let a = rng.range(1, 100) as u128 * unit;
                    b.tx(&mut rng, &s, &[(z.clone(), s.clone(), a)], true);
                } else {
                    let a = b.amount(&mut rng, &s);
                    b.tx(&mut rng, &s, &[(s.clone(), z.clone(), a)], true);
                }
                motifs.push("zero".into());
            }
            89..=90 => {
                b.tx(&mut rng, &s, &[], false);
                motifs.push("failed".into());
            }
            91..=92 => {
                let a = b.amount(&mut rng, &s);
                b.tx(&mut rng, &s, &[(s.clone(), s.clone(), a)], true);
                motifs.push("self".into());
            }
            93..=94 => {
                b.tx(&mut rng, &s, &[(s.clone(), r, 0)], true);
                motifs.push("zero_amount".into());
            }
            _ => {
                // A sweep of everything.
                let a = b.balance(&s).max(1);
                b.tx(&mut rng, &s, &[(s.clone(), r, a)], true);
                motifs.push("sweep".into());
            }
        }
    }

    // The seed: a transaction paying some address in the asset from another.
    let direction = if rng.chance(50) {
        Direction::Forward
    } else {
        Direction::Backward
    };
    let candidates: Vec<(usize, Address)> = b
        .txs
        .iter()
        .enumerate()
        .filter(|(_, t)| t.success)
        .flat_map(|(i, t)| {
            t.transfers
                .iter()
                .filter(|x| x.from != x.to && x.amount.raw > 0)
                .map(move |x| (i, x.to.clone()))
        })
        .collect();
    let (si, to) = if candidates.is_empty() {
        // Always something: pay the first participant.
        b.new_block(&mut rng);
        let a = rng.range(1, 100) as u128 * unit;
        b.tx(
            &mut rng,
            &faucet,
            &[(faucet.clone(), parts[0].clone(), a)],
            true,
        );
        (b.txs.len() - 1, parts[0].clone())
    } else {
        let half = candidates.len() / 2;
        let pool = match direction {
            Direction::Forward if rng.chance(70) => &candidates[..half.max(1)],
            Direction::Backward if rng.chance(70) => &candidates[half..],
            _ => &candidates[..],
        };
        rng.pick(pool)
    };
    // Sometimes a seed transaction that pays the seed address twice (one part possibly 0).
    let (si, to) = if rng.chance(12) {
        let s2 = rng.pick(&parts);
        let others: Vec<Address> = parts.iter().filter(|a| **a != s2).cloned().collect();
        let r = rng.pick(&others);
        let x = rng.pick(&strangers);
        let a1 = b.amount(&mut rng, &s2);
        let a2 = if rng.chance(50) {
            0
        } else {
            rng.range(1, 99) as u128
        };
        if rng.chance(50) {
            b.new_block(&mut rng);
        }
        b.tx(
            &mut rng,
            &s2,
            &[(s2.clone(), r.clone(), a1), (x.clone(), r.clone(), a2)],
            true,
        );
        motifs.push("seed_pair".into());
        (b.txs.len() - 1, r)
    } else if rng.chance(8) {
        // The seed transaction pays the same funds to the seed address twice: s pays r, r pays
        // x and x pays r back, all in it (§4.5, "Reaching a key again").
        let x = rng.pick(&externals);
        let s2 = rng.pick(&parts);
        let r = rng.pick(
            &parts
                .iter()
                .filter(|a| **a != s2)
                .cloned()
                .collect::<Vec<_>>(),
        );
        let a = b.amount(&mut rng, &s2).max(3);
        let a2 = rng.range128(1, a);
        let a3 = rng.range128(1, a2);
        if rng.chance(50) {
            b.new_block(&mut rng);
        }
        b.tx(
            &mut rng,
            &s2,
            &[
                (s2.clone(), r.clone(), a),
                (r.clone(), x.clone(), a2),
                (x.clone(), r.clone(), a3),
            ],
            true,
        );
        motifs.push("seed_round_trip".into());
        (b.txs.len() - 1, r)
    } else {
        (si, to)
    };
    let seed_tx = b.txs[si].clone();
    let seed = AccountSeed {
        tx_hash: seed_tx.hash.clone(),
        to: to.clone(),
        token: token.then(|| contract.clone()),
        more: Vec::new(),
    };

    // Settings.
    let rule = rng.pick(&[
        AllocationRule::ProRata,
        AllocationRule::Fifo,
        AllocationRule::Lifo,
        AllocationRule::Libr,
        AllocationRule::Poison,
    ]);
    let seed_sum: u128 = seed_tx
        .transfers
        .iter()
        .filter(|x| x.to == to && x.from != to)
        .map(|x| x.amount.raw)
        .sum();
    // Movements per address (for busy thresholds at the edge).
    let mut moves: BTreeMap<Address, u32> = BTreeMap::new();
    for t in &b.txs {
        if t.success {
            for x in &t.transfers {
                if x.from != x.to {
                    *moves.entry(x.from.clone()).or_default() += 1;
                    *moves.entry(x.to.clone()).or_default() += 1;
                }
            }
        }
        if !token && t.fee > 0 {
            *moves.entry(t.from.clone()).or_default() += 1;
        }
    }
    let counts: Vec<u32> = moves.values().copied().collect();
    let max_history = match rng.below(50) {
        0 => 0,
        1..=20 => rng.pick(&counts),
        21..=25 => rng.pick(&counts).saturating_sub(1),
        _ => rng.range(4, 30) as u32,
    };
    let transfer_amounts: Vec<u128> = b
        .txs
        .iter()
        .flat_map(|t| t.transfers.iter().map(|x| x.amount.raw))
        .filter(|&a| a > 0 && a <= seed_sum)
        .collect();
    let seed_share = if rng.chance(10) && seed_sum > 1 {
        Some(rng.range(1, (seed_sum.min(u64::MAX as u128)) as u64) as u128)
    } else {
        None
    };
    let traced = seed_share.unwrap_or(seed_sum);
    let min_amount = match rng.below(20) {
        0..=8 => None,
        9..=12 if !transfer_amounts.is_empty() => {
            let a = rng.pick(&transfer_amounts);
            (a <= traced).then_some(a)
        }
        13..=17 => Some((traced / rng.range(5, 400) as u128).max(1)),
        18 => Some(traced + 1),
        _ => Some(0),
    };
    let blocks: Vec<u64> = b
        .txs
        .iter()
        .filter_map(|t| t.block.as_ref().map(|x| x.height))
        .filter(|&h| h >= seed_tx.block.as_ref().unwrap().height)
        .collect();
    let as_of_height = match rng.below(100) {
        // Before the seed: refused (§4.5 rule 1).
        0..=1 => Some(seed_tx.block.as_ref().unwrap().height - 1),
        2..=46 => Some(rng.pick(&blocks)),
        _ => None,
    };
    let mixed_in = if rng.chance(5) {
        Some(rng.pick(&b.txs).hash.clone())
    } else {
        None
    };
    let config = AccountTraceConfig {
        direction,
        max_hops: if rng.chance(2) {
            0
        } else {
            rng.pick(&[1, 2, 2, 2, 3, 3, 4])
        },
        max_addresses: if rng.chance(1) {
            0
        } else {
            rng.range(1, 8) as u32
        },
        max_history,
        min_amount,
        rule,
        check_addresses: false,
        seed_share,
        mixed_in,
        as_of_height,
        ..AccountTraceConfig::default()
    };
    let failing = if rng.chance(6) {
        vec![rng.pick(&parts)]
    } else {
        Vec::new()
    };
    let ghost = if rng.chance(7) {
        let st = seed_tx.block.as_ref().unwrap();
        let g = address(chain, 0x6405_7000);
        let a = rng.range(1, 400) as u128 * unit / 3 + 1;
        motifs.push("ghost".into());
        Some(Transfer {
            tx_hash: seed_tx.hash.clone(),
            index: seed_tx.transfers.iter().map(|x| x.index).max().unwrap_or(0) + 1,
            block_height: st.height,
            tx_index: seed_tx.tx_index,
            time: st.time,
            from: g,
            to: to.clone(),
            asset: b.asset.clone(),
            amount: Amount::new(a, b.asset.decimals),
            kind: if token {
                TransferKind::Token
            } else {
                TransferKind::Internal
            },
        })
    } else {
        None
    };
    let strip_positions = chain == Chain::Ethereum && token;
    let ordinals = chain == Chain::Tron && token && rng.chance(80);
    motifs.sort();
    motifs.dedup();
    Case {
        name: format!(
            "synthetic {}#{n} ({:?} {} {:?} {:?}; {})",
            if wide { "wide " } else { "" },
            chain,
            if token { "token" } else { "native" },
            direction,
            rule,
            motifs.join(",")
        ),
        chain,
        txs: b.txs,
        seed,
        config,
        failing,
        page: rng.range(2, 9) as usize,
        strip_positions,
        ordinals,
        ghost,
        facts: BTreeMap::new(),
        rename: None,
        token_positions_stripped: false,
        multi: false,
        labels: None,
        unlisted: false,
    }
}

// ---------------------------------------------------------------------------------------------
// Graphs with address checks on (§4.5 rules 13 to 18): several assets, contracts, busy
// wallets, deposit addresses, swaps and WETH.
// ---------------------------------------------------------------------------------------------

/// One move of [`Multi::tx`]: (from, to, asset, amount).
pub type AMove = (Address, Address, Asset, u128);

/// A graph of several assets being built: balances per address and asset follow the chain
/// order of generation. Lookups list ether first (the transaction's own value, then internal
/// transfers), then token transfers by log index (§4.5 Terms, "lookup").
pub struct Multi {
    pub chain: Chain,
    pub block: u64,
    next_tx_index: u32,
    next_log: u32,
    pub txs: Vec<AccountTx>,
    bal: BTreeMap<(Address, Option<Address>), u128>,
}

impl Multi {
    pub fn new(chain: Chain, block: u64) -> Multi {
        Multi {
            chain,
            block,
            next_tx_index: 0,
            next_log: 0,
            txs: Vec::new(),
            bal: BTreeMap::new(),
        }
    }

    pub fn new_block(&mut self, rng: &mut Rng) {
        self.block += rng.range(1, 3);
        self.next_tx_index = rng.below(3) as u32;
        self.next_log = rng.below(4) as u32;
    }

    pub fn balance(&self, a: &Address, asset: &Asset) -> u128 {
        self.bal
            .get(&(a.clone(), asset.contract.clone()))
            .copied()
            .unwrap_or(0)
    }

    /// A successful transaction sent by `from` paying `fee` (native base units).
    pub fn tx(&mut self, rng: &mut Rng, from: &Address, moves: &[AMove], fee: u128) -> String {
        let hash = tx_hash(self.chain, rng);
        let step = if self.chain == Chain::Tron { 3 } else { 12 };
        let time = 1_600_000_000 + self.block * step;
        let tx_index = if self.chain == Chain::Tron {
            0
        } else {
            self.next_tx_index
        };
        self.next_tx_index += rng.range(1, 2) as u32;
        let mut ordered: Vec<&AMove> = moves.iter().filter(|m| m.2.contract.is_none()).collect();
        ordered.extend(moves.iter().filter(|m| m.2.contract.is_some()));
        let mut transfers = Vec::new();
        let mut native_index = 0u32;
        for (i, (f, t, asset, a)) in ordered.into_iter().enumerate() {
            let index = if asset.contract.is_some() {
                let x = self.next_log.max(native_index);
                self.next_log = x + rng.range(1, 2) as u32;
                x
            } else {
                let x = native_index;
                native_index += 1;
                x
            };
            transfers.push(Transfer {
                tx_hash: hash.clone(),
                index,
                block_height: self.block,
                tx_index,
                time,
                from: f.clone(),
                to: t.clone(),
                asset: asset.clone(),
                amount: Amount::new(*a, asset.decimals),
                kind: match (&asset.contract, f == from && i == 0) {
                    (Some(_), _) => TransferKind::Token,
                    (None, true) => TransferKind::Native,
                    (None, false) => TransferKind::Internal,
                },
            });
            let fb = self
                .bal
                .entry((f.clone(), asset.contract.clone()))
                .or_default();
            *fb = fb.saturating_sub(*a);
            let tb = self
                .bal
                .entry((t.clone(), asset.contract.clone()))
                .or_default();
            *tb = tb.saturating_add(*a);
        }
        if fee > 0 {
            let fb = self.bal.entry((from.clone(), None)).or_default();
            *fb = fb.saturating_sub(fee);
        }
        self.txs.push(AccountTx {
            chain: self.chain,
            hash: hash.clone(),
            block: Some(BlockRef {
                height: self.block,
                hash: format!("{:064x}", self.block),
                time,
            }),
            tx_index,
            from: from.clone(),
            to: moves.first().map(|m| m.1.clone()),
            success: true,
            fee,
            method: None,
            transfers,
            bridge_deposits: None,
            internal_unlisted: false,
        });
        hash
    }

    /// An amount `from` pays in `asset`: part of its balance, all of it, or (rarely) more.
    fn amount(&self, rng: &mut Rng, from: &Address, asset: &Asset, unit: u128) -> u128 {
        let b = self.balance(from, asset);
        match rng.below(10) {
            _ if b == 0 => rng.range(1, 50) as u128 * unit / 7,
            0 => b,
            1 => b + rng.range(1, 30) as u128 * unit / 13,
            _ => (b / 1000).max(1) * rng.range(1, 999) as u128 + rng.below(1000) as u128,
        }
        .max(1)
    }
}

/// The assets of a checked graph: native, TOK (6 decimals), OTH (18) and, on Ethereum, WETH.
pub struct Assets {
    pub native: Asset,
    pub tok: Asset,
    pub oth: Asset,
    pub weth: Option<Asset>,
}

impl Assets {
    pub fn new(chain: Chain) -> Assets {
        Assets {
            native: Asset::native(chain),
            tok: Asset::token(chain, address(chain, 0xC0FFEE), "TOK", 6),
            oth: Asset::token(chain, address(chain, 0xBEEF), "OTH", 18),
            weth: (chain == Chain::Ethereum)
                .then(|| Asset::token(chain, address(chain, WETH), "WETH", 18)),
        }
    }

    fn all(&self) -> Vec<Asset> {
        let mut v = vec![self.native.clone(), self.tok.clone(), self.oth.clone()];
        v.extend(self.weth.clone());
        v
    }

    fn unit(&self, a: &Asset) -> u128 {
        match (&a.contract, a.decimals) {
            (None, 18) => 1_000_000_000_000_000,
            (None, _) => 1_000_000,
            (Some(_), 18) => 1_000_000_000_000_000,
            _ => 1_000_000,
        }
    }
}

/// Addresses of a checked graph.
pub const WETH: u64 = 0xEEEE;
pub const DEX1: u64 = 0xD1;
pub const DEX2: u64 = 0xD2;
pub const POOL: u64 = 0xD3;
pub const SAFE: u64 = 0x5AFE;
pub const COLLECTOR: u64 = 0xC011;
pub const BUSY: u64 = 0xB5;

/// Extra activity around the busy thresholds (1,000 and 10,000), the graph's own counts added.
fn busy_extra(rng: &mut Rng) -> u64 {
    rng.pick(&[
        0, 0, 990, 995, 998, 999, 1_000, 1_003, 9_990, 9_998, 10_000, 25_000,
    ])
}

/// Checked case number `n` (deterministic): a graph of several assets with address checks on.
pub fn generate_checked(n: u64) -> Case {
    let mut rng = Rng::new(n + 1 + (1 << 41));
    let chain = if rng.chance(65) {
        Chain::Ethereum
    } else {
        Chain::Tron
    };
    let assets = Assets::new(chain);
    let all = assets.all();
    let a = |x: u64| address(chain, x);
    let mut b = Multi::new(chain, 1_000 + rng.below(50));
    let n_part = rng.range(3, 6);
    let parts: Vec<Address> = (0..n_part).map(|i| a(0x1000 + i)).collect();
    let externals: Vec<Address> = (0..rng.range(1, 2)).map(|i| a(0x2000 + i)).collect();
    let faucet = a(0xFA0CE7);
    let stranger = a(0x3000);
    let (dex1, dex2, pool, safe, collector, busy) =
        (a(DEX1), a(DEX2), a(POOL), a(SAFE), a(COLLECTOR), a(BUSY));
    let dexes = [dex1.clone(), dex2.clone()];
    let mut motifs: Vec<String> = Vec::new();
    let mut facts: BTreeMap<Address, FactPatch> = BTreeMap::new();
    let source = |rng: &mut Rng| rng.chance(50).then(|| "sourcify.dev".to_string());
    facts.insert(
        dex1.clone(),
        FactPatch {
            contract: true,
            name: Some(rng.pick(&["UniswapV2Pair", "SwapRouter"]).to_string()),
            name_source: source(&mut rng),
            // A code hash that is no Safe proxy's (rule 14 step 2).
            code_hash: rng.chance(30).then(|| format!("0x{}", "ab".repeat(32))),
            ..Default::default()
        },
    );
    facts.insert(
        dex2.clone(),
        FactPatch {
            contract: true,
            ..Default::default()
        },
    );
    facts.insert(
        pool.clone(),
        FactPatch {
            contract: true,
            name: Some("Vault".into()),
            name_source: source(&mut rng),
            ..Default::default()
        },
    );
    facts.insert(
        safe.clone(),
        FactPatch {
            contract: true,
            name: Some(
                rng.pick(&["GnosisSafeProxy", " SafeProxy ", "SafeProxy"])
                    .to_string(),
            ),
            name_source: rng.chance(25).then(|| "sourcify.dev".to_string()),
            // Rule 14 step 2: a Safe proxy's code hash, in either case, makes a wallet whatever
            // the name's source.
            code_hash: rng.chance(40).then(|| {
                let h = rng.pick(&SAFE_PROXY_CODE_HASHES);
                if rng.chance(30) {
                    h.to_uppercase().replacen("0X", "0x", 1)
                } else {
                    h.to_string()
                }
            }),
            ..Default::default()
        },
    );
    if let Some(w) = &assets.weth {
        facts.insert(
            w.contract.clone().expect("a token"),
            FactPatch {
                contract: true,
                name: Some("WETH9".into()),
                name_source: source(&mut rng),
                ..Default::default()
            },
        );
    }
    for (addr, pct) in [(&collector, 85), (&busy, 100)] {
        if rng.chance(pct) {
            let (t, k) = (busy_extra(&mut rng), busy_extra(&mut rng));
            facts.insert(
                addr.clone(),
                FactPatch {
                    extra_txs: t,
                    extra_tokens: k,
                    txs_at_least: rng.chance(20),
                    tokens_at_least: rng.chance(20),
                    ..Default::default()
                },
            );
        }
    }
    for p in &parts {
        if rng.chance(8) {
            facts.insert(
                p.clone(),
                FactPatch {
                    extra_txs: busy_extra(&mut rng),
                    ..Default::default()
                },
            );
        }
    }
    let fee = |rng: &mut Rng, chain: Chain| -> u128 {
        if rng.chance(60) {
            0
        } else if chain == Chain::Ethereum {
            rng.range(1, 900) as u128 * 1_000_000_000_000
        } else {
            rng.range(1, 900) as u128 * 1_000
        }
    };
    // Funding: each participant gets one or two assets.
    for p in &parts {
        for asset in &all {
            if rng.chance(55) {
                if rng.chance(40) {
                    b.new_block(&mut rng);
                }
                let amount = rng.range(5, 500) as u128 * assets.unit(asset)
                    + rng.below128(assets.unit(asset));
                let src = if asset.contract.is_some() && rng.chance(10) {
                    zero(chain)
                } else {
                    faucet.clone()
                };
                b.tx(
                    &mut rng,
                    &faucet,
                    &[(src, p.clone(), asset.clone(), amount)],
                    0,
                );
            }
        }
    }
    let pick_asset = |rng: &mut Rng, b: &Multi, s: &Address| -> Asset {
        let held: Vec<Asset> = all
            .iter()
            .filter(|x| b.balance(s, x) > 0)
            .cloned()
            .collect();
        if held.is_empty() || rng.chance(5) {
            rng.pick(&all)
        } else {
            rng.pick(&held)
        }
    };
    let n_tx = rng.range(8, 24);
    let mut deposits = 0u64;
    // Seeds that lead into the motifs: forward (a payment into the address that then swaps or
    // sweeps) and backward (what a swap paid, or a sweep).
    let mut hot_fwd: Vec<(usize, Address, Option<Address>)> = Vec::new();
    let mut hot_back: Vec<(usize, Address, Option<Address>)> = Vec::new();
    let last_into = |b: &Multi,
                     s: &Address,
                     x: &Asset|
     -> Option<(usize, Address, Option<Address>)> {
        b.txs.iter().enumerate().rev().find_map(|(i, t)| {
            t.transfers
                .iter()
                .any(|m| {
                    &m.to == s && &m.from != s && m.amount.raw > 0 && m.asset.contract == x.contract
                })
                .then(|| (i, s.clone(), x.contract.clone()))
        })
    };
    for _ in 0..n_tx {
        if rng.chance(55) {
            b.new_block(&mut rng);
        }
        let s = rng.pick(&parts);
        let others: Vec<Address> = parts
            .iter()
            .chain(externals.iter())
            .filter(|x| **x != s)
            .cloned()
            .collect();
        let r = rng.pick(&others);
        let x = pick_asset(&mut rng, &b, &s);
        let ux = assets.unit(&x);
        let f = fee(&mut rng, chain);
        match rng.below(100) {
            0..=27 => {
                let amount = b.amount(&mut rng, &s, &x, ux);
                b.tx(&mut rng, &s, &[(s.clone(), r, x, amount)], f);
            }
            28..=45 => {
                // A swap: s pays a contract X; it (or the pool) pays s back in Y (and Z).
                let c = if rng.chance(15) {
                    pool.clone()
                } else {
                    rng.pick(&dexes)
                };
                let others_assets: Vec<Asset> = all
                    .iter()
                    .filter(|y| y.contract != x.contract)
                    .cloned()
                    .collect();
                let y = rng.pick(&others_assets);
                let amount = b.amount(&mut rng, &s, &x, ux);
                let back = rng.range(1, 900) as u128 * assets.unit(&y) / 3 + 1;
                let payer = if rng.chance(20) {
                    pool.clone()
                } else {
                    c.clone()
                };
                let mut moves = vec![(s.clone(), c.clone(), x.clone(), amount)];
                if rng.chance(12) {
                    // Two payments into the contract in one transaction.
                    moves.push((s.clone(), c.clone(), x.clone(), amount / 3 + 1));
                    motifs.push("swap_two_in".into());
                }
                let to = if rng.chance(12) {
                    motifs.push("swap_and_send".into());
                    r.clone()
                } else {
                    s.clone()
                };
                hot_fwd.extend(last_into(&b, &s, &x));
                hot_back.push((b.txs.len(), to.clone(), y.contract.clone()));
                moves.push((payer, to.clone(), y.clone(), back));
                if rng.chance(25) {
                    let z = rng.pick(&others_assets);
                    let back2 = rng.range(1, 900) as u128 * assets.unit(&z) / 5 + 1;
                    moves.push((c.clone(), to.clone(), z, back2));
                    motifs.push("swap_two_out".into());
                }
                if rng.chance(10) {
                    moves.push((c.clone(), s.clone(), x.clone(), amount / 10 + 1));
                    motifs.push("swap_change".into());
                }
                b.tx(&mut rng, &s, &moves, f);
                motifs.push("swap".into());
            }
            46..=52 => {
                // WETH: wrap or unwrap.
                if let Some(w) = &assets.weth {
                    let wc = w.contract.clone().expect("a token");
                    if rng.chance(50) {
                        hot_fwd.extend(last_into(&b, &s, &assets.native));
                        hot_back.push((b.txs.len(), s.clone(), w.contract.clone()));
                        let amount =
                            b.amount(&mut rng, &s, &assets.native, assets.unit(&assets.native));
                        b.tx(
                            &mut rng,
                            &s,
                            &[
                                (s.clone(), wc.clone(), assets.native.clone(), amount),
                                (wc, s.clone(), w.clone(), amount),
                            ],
                            f,
                        );
                        motifs.push("wrap".into());
                    } else {
                        hot_fwd.extend(last_into(&b, &s, w));
                        hot_back.push((b.txs.len(), s.clone(), None));
                        let amount = b.amount(&mut rng, &s, w, assets.unit(w));
                        b.tx(
                            &mut rng,
                            &s,
                            &[
                                (s.clone(), wc.clone(), w.clone(), amount),
                                (wc, s.clone(), assets.native.clone(), amount),
                            ],
                            f,
                        );
                        motifs.push("unwrap".into());
                    }
                }
            }
            53..=66 => {
                // A deposit address: outsiders pay it, it sweeps to the collector.
                let dep = a(0x4000 + deposits);
                deposits += 1;
                let asset = if rng.chance(70) {
                    assets.tok.clone()
                } else {
                    x.clone()
                };
                let unit = assets.unit(&asset);
                if asset.contract.is_some() && rng.chance(70) {
                    let funder = if rng.chance(60) {
                        collector.clone()
                    } else {
                        rng.pick(&others)
                    };
                    let g = rng.range(1, 30) as u128 * assets.unit(&assets.native) / 100 + 1;
                    b.tx(
                        &mut rng,
                        &funder,
                        &[(funder.clone(), dep.clone(), assets.native.clone(), g)],
                        0,
                    );
                    motifs.push("gas_funding".into());
                }
                let rounds = rng.pick(&[1, 1, 2, 3, 3]);
                for round in 0..rounds {
                    let senders = rng.range(1, 3);
                    for i in 0..senders {
                        let from = if i == 0 && round == 0 {
                            s.clone()
                        } else {
                            rng.pick(&others)
                        };
                        let amount = b.amount(&mut rng, &from, &asset, unit);
                        if round == 0 {
                            hot_fwd.push((b.txs.len(), dep.clone(), asset.contract.clone()));
                        }
                        b.tx(
                            &mut rng,
                            &from,
                            &[(from.clone(), dep.clone(), asset.clone(), amount)],
                            0,
                        );
                    }
                    if rng.chance(40) {
                        b.new_block(&mut rng);
                    }
                    // Leave 0, exactly 1% of the payment, one unit more, or a part.
                    let kind = rng.below(7);
                    if kind == 2 || kind == 3 {
                        // A balance of 101 × k: a payment of 100 × k leaves exactly 1% of it.
                        let top = (101 - b.balance(&dep, &asset) % 101) % 101;
                        if top > 0 {
                            let from = rng.pick(&others);
                            b.tx(
                                &mut rng,
                                &from,
                                &[(from.clone(), dep.clone(), asset.clone(), top)],
                                0,
                            );
                        }
                    }
                    let bal = b.balance(&dep, &asset);
                    let p = match kind {
                        2 => {
                            motifs.push("sweep_boundary".into());
                            bal / 101 * 100
                        }
                        3 => {
                            motifs.push("sweep_over".into());
                            (bal / 101 * 100).saturating_sub(1)
                        }
                        4 => bal / 2,
                        _ => bal,
                    }
                    .max(1);
                    let to = if rng.chance(8) {
                        busy.clone()
                    } else {
                        collector.clone()
                    };
                    hot_back.push((b.txs.len(), to.clone(), asset.contract.clone()));
                    b.tx(&mut rng, &dep, &[(dep.clone(), to, asset.clone(), p)], 0);
                }
                motifs.push("deposit".into());
            }
            67..=73 => {
                // A contract wallet passes funds on.
                let amount = b.amount(&mut rng, &s, &x, ux);
                b.tx(
                    &mut rng,
                    &s,
                    &[(s.clone(), safe.clone(), x.clone(), amount)],
                    f,
                );
                if rng.chance(70) {
                    let on = (amount / rng.range(1, 3) as u128).max(1);
                    b.tx(
                        &mut rng,
                        &safe,
                        &[(safe.clone(), r.clone(), x.clone(), on)],
                        0,
                    );
                }
                motifs.push("safe".into());
            }
            74..=80 => {
                // A busy wallet.
                let amount = b.amount(&mut rng, &s, &x, ux);
                b.tx(
                    &mut rng,
                    &s,
                    &[(s.clone(), busy.clone(), x.clone(), amount)],
                    f,
                );
                if rng.chance(50) {
                    let on = (amount / 2).max(1);
                    b.tx(
                        &mut rng,
                        &busy,
                        &[(busy.clone(), r.clone(), x.clone(), on)],
                        0,
                    );
                }
                motifs.push("busy".into());
            }
            81..=86 => {
                // A contract that pays nothing back.
                let c = rng.pick(&dexes);
                let amount = b.amount(&mut rng, &s, &x, ux);
                b.tx(&mut rng, &s, &[(s.clone(), c, x.clone(), amount)], f);
                motifs.push("contract".into());
            }
            87..=89 => {
                // Fan out to many addresses (the check budget).
                let k = rng.range(18, 26);
                let bal = b.balance(&s, &x).max(k as u128);
                let each = (bal / k as u128).max(1);
                let moves: Vec<AMove> = (0..k)
                    .map(|i| (s.clone(), a(0x6000 + i), x.clone(), each))
                    .collect();
                b.tx(&mut rng, &s, &moves, f);
                motifs.push("fan".into());
            }
            90..=93 => {
                let amount = rng.range(1, 900) as u128;
                b.tx(
                    &mut rng,
                    &stranger,
                    &[(stranger.clone(), s.clone(), x, amount)],
                    0,
                );
                motifs.push("dust".into());
            }
            _ => {
                let amount = b.amount(&mut rng, &s, &x, ux);
                b.tx(
                    &mut rng,
                    &s,
                    &[(s.clone(), r.clone(), x.clone(), amount)],
                    f,
                );
                let back = (amount / rng.range(1, 3) as u128).max(1);
                b.tx(&mut rng, &r, &[(r.clone(), s.clone(), x, back)], 0);
                motifs.push("ping_pong".into());
            }
        }
    }
    // The seed.
    let direction = if rng.chance(50) {
        Direction::Forward
    } else {
        Direction::Backward
    };
    let candidates: Vec<(usize, Address, Option<Address>)> = b
        .txs
        .iter()
        .enumerate()
        .flat_map(|(i, t)| {
            t.transfers
                .iter()
                .filter(|x| x.from != x.to && x.amount.raw > 0)
                .map(move |x| (i, x.to.clone(), x.asset.contract.clone()))
        })
        .collect();
    let half = candidates.len() / 2;
    let hot = match direction {
        Direction::Forward => &hot_fwd,
        Direction::Backward => &hot_back,
    };
    let pool_of = match direction {
        _ if !hot.is_empty() && rng.chance(60) => &hot[..],
        Direction::Forward if rng.chance(70) => &candidates[..half.max(1)],
        Direction::Backward if rng.chance(70) => &candidates[half..],
        _ => &candidates[..],
    };
    let (si, to, token) = rng.pick(pool_of);
    let seed_tx = b.txs[si].clone();
    let seed = AccountSeed {
        tx_hash: seed_tx.hash.clone(),
        to: to.clone(),
        token: token.clone(),
        more: Vec::new(),
    };
    let rule = rng.pick(&[
        AllocationRule::ProRata,
        AllocationRule::Fifo,
        AllocationRule::Lifo,
        AllocationRule::Libr,
        AllocationRule::Poison,
    ]);
    let seed_sum: u128 = seed_tx
        .transfers
        .iter()
        .filter(|x| x.to == to && x.from != to && x.asset.contract == token)
        .map(|x| x.amount.raw)
        .sum();
    let min_amount = match rng.below(10) {
        0..=5 => None,
        6 | 7 => Some((seed_sum / rng.range(3, 200) as u128).max(1)),
        _ => Some(1),
    };
    let blocks: Vec<u64> = b
        .txs
        .iter()
        .filter_map(|t| t.block.as_ref().map(|x| x.height))
        .filter(|&h| h >= seed_tx.block.as_ref().unwrap().height)
        .collect();
    let as_of_height = if rng.chance(30) {
        Some(rng.pick(&blocks))
    } else {
        None
    };
    let config = AccountTraceConfig {
        direction,
        max_hops: rng.pick(&[1, 2, 3, 3, 4, 5]),
        max_addresses: rng.range(1, 10) as u32,
        max_history: if rng.chance(10) {
            rng.range(3, 12) as u32
        } else {
            rng.range(20, 80) as u32
        },
        min_amount,
        rule,
        check_addresses: rng.chance(97),
        stop_confidence: rng.pick(&[
            ct_core::Confidence::Low,
            ct_core::Confidence::Medium,
            ct_core::Confidence::Medium,
            ct_core::Confidence::High,
            ct_core::Confidence::Certain,
        ]),
        seed_share: None,
        mixed_in: None,
        as_of_height,
        ..AccountTraceConfig::default()
    };
    let failing = if rng.chance(3) {
        vec![rng.pick(&parts)]
    } else {
        Vec::new()
    };
    let rename = rng.chance(20).then(|| {
        motifs.push("renamed".into());
        (
            assets.oth.contract.clone().expect("a token"),
            "OTHER".to_string(),
            6,
        )
    });
    // Labels on (rules 19 to 22), from an RNG of their own so the graphs stay as they were.
    let mut lrng = Rng::new(n ^ (0x5eed << 40));
    let mut config = config;
    let labels = lrng.chance(45).then(|| {
        motifs.push("labels".into());
        if lrng.chance(15) {
            config.check_addresses = false;
        }
        let mut cands: Vec<Address> = parts.clone();
        cands.extend(externals.iter().cloned());
        cands.extend([
            pool.clone(),
            safe.clone(),
            collector.clone(),
            busy.clone(),
            stranger.clone(),
            faucet.clone(),
            seed.to.clone(),
        ]);
        let mut m = BTreeMap::new();
        for c in cands {
            if lrng.chance(35) {
                let cat = random_category(&mut lrng);
                m.insert(c.clone(), random_label(&mut lrng, &c, cat));
            }
        }
        for d in &dexes {
            if lrng.chance(60) {
                let cat = if lrng.chance(70) {
                    EntityCategory::Dex
                } else if lrng.chance(50) {
                    EntityCategory::Defi
                } else {
                    random_category(&mut lrng)
                };
                m.insert(d.clone(), random_label(&mut lrng, d, cat));
            }
        }
        m
    });
    motifs.sort();
    motifs.dedup();
    Case {
        name: format!(
            "checked #{n} ({:?} {:?} {:?}; {})",
            chain,
            direction,
            rule,
            motifs.join(",")
        ),
        chain,
        txs: b.txs,
        seed,
        config,
        failing,
        page: rng.range(2, 9) as usize,
        strip_positions: false,
        ordinals: false,
        ghost: None,
        facts,
        rename,
        token_positions_stripped: chain == Chain::Ethereum,
        multi: true,
        labels,
        unlisted: false,
    }
}

/// The wrapped coin of a chain, by its real contract (§4.5 rule 16a step 1).
fn wrapped_coin(chain: Chain) -> Asset {
    let (c, symbol, decimals) = match chain {
        Chain::Tron => ("TNUC9Qb1rRpS5CbWLmNMxXBjyFoydXjWFR", "WTRX", 6),
        Chain::Arbitrum => ("0x82af49447d8a07e3bd95bd0d56f35241523fbab1", "WETH", 18),
        Chain::Optimism | Chain::Base => ("0x4200000000000000000000000000000000000006", "WETH", 18),
        _ => ("0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2", "WETH", 18),
    };
    real_token(chain, c, symbol, decimals)
}

/// The dollar tokens of a chain, by their real contracts and decimals (rule 16a step 1).
fn dollar_tokens(chain: Chain) -> Vec<Asset> {
    let list: &[(&str, &str, u8)] = match chain {
        Chain::Tron => &[("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "USDT", 6)],
        Chain::Arbitrum => &[
            ("0xfd086bc7cd5c481dcc9c85ebe478a1c0b69fcbb9", "USDT", 6),
            ("0xaf88d065e77c8cc2239327c5edb3a432268e5831", "USDC", 6),
            ("0xff970a61a04b1ca14834a43f5de4533ebddb5cc8", "USDC.e", 6),
            ("0xda10009cbd5d07dd0cecc66161fc93d7c9000da1", "DAI", 18),
        ],
        Chain::Optimism => &[
            ("0x94b008aa00579c1307b0ef2c499ad98a8ce58e58", "USDT", 6),
            ("0x0b2c639c533813f4aa9d7837caf62653d097ff85", "USDC", 6),
            ("0x7f5c764cbc14f9669b88837ca1490cca17c31607", "USDC.e", 6),
            ("0xda10009cbd5d07dd0cecc66161fc93d7c9000da1", "DAI", 18),
        ],
        Chain::Base => &[
            ("0x833589fcd6edb6e08f4c7c32d4f71b54bda02913", "USDC", 6),
            ("0xd9aaec86b65d86f6a7b5b1b0c42ffa531710b6ca", "USDbC", 6),
            ("0x50c5725949a6f0c72e6c4a641f24049a917db0cb", "DAI", 18),
        ],
        _ => &[
            ("0xdac17f958d2ee523a2206206994597c13d831ec7", "USDT", 6),
            ("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", "USDC", 6),
            ("0x6b175474e89094c44da98b954eedeac495271d0f", "DAI", 18),
        ],
    };
    list.iter()
        .map(|(c, s, d)| real_token(chain, c, s, *d))
        .collect()
}

fn real_token(chain: Chain, contract: &str, symbol: &str, decimals: u8) -> Asset {
    let c = Address::parse(chain, contract).expect("a real contract");
    Asset::token(chain, c, symbol, decimals)
}

/// Tokens rule 16a does not list: two of 6 and 18 decimals, one without decimals, one that
/// calls itself USDT and one at the address another chain's dollar token has.
fn unlisted_tokens(chain: Chain) -> Vec<Asset> {
    let mut v = vec![
        Asset::token(chain, address(chain, 0xC0FFEE), "TOK", 6),
        Asset::token(chain, address(chain, 0xBEEF), "OTH", 18),
        Asset::token(chain, address(chain, 0xCAFE), "NFTY", 0),
        Asset::token(chain, address(chain, 0xFADE), "USDT", 6),
    ];
    let foreign = match chain {
        Chain::Tron => None,
        Chain::Base => Some(dollar_tokens(Chain::Arbitrum).remove(1)),
        _ => Some(dollar_tokens(Chain::Base).remove(0)),
    };
    v.extend(foreign.map(|f| real_token(chain, f.contract.expect("a token").as_str(), "USDX", 6)));
    v
}

/// Whether two assets are of one kind that rule 16a prices beside each other.
fn same_priced_kind(chain: Chain, a: &Asset, b: &Asset) -> bool {
    let coin = |x: &Asset| x.contract.is_none() || x.contract == wrapped_coin(chain).contract;
    let dollar = |x: &Asset| {
        dollar_tokens(chain)
            .iter()
            .any(|d| d.contract == x.contract)
    };
    (coin(a) && coin(b)) || (dollar(a) && dollar(b))
}

/// Swap graph number `n` (deterministic; rule 16a): people who are funded in a few assets, swap
/// at a contract with one to three assets given and one to four transfers back, and pay on, on
/// every account chain with its real contracts. Amounts are ordinary ones, specks, the line
/// itself and just beside it, and, where something of the kind given comes back, less than was
/// given, exactly as much and more.
pub fn generate_swap(n: u64) -> Case {
    let mut rng = Rng::new(n + 29 + (1 << 48));
    let chain = rng.pick(&[
        Chain::Ethereum,
        Chain::Ethereum,
        Chain::Tron,
        Chain::Arbitrum,
        Chain::Optimism,
        Chain::Base,
    ]);
    let a = |x: u64| address(chain, x);
    let coins = [Asset::native(chain), wrapped_coin(chain)];
    let dollars = dollar_tokens(chain);
    let tokens = unlisted_tokens(chain);
    let people: Vec<Address> = (0..3).map(|i| a(0x100 + i)).collect();
    let (f0, dex1, dex2, pool) = (a(0xF0), a(DEX1), a(DEX2), a(POOL));
    let mut b = Multi::new(chain, 700 + rng.below(20));
    let mut fwd: Vec<(String, Address, Option<Address>)> = Vec::new();
    let mut back: Vec<(String, Address, Option<Address>)> = Vec::new();
    let any = |rng: &mut Rng| match rng.below(10) {
        0..=2 => rng.pick(&coins),
        3..=5 => rng.pick(&dollars),
        _ => rng.pick(&tokens),
    };
    let whole = |x: &Asset| 10u128.pow(x.decimals.into());
    for _ in 0..rng.range(1, 3) {
        let s = rng.pick(&people);
        // What is given, the first asset paid for by the money traced (forward).
        let x = any(&mut rng);
        let mut given: Vec<(Asset, u128)> = vec![(
            x.clone(),
            rng.range(1, 5_000) as u128 * whole(&x) / rng.pick(&[1, 7, 10]) + 1,
        )];
        // Another asset back: of the kind given in about a third.
        let got: Vec<Asset> = (0..rng.pick(&[1, 2, 2, 3, 3, 4]))
            .map(|_| {
                if rng.chance(35) {
                    let mut same: Vec<Asset> = coins.iter().chain(&dollars).cloned().collect();
                    same.retain(|y| y.contract != x.contract && same_priced_kind(chain, &x, y));
                    if !same.is_empty() {
                        return rng.pick(&same);
                    }
                }
                any(&mut rng)
            })
            .collect();
        let odd = |rng: &mut Rng, y: &Asset| -> u128 {
            let line = whole(y) / 1_000_000;
            match rng.below(8) {
                0 => line,
                1 => line.saturating_sub(1),
                2 => line * rng.range(2, 9) as u128,
                3 => line / rng.range(2, 1_000) as u128,
                _ => rng.range(1, 9_000) as u128 * whole(y) / rng.pick(&[1, 3, 10]) + 1,
            }
            .max(1)
        };
        if rng.chance(45) {
            for _ in 0..rng.range(1, 2) {
                let y = if rng.chance(25) {
                    x.clone()
                } else {
                    any(&mut rng)
                };
                let v = odd(&mut rng, &y);
                given.push((y, v));
            }
        }
        let mut returned: Vec<(Asset, u128)> = Vec::new();
        for y in got {
            // Beside what was given, in the decimals of what came back.
            let v = if same_priced_kind(chain, &x, &y) && rng.chance(70) {
                let as_much = if y.decimals >= x.decimals {
                    given[0].1 * 10u128.pow((y.decimals - x.decimals).into())
                } else {
                    given[0].1 / 10u128.pow((x.decimals - y.decimals).into())
                };
                match rng.below(5) {
                    0 => as_much,
                    1 => as_much + rng.range(1, 1_000) as u128,
                    2 => as_much.saturating_sub(1),
                    _ => as_much / 1_000 * rng.range(1, 999) as u128,
                }
                .max(1)
            } else {
                odd(&mut rng, &y)
            };
            returned.push((y, v));
        }
        // Funding: the money traced, other funds beside it, and what else is given.
        for (i, (y, v)) in given.iter().enumerate() {
            let from = if i == 0 && rng.chance(20) {
                rng.pick(&people)
            } else {
                f0.clone()
            };
            if from == s || rng.chance(10) {
                continue;
            }
            let pay = match rng.below(4) {
                0 => (v / 2).max(1),
                1 => v + v / 3,
                _ => *v,
            };
            let h = b.tx(
                &mut rng,
                &from,
                &[(from.clone(), s.clone(), y.clone(), pay)],
                0,
            );
            if i == 0 || rng.chance(30) {
                fwd.push((h, s.clone(), y.contract.clone()));
            }
            if rng.chance(25) {
                let more = (v / 5).max(1);
                b.tx(
                    &mut rng,
                    &f0,
                    &[(f0.clone(), s.clone(), y.clone(), more)],
                    0,
                );
            }
            b.new_block(&mut rng);
        }
        let c = rng.pick(&[dex1.clone(), dex2.clone()]);
        let mut moves: Vec<AMove> = given
            .into_iter()
            .map(|(y, v)| {
                let to = if y.contract != x.contract && rng.chance(20) {
                    pool.clone()
                } else {
                    c.clone()
                };
                (s.clone(), to, y, v)
            })
            .collect();
        for (y, v) in &returned {
            let from = if rng.chance(25) {
                pool.clone()
            } else {
                c.clone()
            };
            moves.push((from, s.clone(), y.clone(), *v));
        }
        let h = b.tx(&mut rng, &s, &moves, 0);
        back.extend(
            returned
                .iter()
                .map(|(y, _)| (h.clone(), s.clone(), y.contract.clone())),
        );
        b.new_block(&mut rng);
        // Paid on.
        for (y, _) in &returned {
            let to = rng.pick(&people);
            let bal = b.balance(&s, y);
            if to == s || bal == 0 || rng.chance(50) {
                continue;
            }
            let v = (bal / rng.pick(&[1, 1, 2, 3])).max(1);
            let h = b.tx(&mut rng, &s, &[(s.clone(), to.clone(), y.clone(), v)], 0);
            back.push((h, to, y.contract.clone()));
            b.new_block(&mut rng);
        }
    }
    let direction = if fwd.is_empty() || rng.chance(50) {
        Direction::Backward
    } else {
        Direction::Forward
    };
    let (seed, to, token) = rng.pick(match direction {
        Direction::Forward => &fwd,
        Direction::Backward => &back,
    });
    let rule = rng.pick(&[
        AllocationRule::ProRata,
        AllocationRule::ProRata,
        AllocationRule::Fifo,
        AllocationRule::Lifo,
        AllocationRule::Libr,
        AllocationRule::Poison,
    ]);
    let max_hops = rng.range(2, 5) as u32;
    let config = AccountTraceConfig {
        min_amount: rng.chance(75).then_some(1),
        ..checked_config(direction, rule, max_hops)
    };
    let mut facts = dex_facts(chain, Some("SwapRouter"));
    for c in [dex2, pool] {
        facts.insert(
            c,
            FactPatch {
                contract: true,
                ..Default::default()
            },
        );
    }
    let mut case = checked_fixed("", b, seed, to, token, config, facts);
    case.name = format!("swap #{n} ({chain:?} {direction:?} {rule:?})");
    if rng.chance(8) {
        // A dollar token whose lookups give other decimals than its histories.
        let d = rng.pick(&dollars);
        case.rename = d.contract.map(|c| (c, "USD".to_string(), 8));
    }
    case
}

/// Rule 16a, both directions on every chain: S gives 100 TOK and gets 1 unit of each listed
/// dollar token but the first, 5 of the first, 2 of the wrapped coin, 3 of the coin and 7 OTH
/// (three kinds; each contract of the list decides an amount and the number of the note), or
/// gives those for 100 TOK.
fn swap_every_contract_case(chain: Chain, direction: Direction) -> Case {
    let mut rng = Rng::new(1_600);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, dex) = (a(0xF), a(0x5), a(DEX1));
    let unlisted = unlisted_tokens(chain);
    let (tok, oth) = (unlisted[0].clone(), unlisted[1].clone());
    let one = |x: &Asset| 10u128.pow(x.decimals.into());
    let mut many: Vec<(Asset, u128)> = Vec::new();
    for (i, d) in dollar_tokens(chain).into_iter().enumerate() {
        let v = one(&d) * if i == 0 { 5 } else { 1 };
        many.push((d, v));
    }
    for (x, k) in [
        (wrapped_coin(chain), 2),
        (Asset::native(chain), 3),
        (oth, 7),
    ] {
        let v = one(&x) * k;
        many.push((x, v));
    }
    let hundred = 100 * one(&tok);
    let forward = direction == Direction::Forward;
    let seed = b.tx(
        &mut rng,
        &f,
        &[(f.clone(), s.clone(), tok.clone(), hundred)],
        0,
    );
    b.block += 1;
    let (out, into) = if forward {
        (dex.clone(), s.clone())
    } else {
        (s.clone(), dex.clone())
    };
    let mut moves = vec![(into.clone(), out.clone(), tok.clone(), hundred)];
    moves.extend(
        many.into_iter()
            .map(|(x, v)| (out.clone(), into.clone(), x, v)),
    );
    let swap = b.tx(&mut rng, &s, &moves, 0);
    checked_fixed(
        &format!("rule 16a, every listed contract ({chain:?} {direction:?})"),
        b,
        if forward { seed } else { swap },
        s,
        tok.contract.clone(),
        checked_config(direction, AllocationRule::ProRata, 3),
        dex_facts(chain, Some("Router")),
    )
}

/// Rule 16a's ends: S gives 100 TOK for the assets given.
fn swap_shares_case(name: &str, back: &[(Asset, u128)]) -> Case {
    let chain = Chain::Ethereum;
    let mut rng = Rng::new(1_601);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, dex) = (a(0xF), a(0x5), a(DEX1));
    let tok = unlisted_tokens(chain).remove(0);
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), tok.clone(), 100)], 0);
    b.block += 1;
    let mut moves = vec![(s.clone(), dex.clone(), tok.clone(), 100)];
    moves.extend(
        back.iter()
            .map(|(x, v)| (dex.clone(), s.clone(), x.clone(), *v)),
    );
    b.tx(&mut rng, &s, &moves, 0);
    checked_fixed(
        &format!("rule 16a, {name}"),
        b,
        seed,
        s,
        tok.contract.clone(),
        checked_config(Direction::Forward, AllocationRule::ProRata, 3),
        dex_facts(chain, Some("Router")),
    )
}

/// The fixed cases of rule 16a, and rule 3's that swaps reach.
fn swap_share_cases() -> Vec<Case> {
    let mut v = vec![swap_round_budget_case()];
    for chain in [
        Chain::Ethereum,
        Chain::Tron,
        Chain::Arbitrum,
        Chain::Optimism,
        Chain::Base,
    ] {
        for direction in [Direction::Forward, Direction::Backward] {
            v.push(swap_every_contract_case(chain, direction));
        }
    }
    let chain = Chain::Ethereum;
    let t = unlisted_tokens(chain);
    let d = dollar_tokens(chain);
    let odd = |n: u64, decimals: u8| {
        Asset::token(
            chain,
            address(chain, 0xDEC0 + n),
            &format!("D{decimals}"),
            decimals,
        )
    };
    // Every kind a speck: none is left out.
    v.push(swap_shares_case(
        "every kind a speck",
        &[(t[1].clone(), 5), (d[2].clone(), 7)],
    ));
    // Worths that stop at 2^128 − 1: two amounts of a 6-decimal dollar.
    v.push(swap_shares_case(
        "worths past the most an amount holds",
        &[
            (d[0].clone(), u128::MAX / 3),
            (d[1].clone(), u128::MAX / 5),
            (t[1].clone(), u128::MAX / 7),
        ],
    ));
    // A token of 38 decimals (the last whole unit an amount holds), at the line and below it.
    for (what, less) in [("at the line", 0), ("below the line", 1)] {
        v.push(swap_shares_case(
            &format!("38 decimals, {what}"),
            &[
                (odd(0, 38), 10u128.pow(32) - less),
                (t[3].clone(), 1_000_000),
            ],
        ));
    }
    // 40 decimals: a whole unit stops at 2^128 − 1, as the product does (DISAGREEMENTS.md, D8).
    // Below the stop a speck; where the product stops too, none.
    v.push(swap_shares_case(
        "40 decimals, a product that stops",
        &[(odd(1, 40), 10u128.pow(35)), (t[3].clone(), 1_000_000)],
    ));
    v.push(swap_shares_case(
        "40 decimals",
        &[(odd(1, 40), 10u128.pow(30)), (t[3].clone(), 1_000_000)],
    ));
    // More than 18 decimals in a dollar's kind cannot be had from the list; the same token
    // twice, unequal, with a remainder.
    v.push(swap_shares_case(
        "one token three times",
        &[
            (t[1].clone(), 3 * 10u128.pow(18)),
            (t[1].clone(), 10u128.pow(18)),
            (t[1].clone(), 3 * 10u128.pow(18)),
        ],
    ));
    v
}

/// Rule 3, a swap key that had ended taken after the last work step (D7): in one transaction A
/// pays C TRX and TOK and C pays A TRX and TOK back; backward the money goes round between A's
/// and C's keys in both assets until the 16 work steps are taken.
fn swap_round_budget_case() -> Case {
    let chain = Chain::Tron;
    let mut rng = Rng::new(1_602);
    let mut b = Multi::new(chain, 710);
    let (aa, c) = (address(chain, 0xA), address(chain, DEX1));
    let trx = Asset::native(chain);
    let tok = unlisted_tokens(chain).remove(0);
    let seed = b.tx(
        &mut rng,
        &aa,
        &[
            (aa.clone(), c.clone(), trx.clone(), 1),
            (c.clone(), aa.clone(), trx, 3_277_000_001),
            (aa.clone(), c.clone(), tok.clone(), 1_484_000_001),
            (c, aa.clone(), tok.clone(), 6_238_000_001),
        ],
        0,
    );
    let mut config = checked_config(Direction::Backward, AllocationRule::Libr, 2);
    config.max_addresses = 2;
    checked_fixed(
        "rule 3, an ended swap key past the budget",
        b,
        seed,
        aa,
        tok.contract.clone(),
        config,
        dex_facts(chain, Some("Router")),
    )
}

/// Rule 19: every category, from the packs' list.
fn random_category(rng: &mut Rng) -> EntityCategory {
    use EntityCategory::*;
    rng.pick(&[
        Exchange,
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
        Forfeiture,
        UnknownService,
    ])
}

/// A label of the given category: weak or strong, with or without an entity, a date, a url
/// and a note (a sanctioned person's in several spellings).
pub fn random_label(rng: &mut Rng, a: &Address, category: EntityCategory) -> Label {
    let confidence = rng.pick(&[
        Confidence::Low,
        Confidence::Medium,
        Confidence::High,
        Confidence::High,
        Confidence::Certain,
    ]);
    let entity = if rng.chance(20) {
        String::new()
    } else {
        rng.pick(&["Alpha", "Beta Exchange", "Gamma", "Delta Bridge"])
            .to_string()
    };
    let note = if category == EntityCategory::Sanctioned {
        rng.pick(&[
            None,
            Some("Individual"),
            Some(" Individual ; born 1970"),
            Some("Entity"),
            Some("program SDGT; Individual"),
            Some("Individuals"),
        ])
        .map(String::from)
    } else {
        rng.chance(20).then(|| "hot wallet".to_string())
    };
    Label {
        address: a.clone(),
        entity,
        category,
        claim: Claim::Attribution {
            source: rng.pick(&["pack-a", "ofac-sdn", "user"]).to_string(),
            confidence,
            as_of: rng.chance(50).then(|| "2026-01-31".to_string()),
            url: rng
                .chance(50)
                .then(|| "https://example.org/labels".to_string()),
        },
        note,
    }
}

/// A fixed checked case from a built graph of several assets.
fn checked_fixed(
    name: &str,
    b: Multi,
    seed_tx: String,
    to: Address,
    token: Option<Address>,
    config: AccountTraceConfig,
    facts: BTreeMap<Address, FactPatch>,
) -> Case {
    let chain = b.chain;
    Case {
        name: format!("fixed checked: {name}"),
        chain,
        txs: b.txs,
        seed: AccountSeed {
            tx_hash: seed_tx,
            to,
            token,
            more: Vec::new(),
        },
        config,
        failing: Vec::new(),
        page: 10,
        strip_positions: false,
        ordinals: false,
        ghost: None,
        facts,
        rename: None,
        token_positions_stripped: chain == Chain::Ethereum,
        multi: true,
        labels: None,
        unlisted: false,
    }
}

fn checked_config(direction: Direction, rule: AllocationRule, max_hops: u32) -> AccountTraceConfig {
    AccountTraceConfig {
        direction,
        max_hops,
        max_addresses: 8,
        max_history: 50,
        min_amount: Some(1),
        rule,
        check_addresses: true,
        ..AccountTraceConfig::default()
    }
}

fn dex_facts(chain: Chain, name: Option<&str>) -> BTreeMap<Address, FactPatch> {
    let mut f = BTreeMap::new();
    f.insert(
        address(chain, DEX1),
        FactPatch {
            contract: true,
            name: name.map(String::from),
            ..Default::default()
        },
    );
    f
}

/// The fixed cases with address checks on, each making a rarely reached rule of 13 to 18
/// decisive.
pub fn checked_fixed_cases() -> Vec<Case> {
    let mut v = vec![
        swap_raised_case(),
        swap_back_raised_case(),
        deposit_case(DepositKind::Boundary),
        deposit_case(DepositKind::Over),
        deposit_case(DepositKind::GasFromCollector),
        deposit_case(DepositKind::GasFromOther),
        deposit_case(DepositKind::ThreeSweepsOneSender),
        deposit_case(DepositKind::CollectorBelowService),
        deposit_case(DepositKind::GasAfterAsOf),
        deposit_case(DepositKind::LabelledLower),
        deposit_case(DepositKind::TwoLabelled),
        deposit_case(DepositKind::TwoServices),
        deposit_case(DepositKind::Moved),
        deposit_case(DepositKind::MovedInterleaved),
        deposit_case(DepositKind::MovedUntied),
        deposit_case(DepositKind::FeePayerHint),
        reserve_case(ReserveKind::Kept),
        reserve_case(ReserveKind::OneOver),
        reserve_case(ReserveKind::RoundPayment),
        reserve_case(ReserveKind::NoLabel),
        reserve_case(ReserveKind::ManySweeps),
        reserve_case(ReserveKind::TwoCollectors),
        bridge_join_case(),
        unlisted_budget_case(99),
        unlisted_budget_case(100),
        unlisted_hop_limit_case(2),
        unlisted_hop_limit_case(3),
        unlisted_backward_case(AllocationRule::ProRata, Some(1)),
        unlisted_backward_case(AllocationRule::Fifo, Some(1)),
        unlisted_backward_case(AllocationRule::ProRata, Some(3_000_000_000_000_000_000)),
        unlisted_hop_limit_contract_case(),
        unlisted_merge_case(),
        generate_rollup(6367),
        generate_rollup(7640),
        swap_small_case(),
        check_budget_case(),
        renamed_swap_case(),
        spam_case(),
        spam_poison_case(),
    ];
    v.extend(swap_share_cases());
    v
}

/// Rule 16, a swap made again by a later replay (`swap.raised`; mutation "a swap counted at
/// every raised increase"): S pays A 60 and B 40, B pays A 40, A swaps 100 TOK at the DEX for
/// 50 OTH. A's first step carries S's 60 into the swap; once B's payment is traced, A's second
/// step raises the same payment's increase by 40: new flows and shares, joined to the traced
/// inflow of A's OTH key made before, and `swaps` stays 1.
fn swap_raised_case() -> Case {
    let chain = Chain::Ethereum;
    let assets = Assets::new(chain);
    let mut rng = Rng::new(31);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, aa, bb, dex) = (a(0xF), a(0x5), a(0xA), a(0xB), a(DEX1));
    let tok = assets.tok.clone();
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), tok.clone(), 100)], 0);
    for (from, to, amount) in [(&s, &aa, 60), (&s, &bb, 40), (&bb, &aa, 40)] {
        b.block += 1;
        b.tx(
            &mut rng,
            from,
            &[(from.clone(), to.clone(), tok.clone(), amount)],
            0,
        );
    }
    b.block += 1;
    b.tx(
        &mut rng,
        &aa,
        &[
            (aa.clone(), dex.clone(), tok.clone(), 100),
            (dex.clone(), aa.clone(), assets.oth.clone(), 50),
        ],
        0,
    );
    checked_fixed(
        "rule 16, a swap raised by a later replay",
        b,
        seed,
        s,
        tok.contract.clone(),
        checked_config(Direction::Forward, AllocationRule::ProRata, 5),
        dex_facts(chain, Some("Pair")),
    )
}

/// Rule 17, a swap key's traced outflow raised at a later step (`swap.backward_raised`): A got
/// 100 TOK from the DEX for 50 OTH, then paid W 30 and X 70; the seed transaction pays X 70
/// from A and 30 from W. A's first step traces 70 back into the DEX's payment (a swap key,
/// traced back through A's OTH); W's step reaches A again by A's payment to W, and A's second
/// step raises the DEX's payment to 100: the DEX's next step tests it again for the increase.
fn swap_back_raised_case() -> Case {
    let chain = Chain::Ethereum;
    let assets = Assets::new(chain);
    let mut rng = Rng::new(32);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, aa, w, x, dex) = (a(0xF), a(0xA), a(0x3), a(0x10), a(DEX1));
    let tok = assets.tok.clone();
    b.tx(
        &mut rng,
        &f,
        &[(f.clone(), aa.clone(), assets.oth.clone(), 80)],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &aa,
        &[
            (aa.clone(), dex.clone(), assets.oth.clone(), 50),
            (dex.clone(), aa.clone(), tok.clone(), 100),
        ],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &aa,
        &[(aa.clone(), w.clone(), tok.clone(), 30)],
        0,
    );
    b.block += 1;
    let seed = b.tx(
        &mut rng,
        &aa,
        &[
            (aa.clone(), x.clone(), tok.clone(), 70),
            (w.clone(), x.clone(), tok.clone(), 30),
        ],
        0,
    );
    checked_fixed(
        "rule 17, a swap key's traced outflow raised later",
        b,
        seed,
        x,
        tok.contract.clone(),
        checked_config(Direction::Backward, AllocationRule::Fifo, 5),
        dex_facts(chain, None),
    )
}

#[derive(Debug, Clone, Copy)]
pub enum DepositKind {
    /// Rule 21: the collector's label stops (an exchange, Medium) and gas came from it (High):
    /// the lower, Medium, with the label's title and evidence (mutation "a labelled deposit
    /// address keeps rule 15's confidence").
    LabelledLower,
    /// A sweep that leaves exactly 1% of the payment: still a sweep (mutation "a leftover of
    /// exactly 1% is not a sweep").
    Boundary,
    /// One unit more: not a sweep.
    Over,
    /// The collector paid the first ether: High (mutation "gas funding from the collector
    /// keeps the confidence").
    GasFromCollector,
    /// Another address paid it: Medium, the funder named.
    GasFromOther,
    /// Three sweeps, one outside sender and the collector paying in too: Medium (mutation "the
    /// collecting wallet counted as an outside sender": two outside senders, High).
    ThreeSweepsOneSender,
    /// The collector's activity 999: not a service wallet.
    CollectorBelowService,
    /// The collector paid the first ether after the as-of block: no gas funding (mutation "gas
    /// funding after the as-of block counts").
    GasAfterAsOf,
    /// Rule 15 step 1b: a second sweep to C2, both labelled one exchange: a deposit address.
    TwoLabelled,
    /// C2 labelled another exchange: not one (mutation "collectors of two services taken as
    /// one").
    TwoServices,
    /// Two later sweeps to the unlabelled busy U, the exchange's gas wallet G paying the fee:
    /// a deposit address, High by its counts, at most Medium (mutation "an unlabelled collector
    /// keeps High").
    Moved,
    /// U paid between two payments to C: not one (mutation "an unlabelled collector paid
    /// between the labelled ones").
    MovedInterleaved,
    /// As `Moved`, G unlabelled: not one (mutation "an unlabelled collector without the
    /// service paying the fee").
    MovedUntied,
    /// Rule 15 step 5b: one unlabelled collector, the fee paid by G labelled an exchange: the
    /// hint in the evidence, not the name (mutation "the fee payer's label names the deposit
    /// address").
    FeePayerHint,
}

/// Rule 15 at one deposit address D (token), sweeping to the collector C.
fn deposit_case(kind: DepositKind) -> Case {
    let chain = Chain::Ethereum;
    let assets = Assets::new(chain);
    let mut rng = Rng::new(40 + kind as u64);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, g, s, d, c) = (a(0xF), a(0x6), a(0x5), a(0x4000), a(COLLECTOR));
    let tok = assets.tok.clone();
    let (c2, u, g2, g3) = (a(0x4100), a(0x4200), a(0x7), a(0x8));
    let funder = match kind {
        DepositKind::GasFromCollector | DepositKind::LabelledLower => Some(c.clone()),
        DepositKind::GasFromOther
        | DepositKind::Moved
        | DepositKind::MovedInterleaved
        | DepositKind::MovedUntied
        | DepositKind::FeePayerHint => Some(g.clone()),
        _ => None,
    };
    if let Some(x) = &funder {
        b.tx(
            &mut rng,
            x,
            &[(x.clone(), d.clone(), assets.native.clone(), 7_000_000)],
            0,
        );
        b.block += 1;
    }
    let seed = b.tx(
        &mut rng,
        &f,
        &[(f.clone(), s.clone(), tok.clone(), 10_100)],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &s,
        &[(s.clone(), d.clone(), tok.clone(), 10_100)],
        0,
    );
    b.block += 1;
    let p = match kind {
        DepositKind::Boundary => 10_000,
        DepositKind::Over => 9_999,
        _ => 10_100,
    };
    b.tx(&mut rng, &d, &[(d.clone(), c.clone(), tok.clone(), p)], 0);
    let as_of = b.block;
    if let DepositKind::GasAfterAsOf = kind {
        b.block += 1;
        b.tx(
            &mut rng,
            &c,
            &[(c.clone(), d.clone(), assets.native.clone(), 7_000_000)],
            0,
        );
    }
    if let DepositKind::ThreeSweepsOneSender = kind {
        for (from, amount) in [(&s, 500), (&c, 300)] {
            b.block += 1;
            b.tx(
                &mut rng,
                from,
                &[(from.clone(), d.clone(), tok.clone(), amount)],
                0,
            );
            b.block += 1;
            b.tx(
                &mut rng,
                &d,
                &[(d.clone(), c.clone(), tok.clone(), amount)],
                0,
            );
        }
    }
    // Rule 15 step 1b: later customers' deposits swept to other collectors.
    let later: Vec<(&Address, u128, &Address)> = match kind {
        DepositKind::TwoLabelled | DepositKind::TwoServices => vec![(&g2, 500, &c2)],
        DepositKind::Moved | DepositKind::MovedUntied => vec![(&g2, 500, &u), (&g3, 400, &u)],
        DepositKind::MovedInterleaved => vec![(&g2, 500, &u), (&g3, 400, &c)],
        _ => Vec::new(),
    };
    for (from, amount, to) in later {
        b.block += 1;
        b.tx(
            &mut rng,
            from,
            &[(from.clone(), d.clone(), tok.clone(), amount)],
            0,
        );
        b.block += 1;
        b.tx(
            &mut rng,
            &d,
            &[(d.clone(), to.clone(), tok.clone(), amount)],
            0,
        );
    }
    let mut facts = BTreeMap::new();
    facts.insert(
        c.clone(),
        FactPatch {
            extra_txs: match kind {
                DepositKind::CollectorBelowService => 999 - 3,
                _ => 5_000,
            },
            ..Default::default()
        },
    );
    facts.insert(
        u.clone(),
        FactPatch {
            extra_txs: 5_000,
            ..Default::default()
        },
    );
    let mut case = checked_fixed(
        &format!("rule 15, a deposit address: {kind:?}"),
        b,
        seed,
        s,
        tok.contract.clone(),
        AccountTraceConfig {
            as_of_height: matches!(kind, DepositKind::GasAfterAsOf).then_some(as_of),
            ..checked_config(Direction::Forward, AllocationRule::ProRata, 4)
        },
        facts,
    );
    let beta = |x: &Address| {
        (
            x.clone(),
            fixed_label(
                x,
                "Beta Exchange",
                EntityCategory::Exchange,
                Confidence::High,
            ),
        )
    };
    match kind {
        DepositKind::LabelledLower => {
            case.labels = Some(BTreeMap::from([(
                c.clone(),
                fixed_label(
                    &c,
                    "Beta Exchange",
                    EntityCategory::Exchange,
                    Confidence::Medium,
                ),
            )]));
        }
        DepositKind::TwoLabelled => case.labels = Some(BTreeMap::from([beta(&c), beta(&c2)])),
        DepositKind::TwoServices => {
            case.labels = Some(BTreeMap::from([
                beta(&c),
                (
                    c2.clone(),
                    fixed_label(
                        &c2,
                        "Gamma Exchange",
                        EntityCategory::Exchange,
                        Confidence::High,
                    ),
                ),
            ]))
        }
        DepositKind::Moved | DepositKind::MovedInterleaved => {
            case.labels = Some(BTreeMap::from([beta(&c), beta(&g)]))
        }
        DepositKind::MovedUntied => case.labels = Some(BTreeMap::from([beta(&c)])),
        DepositKind::FeePayerHint => case.labels = Some(BTreeMap::from([beta(&g)])),
        _ => {}
    }
    case
}

#[derive(Debug, Clone, Copy)]
pub enum ReserveKind {
    /// One sweep of ether that leaves 0.002 to the wei before its fee: a deposit address
    /// (mutation "a reserve looked at after the payment's fee").
    Kept,
    /// One wei more left: not one (mutation "any small leftover is a reserve").
    OneOver,
    /// 0.06 in, 0.05 out: round sums leave a round one, so nothing is shown (mutation "round
    /// payments alone show a reserve").
    RoundPayment,
    /// As `Kept`, the collector busy without a label: not one (mutation "a reserve at a
    /// collector without a label").
    NoLabel,
    /// Three such sweeps from three senders: Medium (mutation "a reading with a reserve keeps
    /// High").
    ManySweeps,
    /// The second sweep to another wallet with the same label (step 1b).
    TwoCollectors,
}

/// Rule 15 step 3a: an ether deposit address D whose sweeps to C keep a reserve.
fn reserve_case(kind: ReserveKind) -> Case {
    const MILLI: u128 = 1_000_000_000_000_000;
    let chain = Chain::Ethereum;
    let native = Assets::new(chain).native;
    let mut rng = Rng::new(80 + kind as u64);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, d, c, c2) = (a(0xF), a(0x5), a(0x4000), a(COLLECTOR), a(0x4100));
    let paid_in = match kind {
        ReserveKind::RoundPayment => 60 * MILLI,
        _ => 54_222_084_953_828_976,
    };
    let left = match kind {
        ReserveKind::OneOver => 2 * MILLI + 1,
        ReserveKind::RoundPayment => 10 * MILLI,
        _ => 2 * MILLI,
    };
    let fee = 35_327_853_855;
    let seed = b.tx(
        &mut rng,
        &f,
        &[(f.clone(), s.clone(), native.clone(), paid_in)],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &s,
        &[(s.clone(), d.clone(), native.clone(), paid_in)],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &d,
        &[(d.clone(), c.clone(), native.clone(), paid_in - left)],
        fee,
    );
    let later: Vec<(Address, &Address)> = match kind {
        ReserveKind::ManySweeps => vec![(a(0x7), &c), (a(0x8), &c)],
        ReserveKind::TwoCollectors => vec![(a(0x7), &c2)],
        _ => Vec::new(),
    };
    for (from, to) in later {
        b.block += 1;
        b.tx(
            &mut rng,
            &from,
            &[(from.clone(), d.clone(), native.clone(), 70 * MILLI + 1)],
            0,
        );
        b.block += 1;
        b.tx(
            &mut rng,
            &d,
            &[(d.clone(), to.clone(), native.clone(), 70 * MILLI + 1 - fee)],
            fee,
        );
    }
    let busy = FactPatch {
        extra_txs: 5_000,
        ..Default::default()
    };
    let mut case = checked_fixed(
        &format!("rule 15 step 3a, a reserve: {kind:?}"),
        b,
        seed,
        s,
        None,
        checked_config(Direction::Forward, AllocationRule::ProRata, 4),
        BTreeMap::from([(c.clone(), busy)]),
    );
    let beta = |x: &Address| {
        let kind = EntityCategory::Exchange;
        (
            x.clone(),
            fixed_label(x, "Beta Exchange", kind, Confidence::High),
        )
    };
    case.labels = Some(match kind {
        ReserveKind::NoLabel => BTreeMap::new(),
        _ => BTreeMap::from([beta(&c), beta(&c2)]),
    });
    case
}

/// A label for a fixed case (pack `pack-a`, dated, with a url).
fn fixed_label(a: &Address, entity: &str, category: EntityCategory, c: Confidence) -> Label {
    Label {
        address: a.clone(),
        entity: entity.into(),
        category,
        claim: Claim::Attribution {
            source: "pack-a".into(),
            confidence: c,
            as_of: Some("2026-01-31".into()),
            url: Some("https://example.org/labels".into()),
        },
        note: None,
    }
}

/// Rule 16: a payment into a swap below the minimum branch stays a small branch to the
/// contract (no swap, nothing read).
fn swap_small_case() -> Case {
    let chain = Chain::Tron;
    let assets = Assets::new(chain);
    let mut rng = Rng::new(51);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, dex, z) = (a(0xF), a(0x5), a(DEX1), a(0x2A));
    let tok = assets.tok.clone();
    let seed = b.tx(
        &mut rng,
        &f,
        &[(f.clone(), s.clone(), tok.clone(), 1_000)],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &s,
        &[
            (s.clone(), dex.clone(), tok.clone(), 5),
            (dex.clone(), s.clone(), assets.native.clone(), 3),
        ],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &s,
        &[
            (s.clone(), dex.clone(), tok.clone(), 900),
            (dex.clone(), s.clone(), assets.native.clone(), 450),
        ],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &s,
        &[(s.clone(), z.clone(), assets.native.clone(), 400)],
        0,
    );
    let cfg = AccountTraceConfig {
        min_amount: Some(10),
        ..checked_config(Direction::Forward, AllocationRule::Fifo, 4)
    };
    checked_fixed(
        "rule 16, a small payment into a swap",
        b,
        seed,
        s,
        tok.contract.clone(),
        cfg,
        dex_facts(chain, Some("Router")),
    )
}

/// Rule 13, the check budget (20 reads with `max-addresses` 2) running out: S pays 24
/// addresses; those read after the budget have no facts, so the busy one among the last is not
/// a busy wallet (mutation "check budget off by one").
fn check_budget_case() -> Case {
    let chain = Chain::Ethereum;
    let assets = Assets::new(chain);
    let mut rng = Rng::new(52);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s) = (a(0xF), a(0x5));
    let tok = assets.tok.clone();
    let seed = b.tx(
        &mut rng,
        &f,
        &[(f.clone(), s.clone(), tok.clone(), 2_400)],
        0,
    );
    b.block += 1;
    let moves: Vec<AMove> = (0..24)
        .map(|i| (s.clone(), a(0x6000 + i), tok.clone(), 100))
        .collect();
    b.tx(&mut rng, &s, &moves, 0);
    let mut facts = BTreeMap::new();
    for i in [18, 19, 20, 21] {
        facts.insert(
            a(0x6000 + i),
            FactPatch {
                extra_txs: 2_000,
                ..Default::default()
            },
        );
    }
    let cfg = AccountTraceConfig {
        max_addresses: 2,
        ..checked_config(Direction::Forward, AllocationRule::ProRata, 3)
    };
    checked_fixed(
        "rule 13, the check budget runs out",
        b,
        seed,
        s,
        tok.contract.clone(),
        cfg,
        facts,
    )
}

/// Terms, "same asset" (D4's smallest case): the lookups name OTH "OTHER" (6 decimals), the
/// histories "OTH" (18). S swaps TOK for OTH at the DEX and pays B in OTH; B's key is reached
/// by a transfer of S's OTH history.
fn renamed_swap_case() -> Case {
    let chain = Chain::Ethereum;
    let assets = Assets::new(chain);
    let mut rng = Rng::new(53);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, bb, dex) = (a(0xF), a(0x5), a(0xB), a(DEX1));
    let tok = assets.tok.clone();
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), tok.clone(), 100)], 0);
    b.block += 1;
    b.tx(
        &mut rng,
        &s,
        &[
            (s.clone(), dex.clone(), tok.clone(), 100),
            (dex.clone(), s.clone(), assets.oth.clone(), 1_000),
        ],
        0,
    );
    b.block += 1;
    b.tx(
        &mut rng,
        &s,
        &[(s.clone(), bb.clone(), assets.oth.clone(), 600)],
        0,
    );
    let mut c = checked_fixed(
        "Terms, an asset named otherwise in lookups (D4)",
        b,
        seed,
        s,
        tok.contract.clone(),
        checked_config(Direction::Forward, AllocationRule::ProRata, 4),
        dex_facts(chain, Some("Pair")),
    );
    c.rename = Some((
        assets.oth.contract.clone().expect("a token"),
        "OTHER".into(),
        6,
    ));
    c
}

/// §5.1 saturating sums and rule 15's balance past 2^128 − 1 (a spam token): X gets 2^127 + 10
/// traced and 2^127 from G, so its balance and the replay's held total pass 2^128 − 1; it pays
/// the busy collector C 2^127 (no deposit address: the sweep test's balance would pass the
/// limit) and 3 more (Split over a stopped total).
fn spam_case() -> Case {
    let chain = Chain::Ethereum;
    let mut rng = Rng::new(54);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, x, g, c) = (a(0xF), a(0x5), a(0x10), a(0x6), a(COLLECTOR));
    let spam = Asset::token(chain, a(0x5BA4), "SPAM", 18);
    let half: u128 = 1 << 127;
    let seed = b.tx(
        &mut rng,
        &f,
        &[(f.clone(), s.clone(), spam.clone(), half + 10)],
        0,
    );
    for (from, to, amount) in [
        (&s, &x, half + 10),
        (&g, &x, half),
        (&x, &c, half),
        (&x, &c, 3),
    ] {
        b.block += 1;
        b.tx(
            &mut rng,
            from,
            &[(from.clone(), to.clone(), spam.clone(), amount)],
            0,
        );
    }
    let mut facts = BTreeMap::new();
    facts.insert(
        c,
        FactPatch {
            extra_txs: 5_000,
            ..Default::default()
        },
    );
    checked_fixed(
        "§5.1 and rule 15, sums past 2^128 − 1",
        b,
        seed,
        s,
        spam.contract.clone(),
        checked_config(Direction::Forward, AllocationRule::ProRata, 4),
        facts,
    )
}

/// §5.1, Split's parts cut after a stopped total (mutation "parts not cut after a stopped
/// total"), Poison: X1 and X2 each absorb 2^128 − 101 other funds into a traced inflow of 10
/// and pay Y all of it; Y's two traced holdings add up past 2^128 − 1, so its payment of 1,000
/// to Z is split over a stopped total: 999 and 999 rounded down, the second cut to 1.
fn spam_poison_case() -> Case {
    let chain = Chain::Tron;
    let mut rng = Rng::new(55);
    let mut b = Multi::new(chain, 100);
    let a = |n| address(chain, n);
    let (f, s, x1, x2, g1, g2, y, z) = (
        a(0xF),
        a(0x5),
        a(0x11),
        a(0x12),
        a(0x6),
        a(0x7),
        a(0x20),
        a(0x2A),
    );
    let spam = Asset::token(chain, a(0x5BA4), "SPAM", 18);
    let big = u128::MAX - 100;
    let seed = b.tx(&mut rng, &f, &[(f.clone(), s.clone(), spam.clone(), 20)], 0);
    for (from, to, amount) in [
        (&g1, &x1, big),
        (&g2, &x2, big),
        (&s, &x1, 10),
        (&s, &x2, 10),
        (&x1, &y, big + 10),
        (&x2, &y, big + 10),
        (&y, &z, 1_000),
    ] {
        b.block += 1;
        b.tx(
            &mut rng,
            from,
            &[(from.clone(), to.clone(), spam.clone(), amount)],
            0,
        );
    }
    checked_fixed(
        "§5.1, Split's parts cut after a stopped total",
        b,
        seed,
        s,
        spam.contract.clone(),
        checked_config(Direction::Forward, AllocationRule::Poison, 5),
        BTreeMap::new(),
    )
}

// ---------------------------------------------------------------------------------------------
// Bridge graphs (§4.5 rules 19 to 25): labels on, forward, transfers into a labelled bridge
// with the records its contracts made.
// ---------------------------------------------------------------------------------------------

const BR1: u64 = 0xB1D6E1;
const BR2: u64 = 0xB1D6E2;
const BR3: u64 = 0xB1D6E3;
const OTHER_BR: u64 = 0xB1D6E9;

/// A bridge record (the fields rule 24 reads; the rest empty).
#[allow(clippy::too_many_arguments)]
pub fn record(
    protocol: BridgeProtocol,
    contract: &Address,
    relay: Option<Address>,
    depositor: Option<Address>,
    recipient: &str,
    token: Option<Address>,
    amount: u128,
    fee: DepositFee,
    index: u32,
) -> BridgeDeposit {
    BridgeDeposit {
        index,
        protocol,
        contract: contract.clone(),
        relay,
        depositor,
        recipient: recipient.into(),
        token,
        remote_token: None,
        amount,
        fee,
        arrival: None,
        withdrawal: None,
        to_chain: None,
        swap: None,
        cctp: None,
        wormhole: None,
    }
}

/// Arbitrum's alias (+0x1111000000000000000000000000000000001111 modulo 2^160), for records.
fn alias_of(a: &Address) -> Option<Address> {
    let h = a.as_str().strip_prefix("0x")?;
    let hi = u128::from_str_radix(&h[..8], 16).ok()?;
    let lo = u128::from_str_radix(&h[8..], 16).ok()?;
    let (lo2, carry) = lo.overflowing_add(0x0000000000000000000000001111);
    let hi2 = (hi + 0x11110000 + carry as u128) & 0xffff_ffff;
    Address::parse(a.chain(), &format!("0x{hi2:08x}{lo2:032x}")).ok()
}

/// One deposit transaction's moves into the bridge and its records.
#[allow(clippy::too_many_arguments)]
fn deposit_tx(
    rng: &mut Rng,
    b: &mut Multi,
    payer: &Address,
    x: &Asset,
    k: u128,
    labels: &BTreeMap<Address, Label>,
    other_asset: &Asset,
    motifs: &mut Vec<String>,
) {
    let chain = b.chain;
    let a = |n| address(chain, n);
    let (br1, br2, br3, other) = (a(BR1), a(BR2), a(BR3), a(OTHER_BR));
    let g = a(0x6666);
    let _ = labels;
    let token = x.contract.clone();
    let protocol = rng.pick(&[
        BridgeProtocol::OpStack,
        BridgeProtocol::Arbitrum,
        BridgeProtocol::Scroll,
        BridgeProtocol::Linea,
        BridgeProtocol::Hop,
        BridgeProtocol::Synapse,
    ]);
    let recip = |rng: &mut Rng| format!("0x{:040x}", 0xACE0 + rng.below(2));
    let mut moves: Vec<AMove> = vec![(payer.clone(), br1.clone(), x.clone(), k)];
    let mut recs: Vec<BridgeDeposit> = Vec::new();
    let ether_eth = token.is_none() && chain == Chain::Ethereum;
    let kind = if ether_eth && rng.chance(35) {
        14 + rng.below(2)
    } else {
        rng.below(14)
    };
    let weth9 = Address::parse(chain, "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2").ok();
    let weth_asset = weth9.clone().map(|w| Asset::token(chain, w, "WETH", 18));
    let named_fee = |rng: &mut Rng| -> (u128, DepositFee) {
        match rng.below(6) {
            0 if k > 10 => {
                let f = rng.range(1, 9) as u128;
                (
                    k - f,
                    DepositFee {
                        stated: Some(f),
                        ..Default::default()
                    },
                )
            }
            1 if k > 10 => (
                k - rng.range(0, 9) as u128,
                DepositFee {
                    unstated: true,
                    ..Default::default()
                },
            ),
            _ => (k, DepositFee::default()),
        }
    };
    let depositor = |rng: &mut Rng| -> Option<Address> {
        match rng.below(10) {
            0 => alias_of(payer).or_else(|| Some(payer.clone())),
            1 => Some(g.clone()),
            _ => Some(payer.clone()),
        }
    };
    let relay = |rng: &mut Rng| match rng.below(8) {
        0 => Some(br3.clone()),
        1 => Some(other.clone()),
        _ => None,
    };
    match kind {
        // Named records: one (for one transfer or two), identical twins, or two that differ.
        0..=5 => {
            motifs.push("named".into());
            let (amount, fee) = named_fee(rng);
            let mut r = record(
                protocol,
                &br1,
                relay(rng),
                depositor(rng),
                &recip(rng),
                token.clone(),
                amount,
                fee,
                rng.below(5) as u32,
            );
            if rng.chance(30) {
                r.arrival = Some(ArrivalRef {
                    chain: Chain::Optimism,
                    tx_hash: format!("0x{:064x}", rng.next()),
                });
            } else if rng.chance(15) {
                r.withdrawal = Some(WithdrawalRef {
                    chain: Chain::Ethereum,
                    contract: "0x00000000000000000000000000000000000000aa".into(),
                    id: format!("{}", rng.below(1000)),
                    message: None,
                });
            }
            if kind == 3 && r.index % 2 == 0 {
                // Two transfers of the sender and one record.
                moves.push((payer.clone(), br1.clone(), x.clone(), k));
            }
            recs.push(r.clone());
            if kind >= 4 {
                let mut r2 = r.clone();
                r2.index += 1 + rng.below(3) as u32;
                if r2.arrival.is_some() {
                    r2.arrival = Some(ArrivalRef {
                        chain: Chain::Optimism,
                        tx_hash: format!("0x{:064x}", rng.next()),
                    });
                }
                if kind == 5 {
                    motifs.push("differ".into());
                    r2.recipient = format!("0x{:040x}", 0xBEE0 + rng.below(2));
                } else {
                    motifs.push("identical".into());
                }
                recs.push(r2);
                if rng.chance(30) {
                    // A second transfer of the sender into the bridge.
                    moves.push((payer.clone(), br1.clone(), x.clone(), k));
                }
            }
        }
        // Records that do not name the depositor (Hop): paired by amount.
        6..=8 => {
            motifs.push("unnamed".into());
            let unstated = rng.chance(15);
            let n_rec = if rng.chance(75) { 1 } else { 2 };
            for i in 0..n_rec {
                recs.push(record(
                    BridgeProtocol::Hop,
                    &br1,
                    None,
                    None,
                    &recip(rng),
                    token.clone(),
                    k,
                    DepositFee {
                        unstated,
                        ..Default::default()
                    },
                    i,
                ));
            }
            if rng.chance(40) {
                moves.push((g.clone(), br1.clone(), x.clone(), k));
            }
            if rng.chance(15) {
                recs.push(record(
                    BridgeProtocol::Hop,
                    &br1,
                    None,
                    Some(g.clone()),
                    &recip(rng),
                    token.clone(),
                    k,
                    DepositFee::default(),
                    9,
                ));
            }
            pass_on_variant(rng, &mut moves, payer, &br1, &br2, x, k, motifs);
        }
        // Wormhole's records that name their caller (tokens only: ether is rule 24d).
        9 | 10 if token.is_some() => {
            motifs.push("wormhole".into());
            let mut r = record(
                BridgeProtocol::Wormhole,
                &br1,
                Some(br3.clone()),
                Some(payer.clone()),
                &format!("0x{:064x}", 0xACE0 + rng.below(2)),
                token.clone(),
                k,
                DepositFee::default(),
                3,
            );
            if rng.chance(15) {
                r.fee.unstated = true;
            }
            if rng.chance(20) {
                // A transfer into the bridge without a record of its own.
                moves.push((g.clone(), br1.clone(), x.clone(), k));
            }
            r.wormhole = Some(WormholeMessage {
                sequence: rng.below(100),
                amount: k,
                fee: 0,
                decimals: x.decimals,
                origin: None,
                payload: None,
                message_fee: None,
            });
            recs.push(r.clone());
            if rng.chance(30) {
                let mut r2 = r.clone();
                r2.index = 7;
                if let Some(w) = &mut r2.wormhole {
                    w.sequence += 1;
                }
                if rng.chance(50) {
                    r2.depositor = Some(g.clone());
                    moves.push((g.clone(), br1.clone(), x.clone(), k));
                } else {
                    moves.push((payer.clone(), br1.clone(), x.clone(), k));
                }
                recs.push(r2);
            }
            if rng.chance(15) {
                recs.push(record(
                    BridgeProtocol::Wormhole,
                    &br1,
                    Some(br3.clone()),
                    None,
                    "0x01",
                    token.clone(),
                    k,
                    DepositFee::default(),
                    8,
                ));
            }
            pass_on_variant(rng, &mut moves, payer, &br1, &br2, x, k, motifs);
        }
        // A record of another asset (a swap first), another bridge's, none, or not read.
        11 => {
            motifs.push("other_asset".into());
            recs.push(record(
                protocol,
                &br1,
                None,
                Some(payer.clone()),
                &recip(rng),
                other_asset.contract.clone(),
                k,
                DepositFee::default(),
                1,
            ));
        }
        // Rule 24c: ether paid for records of WETH.
        14 => {
            motifs.push("weth_paid".into());
            let (w, wa) = (weth9.clone().unwrap(), weth_asset.clone().unwrap());
            let v = rng.below(8);
            if v != 0 {
                moves.push((br1.clone(), w.clone(), x.clone(), k));
            } else {
                motifs.push("weth_unpaid".into());
            }
            moves.push((w.clone(), br1.clone(), wa.clone(), k));
            let mut r = record(
                BridgeProtocol::Synapse,
                &br1,
                None,
                None,
                &recip(rng),
                Some(w.clone()),
                k,
                DepositFee::default(),
                4,
            );
            match v {
                1 => moves.push((payer.clone(), br1.clone(), x.clone(), k)),
                2 => r.fee.unstated = true,
                3 => recs.push(record(
                    BridgeProtocol::Synapse,
                    &br1,
                    None,
                    None,
                    &recip(rng),
                    None,
                    1,
                    DepositFee::default(),
                    5,
                )),
                4 => moves.push((g.clone(), br1.clone(), wa.clone(), k)),
                5 => {
                    let mut r2 = r.clone();
                    r2.depositor = Some(payer.clone());
                    r2.index = 6;
                    recs.push(r2);
                }
                _ => {}
            }
            recs.push(r);
        }
        // Rule 24d: ether into Wormhole's token bridge.
        15 => {
            motifs.push("wormhole_ether".into());
            let (w, wa) = (weth9.clone().unwrap(), weth_asset.clone().unwrap());
            let unit: u128 = 10_000_000_000;
            let fee: u128 = if rng.chance(50) { 0 } else { 1_000_000 };
            let t = if rng.chance(8) {
                motifs.push("wh_other_contract".into());
                br2.clone()
            } else {
                br1.clone()
            };
            moves.clear();
            let k = k.max(fee + 3 * unit);
            moves.push((payer.clone(), br1.clone(), x.clone(), k));
            let nn = k - fee;
            let r = nn % unit;
            let wv = nn - r;
            let v = rng.below(10);
            if r > 0 {
                moves.push((br1.clone(), payer.clone(), x.clone(), r));
            }
            let to_w = if v == 0 { wv - unit } else { wv };
            moves.push((br1.clone(), w.clone(), x.clone(), to_w));
            if fee > 0 {
                moves.push((br1.clone(), br3.clone(), x.clone(), fee));
            }
            let credit = if v == 1 { wv + 1 } else { wv };
            moves.push((w.clone(), br1.clone(), wa.clone(), credit));
            let mut rec = record(
                BridgeProtocol::Wormhole,
                &t,
                Some(br3.clone()),
                if rng.chance(30) {
                    None
                } else {
                    Some(payer.clone())
                },
                &format!("0x{:064x}", 0xACE0 + rng.below(2)),
                Some(w.clone()),
                wv,
                DepositFee::default(),
                3,
            );
            rec.wormhole = Some(WormholeMessage {
                sequence: rng.below(100),
                amount: wv / unit,
                fee: 0,
                decimals: 8,
                origin: None,
                payload: None,
                message_fee: if v == 2 { None } else { Some(fee) },
            });
            if v == 3 {
                let mut r2 = rec.clone();
                r2.contract = br2.clone();
                r2.index = 9;
                recs.push(r2);
            }
            if v == 4 {
                moves.push((g.clone(), br1.clone(), wa.clone(), wv));
            }
            if v == 5 {
                moves.push((br2.clone(), br1.clone(), x.clone(), k));
            }
            recs.insert(0, rec);
        }
        12 => {
            motifs.push("other_bridge".into());
            recs.push(record(
                protocol,
                &other,
                None,
                Some(payer.clone()),
                &recip(rng),
                token.clone(),
                k,
                DepositFee::default(),
                1,
            ));
        }
        _ => {
            motifs.push("no_records".into());
        }
    }
    b.tx(rng, payer, &moves, 0);
    let t = b.txs.last_mut().expect("the deposit");
    t.bridge_deposits = match kind {
        13 if rng.chance(50) => None,
        _ => Some(recs),
    };
}

/// Rule 24e: how the bridge's contracts pass the asset on.
#[allow(clippy::too_many_arguments)]
fn pass_on_variant(
    rng: &mut Rng,
    moves: &mut Vec<AMove>,
    payer: &Address,
    br1: &Address,
    br2: &Address,
    x: &Asset,
    k: u128,
    motifs: &mut Vec<String>,
) {
    match rng.below(10) {
        // Paid to another contract of the bridge, which passes it on.
        0 => {
            motifs.push("pass_via".into());
            moves.push((payer.clone(), br2.clone(), x.clone(), k));
            moves.push((br2.clone(), br1.clone(), x.clone(), k));
        }
        // The recording contract sends some on to another contract.
        1 => {
            motifs.push("pass_onward".into());
            moves.push((br1.clone(), br2.clone(), x.clone(), k.min(3)));
        }
        // Another contract sends what it never received.
        2 => {
            motifs.push("pass_balance".into());
            moves.push((br2.clone(), address(br2.chain(), 0x7777), x.clone(), 1));
        }
        // The recording contract receives more than its records took.
        4 => {
            motifs.push("pass_extra".into());
            moves.push((address(br1.chain(), 0x6666), br1.clone(), x.clone(), 1));
        }
        // Another contract keeps what it received.
        3 => {
            motifs.push("pass_kept".into());
            moves.push((payer.clone(), br2.clone(), x.clone(), 1));
        }
        _ => {}
    }
}

/// Rule 23: a flow that joins an exit already listed. U pays the bridge 100 once, while it
/// holds 50 traced and 50 that V later turns out to have paid back from traced funds: the
/// second step raises the same payment, and the exit's traced part grows to 100 (mutation "a
/// flow never joins a listed exit").
pub fn bridge_join_case() -> Case {
    let chain = Chain::Ethereum;
    let assets = Assets::new(chain);
    let mut rng = Rng::new(61);
    let a = |n| address(chain, n);
    let (f0, u, v, br1) = (a(0xF0), a(0x100), a(0x101), a(BR1));
    let tok = assets.tok.clone();
    let mut b = Multi::new(chain, 3_000);
    let seed = b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), u.clone(), tok.clone(), 100)],
        0,
    );
    b.new_block(&mut rng);
    b.tx(&mut rng, &u, &[(u.clone(), v.clone(), tok.clone(), 50)], 0);
    b.new_block(&mut rng);
    b.tx(&mut rng, &v, &[(v.clone(), u.clone(), tok.clone(), 50)], 0);
    b.new_block(&mut rng);
    b.tx(
        &mut rng,
        &u,
        &[(u.clone(), br1.clone(), tok.clone(), 100)],
        0,
    );
    let t = b.txs.last_mut().expect("the deposit");
    t.bridge_deposits = Some(vec![record(
        BridgeProtocol::OpStack,
        &br1,
        None,
        Some(u.clone()),
        "0x000000000000000000000000000000000000ace0",
        tok.contract.clone(),
        100,
        DepositFee::default(),
        2,
    )]);
    let mut case = checked_fixed(
        "rule 23, a flow joining an exit",
        b,
        seed,
        u,
        tok.contract.clone(),
        checked_config(Direction::Forward, AllocationRule::ProRata, 4),
        BTreeMap::new(),
    );
    case.labels = Some(BTreeMap::from([(
        br1.clone(),
        fixed_label(
            &br1,
            "Delta Bridge",
            EntityCategory::Bridge,
            Confidence::High,
        ),
    )]));
    case
}

/// A bridge graph: forward, labels on, seeds paying (or starting at) a labelled bridge.
pub fn generate_bridge(n: u64) -> Case {
    let mut rng = Rng::new(n + 11 + (1 << 45));
    let chain = if rng.chance(90) {
        Chain::Ethereum
    } else {
        Chain::Tron
    };
    let assets = Assets::new(chain);
    let a = |x: u64| address(chain, x);
    let x = if rng.chance(50) {
        assets.native.clone()
    } else {
        assets.tok.clone()
    };
    let unit = assets.unit(&x);
    let (br1, br2, br3, other) = (a(BR1), a(BR2), a(BR3), a(OTHER_BR));
    let (f0, u, v) = (a(0xF0), a(0x100), a(0x101));
    let mut motifs: Vec<String> = Vec::new();
    // The bridge's labels: mostly strong and named.
    let mut labels: BTreeMap<Address, Label> = BTreeMap::new();
    let bridge_conf = |rng: &mut Rng| {
        if rng.chance(85) {
            Confidence::High
        } else {
            rng.pick(&[Confidence::Low, Confidence::Medium, Confidence::Certain])
        }
    };
    let entity = if rng.chance(8) {
        motifs.push("no_entity".into());
        ""
    } else {
        "Delta Bridge"
    };
    for c in [&br1, &br2, &br3] {
        let conf = bridge_conf(&mut rng);
        let ent = if c != &br1 && rng.chance(5) {
            "Delta"
        } else {
            entity
        };
        labels.insert(c.clone(), fixed_label(c, ent, EntityCategory::Bridge, conf));
    }
    labels.insert(
        other.clone(),
        fixed_label(
            &other,
            "Other Bridge",
            EntityCategory::Bridge,
            Confidence::High,
        ),
    );
    if rng.chance(20) {
        let cat = random_category(&mut rng);
        labels.insert(v.clone(), random_label(&mut rng, &v, cat));
    }
    if chain == Chain::Ethereum && rng.chance(6) {
        // WETH labelled as one of the bridge's contracts (rules 24c and 24d: not paired).
        motifs.push("weth_of_bridge".into());
        let w = Address::parse(chain, "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2").unwrap();
        labels.insert(
            w.clone(),
            fixed_label(&w, entity, EntityCategory::Bridge, Confidence::High),
        );
    }
    let mut facts: BTreeMap<Address, FactPatch> = BTreeMap::new();
    for c in [&br1, &br2, &br3, &other] {
        facts.insert(
            c.clone(),
            FactPatch {
                contract: true,
                name: Some("Bridge".into()),
                ..Default::default()
            },
        );
    }
    let mut b = Multi::new(chain, 2_000 + rng.below(50));
    let start = rng.chance(15);
    let amount0 = rng.range(20, 90) as u128 * unit;
    let seed_tx;
    if start {
        motifs.push("start_at_bridge".into());
        if rng.chance(25) {
            // The seed's sender is one of the bridge's contracts.
            motifs.push("sender_of_bridge".into());
            labels.insert(
                f0.clone(),
                fixed_label(&f0, entity, EntityCategory::Bridge, Confidence::High),
            );
        }
        deposit_tx(
            &mut rng,
            &mut b,
            &f0,
            &x,
            amount0,
            &labels,
            &assets.oth,
            &mut motifs,
        );
        seed_tx = b.txs.last().unwrap().hash.clone();
    } else {
        seed_tx = b.tx(
            &mut rng,
            &f0,
            &[(f0.clone(), u.clone(), x.clone(), amount0)],
            0,
        );
        let mut payer = u.clone();
        if rng.chance(25) {
            motifs.push("via".into());
            b.new_block(&mut rng);
            let p = amount0 / 2 + rng.below(5) as u128;
            b.tx(&mut rng, &u, &[(u.clone(), v.clone(), x.clone(), p)], 0);
            payer = v.clone();
        }
        for _ in 0..rng.range(1, 3) {
            b.new_block(&mut rng);
            let bal = b.balance(&payer, &x).max(1);
            let k = (bal / rng.range(1, 3) as u128).max(1);
            deposit_tx(
                &mut rng,
                &mut b,
                &payer,
                &x,
                k,
                &labels,
                &assets.oth,
                &mut motifs,
            );
        }
    }
    let seed_to = if start { br1.clone() } else { u.clone() };
    let config = AccountTraceConfig {
        check_addresses: !start || rng.chance(85),
        stop_confidence: rng.pick(&[Confidence::Medium, Confidence::Medium, Confidence::High]),
        min_amount: rng.chance(70).then_some(1),
        max_hops: rng.range(2, 5) as u32,
        ..checked_config(
            Direction::Forward,
            rng.pick(&[
                AllocationRule::ProRata,
                AllocationRule::Fifo,
                AllocationRule::Lifo,
                AllocationRule::Libr,
                AllocationRule::Poison,
            ]),
            3,
        )
    };
    motifs.sort();
    motifs.dedup();
    let mut case = checked_fixed(
        &format!("bridge #{n} ({chain:?}; {})", motifs.join(",")),
        b,
        seed_tx,
        seed_to,
        x.contract.clone(),
        config,
        facts,
    );
    case.name = case.name.replace("fixed checked: ", "");
    case.labels = Some(labels);
    case
}

// ---------------------------------------------------------------------------------------------
// Rollup graphs (§4.5 rules 26 to 29): a source that lists no ether moved by contracts.
// ---------------------------------------------------------------------------------------------

/// A rollup graph: ether moved by contracts (internal transfers) left out of native histories
/// and listed as unlisted ether, placed by the address's balance; swaps paying ether back,
/// OP Stack deposits credited from the zero address, forward and backward.
pub fn generate_rollup(n: u64) -> Case {
    let mut rng = Rng::new(n + 13 + (1 << 47));
    let chain = rng.pick(&[Chain::Arbitrum, Chain::Optimism, Chain::Base]);
    let assets = Assets::new(chain);
    let (eth, tok) = (assets.native.clone(), assets.tok.clone());
    let a = |x: u64| address(chain, x);
    let z = zero(chain);
    let f0 = a(0xF0);
    let users: Vec<Address> = (0..rng.range(3, 5)).map(|i| a(0x100 + i)).collect();
    let (router, payer, vault) = (a(DEX1), a(0xC2), a(0xC3));
    let mut motifs: Vec<String> = Vec::new();
    let mut b = Multi::new(chain, 500 + rng.below(20));
    let unit: u128 = 1_000_000_000_000_000;
    let mut eth_seeds: Vec<(String, Address)> = Vec::new();
    let mut tok_seeds: Vec<(String, Address)> = Vec::new();
    let mut outs: Vec<(String, Address)> = Vec::new();
    // Funding: from f0, or on OP Mainnet and Base also deposits minted from the zero address.
    let deposits = chain != Chain::Arbitrum && rng.chance(50);
    for x in users.iter().chain([&router, &payer, &vault, &f0]) {
        let from = if deposits && rng.chance(50) {
            motifs.push("deposit_from_zero".into());
            z.clone()
        } else {
            f0.clone()
        };
        let amt = rng.range(50, 400) as u128 * unit + rng.below(1_000) as u128;
        let h = b.tx(
            &mut rng,
            &from,
            &[(from.clone(), x.clone(), eth.clone(), amt)],
            0,
        );
        if users.contains(x) {
            eth_seeds.push((h, x.clone()));
        }
        if x == &router || users.contains(x) {
            let t = rng.range(10, 90) as u128 * 1_000_000;
            let h = b.tx(&mut rng, &f0, &[(f0.clone(), x.clone(), tok.clone(), t)], 0);
            if users.contains(x) {
                tok_seeds.push((h, x.clone()));
            }
        }
        if rng.chance(30) {
            b.new_block(&mut rng);
        }
    }
    let fee = |rng: &mut Rng| -> u128 {
        if rng.chance(50) {
            0
        } else {
            rng.range(1, 50) as u128 * 1_000_000_000_000
        }
    };
    for _ in 0..rng.range(6, 16) {
        if rng.chance(70) {
            b.new_block(&mut rng);
        }
        let x = rng.pick(&users);
        let y = rng.pick(&users);
        let bal = b.balance(&x, &eth);
        match rng.below(10) {
            // A plain payment.
            0..=2 if bal > 4 * unit => {
                let amt = bal / rng.range(2, 6) as u128 + rng.below(1_009) as u128;
                let f = fee(&mut rng);
                let h = b.tx(&mut rng, &x, &[(x.clone(), y.clone(), eth.clone(), amt)], f);
                outs.push((h, y.clone()));
            }
            // Ether from a contract (internal: not listed at either side).
            3 | 4 => {
                motifs.push("internal_in".into());
                let cb = b.balance(&payer, &eth);
                let amt = (cb / rng.range(4, 12) as u128).max(1) + rng.below(977) as u128;
                b.tx(
                    &mut rng,
                    &x,
                    &[
                        (x.clone(), payer.clone(), eth.clone(), 1),
                        (payer.clone(), y.clone(), eth.clone(), amt),
                    ],
                    0,
                );
            }
            // A swap of the token for ether paid back by the router (internal).
            5 | 6 if b.balance(&x, &tok) > 10 => {
                motifs.push("swap_for_ether".into());
                let t = b.balance(&x, &tok) / rng.range(1, 3) as u128;
                let rb = b.balance(&router, &eth);
                let e = (rb / rng.range(4, 12) as u128).max(1);
                b.tx(
                    &mut rng,
                    &x,
                    &[
                        (x.clone(), router.clone(), tok.clone(), t),
                        (router.clone(), x.clone(), eth.clone(), e),
                    ],
                    0,
                );
            }
            // A payment and ether from a contract in the same block.
            7 if bal > 4 * unit => {
                motifs.push("same_block".into());
                let amt = bal / 3;
                let h = b.tx(&mut rng, &x, &[(x.clone(), y.clone(), eth.clone(), amt)], 0);
                outs.push((h, y.clone()));
                let cb = b.balance(&payer, &eth);
                b.tx(
                    &mut rng,
                    &y,
                    &[
                        (y.clone(), payer.clone(), eth.clone(), 1),
                        (payer.clone(), x.clone(), eth.clone(), (cb / 9).max(1)),
                    ],
                    0,
                );
            }
            // Ether leaving an address without a transaction of its own (it holds code the
            // facts do not show): an out piece.
            8 if rng.chance(40) && bal > 4 * unit => {
                motifs.push("internal_out".into());
                b.tx(
                    &mut rng,
                    &f0,
                    &[
                        (f0.clone(), payer.clone(), eth.clone(), 1),
                        (x.clone(), y.clone(), eth.clone(), bal / 5),
                    ],
                    0,
                );
            }
            // A payment to a contract that also receives ether from another contract (not
            // listed): rule 27 step 1.
            8 if rng.chance(50) && bal > 4 * unit => {
                motifs.push("contract_key".into());
                let amt = bal / rng.range(3, 7) as u128 + rng.below(997) as u128;
                let h = b.tx(
                    &mut rng,
                    &x,
                    &[(x.clone(), vault.clone(), eth.clone(), amt)],
                    0,
                );
                outs.push((h, vault.clone()));
                if rng.chance(70) {
                    let cb = b.balance(&payer, &eth);
                    b.tx(
                        &mut rng,
                        &y,
                        &[
                            (y.clone(), payer.clone(), eth.clone(), 1),
                            (payer.clone(), vault.clone(), eth.clone(), (cb / 7).max(1)),
                        ],
                        0,
                    );
                }
                if rng.chance(50) {
                    let vb = b.balance(&vault, &eth);
                    b.tx(
                        &mut rng,
                        &vault,
                        &[(vault.clone(), y.clone(), eth.clone(), vb / 2)],
                        0,
                    );
                }
            }
            // Two payments to one address in one transaction (backward: one piece's parts in
            // two traced outflows, merged).
            9 if rng.chance(50) && bal > 4 * unit => {
                motifs.push("two_payments".into());
                let a1 = bal / rng.range(3, 7) as u128 + rng.below(991) as u128;
                let a2 = bal / rng.range(5, 11) as u128 + rng.below(983) as u128;
                let h = b.tx(
                    &mut rng,
                    &x,
                    &[
                        (x.clone(), y.clone(), eth.clone(), a1),
                        (x.clone(), y.clone(), eth.clone(), a2),
                    ],
                    0,
                );
                outs.push((h, y.clone()));
            }
            // A token payment.
            _ if b.balance(&x, &tok) > 4 => {
                let t = b.balance(&x, &tok) / 2;
                let h = b.tx(&mut rng, &x, &[(x.clone(), y.clone(), tok.clone(), t)], 0);
                let _ = h;
            }
            _ => {}
        }
    }
    let forward = rng.chance(55);
    let (seed_tx, to, token) = if forward {
        if rng.chance(35) && !tok_seeds.is_empty() {
            let (h, t) = rng.pick(&tok_seeds);
            (h, t, tok.contract.clone())
        } else {
            let (h, t) = rng.pick(&eth_seeds);
            (h, t, None)
        }
    } else if !outs.is_empty() && rng.chance(85) {
        let (h, t) = rng.pick(&outs);
        (h, t, None)
    } else {
        let (h, t) = rng.pick(&eth_seeds);
        (h, t, None)
    };
    let blocks: Vec<u64> = b
        .txs
        .iter()
        .filter_map(|t| t.block.as_ref().map(|x| x.height))
        .collect();
    let seed_block = b
        .txs
        .iter()
        .find(|t| t.hash == seed_tx)
        .and_then(|t| t.block.as_ref().map(|x| x.height))
        .unwrap_or(0);
    let later: Vec<u64> = blocks
        .iter()
        .copied()
        .filter(|&h| h >= seed_block)
        .collect();
    let rule = rng.pick(&[
        AllocationRule::ProRata,
        AllocationRule::Fifo,
        AllocationRule::Lifo,
        AllocationRule::Libr,
        AllocationRule::Poison,
    ]);
    let config = AccountTraceConfig {
        direction: if forward {
            Direction::Forward
        } else {
            Direction::Backward
        },
        max_hops: rng.range(1, 5) as u32,
        max_addresses: rng.range(2, 9) as u32,
        max_history: rng.range(30, 120) as u32,
        min_amount: if rng.chance(60) { Some(1) } else { None },
        rule,
        check_addresses: rng.chance(50),
        as_of_height: rng.chance(25).then(|| rng.pick(&later)),
        ..AccountTraceConfig::default()
    };
    let mut facts = BTreeMap::new();
    for c in [&router, &payer, &vault] {
        facts.insert(
            c.clone(),
            FactPatch {
                contract: true,
                name: Some("Router".into()),
                ..Default::default()
            },
        );
    }
    motifs.sort();
    motifs.dedup();
    let mut case = checked_fixed(
        &format!(
            "rollup #{n} ({chain:?} {:?} {rule:?}; {})",
            config.direction,
            motifs.join(",")
        ),
        b,
        seed_tx,
        to,
        token,
        config,
        facts,
    );
    case.name = case.name.replace("fixed checked: ", "");
    case.token_positions_stripped = false;
    case.unlisted = true;
    case
}

/// Rule 28: placing by balance with `pairs` blocks in which U receives ether from a contract
/// (not listed), each followed by a block in which U pays out: placing splits down to each
/// block; with many pairs it needs more than 200 balance reads.
pub fn unlisted_budget_case(pairs: u64) -> Case {
    let chain = Chain::Arbitrum;
    let assets = Assets::new(chain);
    let eth = assets.native.clone();
    let mut rng = Rng::new(71 + pairs);
    let a = |n| address(chain, n);
    let (f0, u, c, y) = (a(0xF0), a(0x100), a(0xC2), a(0x200));
    let unit: u128 = 1_000_000_000_000_000;
    let mut b = Multi::new(chain, 1_000);
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), c.clone(), eth.clone(), 10_000 * unit)],
        0,
    );
    b.block += 1;
    let seed = b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), u.clone(), eth.clone(), 1_000 * unit)],
        0,
    );
    for _ in 0..pairs {
        b.block += 1;
        {
            b.tx(
                &mut rng,
                &y,
                &[
                    (y.clone(), c.clone(), eth.clone(), 1),
                    (c.clone(), u.clone(), eth.clone(), unit),
                ],
                0,
            );
            b.block += 1;
        }
        b.tx(
            &mut rng,
            &u,
            &[(u.clone(), y.clone(), eth.clone(), unit / 2)],
            0,
        );
    }
    let mut case = checked_fixed(
        "rule 28, placing by balance block by block",
        b,
        seed,
        u,
        None,
        AccountTraceConfig {
            max_history: 2_000,
            check_addresses: false,
            ..checked_config(Direction::Forward, AllocationRule::Fifo, 2)
        },
        BTreeMap::new(),
    );
    case.name = format!("{} ({pairs} pairs)", case.name);
    case.unlisted = true;
    case.token_positions_stripped = false;
    case
}

/// Rule 27: a key reached by the seed (below the hop limit) and by ether a swap paid back at the
/// hop limit, which its history does not list (the DEX pays it as a contract): the inflow at the
/// limit is other funds, so its ether is placed as other ether.
pub fn unlisted_hop_limit_case(max_hops: u32) -> Case {
    unlisted_swap_return(max_hops)
}

/// Rule 27 step 1: X, a Safe (a contract wallet: its pieces not placed), swaps the seed's TOK for
/// ether the DEX pays as a contract (not listed): that traced inflow explains X's piece.
pub fn unlisted_hop_limit_contract_case() -> Case {
    let chain = Chain::Base;
    let assets = Assets::new(chain);
    let (eth, tok) = (assets.native.clone(), assets.tok.clone());
    let mut rng = Rng::new(151);
    let a = |n| address(chain, n);
    let (f0, x, y, dex) = (a(0xF0), a(0x100), a(0x200), a(DEX1));
    let unit: u128 = 1_000_000_000_000_000_000;
    let mut b = Multi::new(chain, 6_000);
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), dex.clone(), eth.clone(), 50 * unit)],
        0,
    );
    b.block += 2;
    let seed = b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), x.clone(), tok.clone(), 400_000_000)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[
            (x.clone(), dex.clone(), tok.clone(), 400_000_000),
            (dex.clone(), x.clone(), eth.clone(), 3 * unit + 5),
        ],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[(x.clone(), y.clone(), eth.clone(), 2 * unit + 3)],
        0,
    );
    let mut facts = dex_facts(chain, Some("Router"));
    facts.insert(
        x.clone(),
        FactPatch {
            contract: true,
            name: Some("SafeProxy".into()),
            code_hash: Some(SAFE_PROXY_CODE_HASHES[0].to_string()),
            ..Default::default()
        },
    );
    let mut case = checked_fixed(
        "rule 27 step 1, a Safe's piece explained by a swap's return",
        b,
        seed,
        x,
        tok.contract.clone(),
        checked_config(Direction::Forward, AllocationRule::Fifo, 3),
        facts,
    );
    case.unlisted = true;
    case.token_positions_stripped = false;
    case
}

fn unlisted_swap_return(max_hops: u32) -> Case {
    let chain = Chain::Optimism;
    let assets = Assets::new(chain);
    let (eth, tok) = (assets.native.clone(), assets.tok.clone());
    let mut rng = Rng::new(97 + max_hops as u64);
    let a = |n| address(chain, n);
    let (f0, x, y, dex) = (a(0xF0), a(0x100), a(0x200), a(DEX1));
    let unit: u128 = 1_000_000_000_000_000_000;
    let mut b = Multi::new(chain, 3_000);
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), dex.clone(), eth.clone(), 50 * unit)],
        0,
    );
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), dex.clone(), tok.clone(), 5_000_000_000)],
        0,
    );
    b.block += 2;
    let seed = b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), x.clone(), eth.clone(), 10 * unit + 7)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[
            (x.clone(), dex.clone(), eth.clone(), 4 * unit),
            (dex.clone(), x.clone(), tok.clone(), 400_000_000),
        ],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[
            (x.clone(), dex.clone(), tok.clone(), 400_000_000),
            (dex.clone(), x.clone(), eth.clone(), 3 * unit + 5),
        ],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[(x.clone(), y.clone(), eth.clone(), 5 * unit)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[(x.clone(), y.clone(), eth.clone(), 2 * unit + 3)],
        0,
    );
    let mut case = checked_fixed(
        &format!("rule 27, a missing swap return at the hop limit ({max_hops} hops)"),
        b,
        seed,
        x,
        None,
        checked_config(Direction::Forward, AllocationRule::Lifo, max_hops),
        dex_facts(chain, Some("Router")),
    );
    case.unlisted = true;
    case.token_positions_stripped = false;
    case
}

/// Rule 29 backward: X got 4 ETH (listed) and as much from a contract (not listed), then paid Y
/// an odd amount; pro rata's remainder between the equal parts goes by source order (listed
/// transfers first).
pub fn unlisted_backward_case(rule: AllocationRule, min_amount: Option<u128>) -> Case {
    let chain = Chain::Base;
    let eth = Assets::new(chain).native.clone();
    let mut rng = Rng::new(113);
    let a = |n| address(chain, n);
    let (f0, x, y, c, q) = (a(0xF0), a(0x100), a(0x200), a(0xC2), a(0x300));
    let unit: u128 = 1_000_000_000_000_000_000;
    let mut b = Multi::new(chain, 4_000);
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), c.clone(), eth.clone(), 50 * unit)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), x.clone(), eth.clone(), 4 * unit + 1)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &q,
        &[
            (q.clone(), c.clone(), eth.clone(), 1),
            (c.clone(), x.clone(), eth.clone(), 4 * unit + 1),
        ],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[(x.clone(), q.clone(), eth.clone(), unit + 4)],
        0,
    );
    b.block += 2;
    let seed = b.tx(
        &mut rng,
        &x,
        &[(x.clone(), y.clone(), eth.clone(), 5 * unit + 3)],
        0,
    );
    let mut facts = BTreeMap::new();
    facts.insert(
        c.clone(),
        FactPatch {
            contract: true,
            ..Default::default()
        },
    );
    let mut case = checked_fixed(
        &format!("rule 29, backward unlisted sources ({rule:?}, minimum {min_amount:?})"),
        b,
        seed,
        y,
        None,
        AccountTraceConfig {
            min_amount,
            ..checked_config(Direction::Backward, rule, 3)
        },
        facts,
    );
    case.unlisted = true;
    case.token_positions_stripped = false;
    case
}

/// Rule 29 backward: one unlisted piece of X's in two traced outflows, the one with more hops
/// first (X paid W, which paid Z, then X paid Z; the seed is Z's payment): the lead joins them and
/// takes the fewer hops.
pub fn unlisted_merge_case() -> Case {
    let chain = Chain::Arbitrum;
    let eth = Assets::new(chain).native.clone();
    let mut rng = Rng::new(131);
    let a = |n| address(chain, n);
    let (f0, x, w, z, y, c, q) = (
        a(0xF0),
        a(0x100),
        a(0x200),
        a(0x300),
        a(0x400),
        a(0xC2),
        a(0x500),
    );
    let unit: u128 = 1_000_000_000_000_000_000;
    let mut b = Multi::new(chain, 5_000);
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), c.clone(), eth.clone(), 50 * unit)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &f0,
        &[(f0.clone(), x.clone(), eth.clone(), 4 * unit + 1)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &q,
        &[
            (q.clone(), c.clone(), eth.clone(), 1),
            (c.clone(), x.clone(), eth.clone(), 4 * unit + 3),
        ],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[(x.clone(), w.clone(), eth.clone(), 3 * unit + 7)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &w,
        &[(w.clone(), z.clone(), eth.clone(), 3 * unit + 7)],
        0,
    );
    b.block += 2;
    b.tx(
        &mut rng,
        &x,
        &[(x.clone(), z.clone(), eth.clone(), 2 * unit + 9)],
        0,
    );
    b.block += 2;
    let seed = b.tx(
        &mut rng,
        &z,
        &[(z.clone(), y.clone(), eth.clone(), 5 * unit + 16)],
        0,
    );
    let mut facts = BTreeMap::new();
    facts.insert(
        c,
        FactPatch {
            contract: true,
            ..Default::default()
        },
    );
    let mut case = checked_fixed(
        "rule 29, one unlisted piece's parts joined in one lead",
        b,
        seed,
        y,
        None,
        checked_config(Direction::Backward, AllocationRule::ProRata, 4),
        facts,
    );
    case.unlisted = true;
    case.token_positions_stripped = false;
    case
}

// ---------------------------------------------------------------------------------------------
// A trace from several starts (§4.5 rule 1a, ADR-0095)
// ---------------------------------------------------------------------------------------------

/// What `tx` paid `to` in the asset of `token` from another address.
fn paid(tx: &AccountTx, to: &Address, token: Option<&Address>) -> u128 {
    tx.transfers
        .iter()
        .filter(|x| x.to == *to && x.from != *to && x.asset.contract.as_ref() == token)
        .map(|x| x.amount.raw)
        .fold(0u128, u128::saturating_add)
}

/// Case `n` from several starts: a generated graph (plain, with address checks on, or with a
/// labelled bridge) whose trace gets more starts among the graph's own transfers of the
/// asset, so that one start's funds are often paid on in a transfer that is itself a start
/// (forward and backward), to the same recipient or another, some with a share to follow and a
/// mixing point of their own; and, now and then, what rule 1a refuses. The graphs are those of
/// the other generators under numbers of their own, so no case made before changes.
pub fn generate_several(n: u64) -> Case {
    let mut rng = Rng::new(n + 1 + (1 << 44));
    let mut c = match n % 8 {
        0..=4 => generate_in(n + (1 << 33), false),
        5 | 6 => generate_checked(n + (1 << 33)),
        _ => generate_bridge(n + (1 << 33)),
    };
    let token = c.seed.token.clone();
    let first = (c.seed.tx_hash.clone(), c.seed.to.clone());
    let mut candidates: Vec<(String, Address, u64)> = Vec::new();
    for t in &c.txs {
        let Some(b) = &t.block else { continue };
        if !t.success {
            continue;
        }
        for x in &t.transfers {
            let pair = (t.hash.clone(), x.to.clone());
            if x.from != x.to
                && x.amount.raw > 0
                && x.asset.contract == token
                && pair != first
                && !candidates.iter().any(|c| c.0 == pair.0 && c.1 == pair.1)
            {
                candidates.push((pair.0, pair.1, b.height));
            }
        }
    }
    // Mostly starts the as-of block allows (a later one is refused).
    if let Some(h) = c.config.as_of_height
        && rng.chance(92)
    {
        candidates.retain(|x| x.2 <= h);
    }
    let want = match rng.below(10) {
        0..=4 => 1,
        5..=7 => 2,
        8 => rng.range(3, 5),
        _ => rng.range(5, 9),
    } as usize;
    let mut more: Vec<AccountStart> = Vec::new();
    while more.len() < want && !candidates.is_empty() {
        let i = rng.below(candidates.len() as u64) as usize;
        let (tx_hash, to, _) = candidates.swap_remove(i);
        let tx = c
            .txs
            .iter()
            .find(|t| t.hash == tx_hash)
            .expect("its transaction");
        let sum = paid(tx, &to, token.as_ref());
        let share = if rng.chance(25) && sum > 0 {
            Some(match rng.below(8) {
                0 => sum,
                1 => 1,
                2 => sum - 1,
                3 | 4 => sum / 2,
                _ => rng.range128(1, sum),
            })
            .filter(|s| *s > 0)
        } else {
            None
        };
        let mixed_in = if rng.chance(if share.is_some() { 40 } else { 4 }) {
            Some(rng.pick(&c.txs).hash.clone())
        } else {
            None
        };
        more.push(AccountStart {
            tx_hash,
            to,
            share,
            mixed_in,
        });
    }
    // The first start in part too, more often than a trace from one start has it.
    if c.config.seed_share.is_none() && rng.chance(12) {
        let sum = c
            .seed_tx()
            .map(|t| paid(&t, &c.seed.to, token.as_ref()))
            .unwrap_or(0);
        if sum > 1 {
            c.config.seed_share = Some(rng.range128(1, sum));
            if c.config.min_amount.is_some_and(|m| m > 1) {
                c.config.min_amount = None;
            }
        }
    }
    let mut what = "";
    if !more.is_empty() && rng.chance(6) {
        match rng.below(5) {
            0 => {
                // A transaction and recipient named twice (the first start's, or another's).
                let again = if rng.chance(50) {
                    AccountStart {
                        tx_hash: first.0.clone(),
                        to: first.1.clone(),
                        share: None,
                        mixed_in: None,
                    }
                } else {
                    rng.pick(&more)
                };
                more.push(again);
                what = ", a start named twice";
            }
            1 => {
                // A start whose transaction paid its recipient nothing.
                more.push(AccountStart {
                    tx_hash: first.0.clone(),
                    to: address(c.chain, 0x5EED_0000 + rng.below(9)),
                    share: None,
                    mixed_in: None,
                });
                what = ", a start with no transfer";
            }
            2 => {
                let i = rng.below(more.len() as u64) as usize;
                more[i].share = Some(0);
                what = ", a share of 0";
            }
            3 => {
                let i = rng.below(more.len() as u64) as usize;
                let tx = c.txs.iter().find(|t| t.hash == more[i].tx_hash).unwrap();
                more[i].share = Some(paid(tx, &more[i].to, token.as_ref()).saturating_add(1));
                what = ", a share above the start";
            }
            _ => {
                // More than 199 more starts.
                let one = more[0].clone();
                more.extend(std::iter::repeat_n(one, 200));
                what = ", more than 199 more starts";
            }
        }
    }
    c.name = format!("several#{n} (+{} starts{what}): {}", more.len(), c.name);
    c.seed.more = more;
    c
}

/// A fixed case from several starts.
fn several_fixed(
    name: &str,
    b: Builder,
    first: (String, Address),
    more: Vec<AccountStart>,
    config: AccountTraceConfig,
) -> Case {
    let mut c = fixed(name, b, first.0, first.1, config);
    c.seed.more = more;
    c
}

fn start(tx: &str, to: &Address, share: Option<u128>) -> AccountStart {
    AccountStart {
        tx_hash: tx.to_string(),
        to: to.clone(),
        share,
        mixed_in: None,
    }
}

/// Rule 1a at its smallest. F pays S 100 (t1), S pays K 100 (t2), K pays Z 60 (t3); the starts
/// are what t1 paid S and what t2 paid K (`second_first`: in the other order). Forward, S's 100
/// reach the transfer t2, a seed transfer: with `share` none, t2 is traced whole from where it
/// starts and the 100 end there (`at_start`); with a share of 40, t2 has room for 60, so 60 of
/// S's 100 join it and 40 end there. Backward (from K's sender S and S's sender F), t2 traced
/// back at S reaches t1, a seed transfer, the same way.
pub fn several_chain_case(
    direction: Direction,
    share: Option<u128>,
    second_first: bool,
    rule: AllocationRule,
) -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 95);
    let a = |n| address(chain, n);
    let (f, s, k, z) = (a(0xF), a(0x5), a(0x1C), a(0x2A));
    let t = payments(
        &mut b,
        &mut rng,
        &[(&f, &s, 100), (&s, &k, 100), (&k, &z, 60)],
    );
    let cfg = config(direction, rule, 5);
    // The start that is reached by the other's funds is the one in part: forward t2 (reached
    // by t1's), backward t1 (reached by t2's).
    let reached_is_second = direction == Direction::Forward;
    let (one, two) = ((t[0].clone(), s.clone()), (t[1].clone(), k.clone()));
    let (first, other, share_on_first) = if second_first {
        (two, one, reached_is_second)
    } else {
        (one, two, !reached_is_second)
    };
    let mut cfg = cfg;
    let mut more = vec![start(&other.0, &other.1, None)];
    if share_on_first {
        cfg.seed_share = share;
    } else {
        more[0].share = share;
    }
    several_fixed(
        &format!(
            "rule 1a, a start paid on into a start ({direction:?}, share {share:?}, {rule:?}{})",
            if second_first { ", second first" } else { "" }
        ),
        b,
        first,
        more,
        cfg,
    )
}

/// Rule 1a, one lead per seed transfer and a later piece: F pays S 100 (t1) and A 50 (t2); S
/// pays A 100 (t3), A pays K 150 (t4), and (with `shorter`) F pays K's payer nothing more. The
/// starts are t1 → S, t2 → A and t4 → K: forward, t4 is reached by A's 150 in one part (A holds
/// both starts' funds: traced funds together, not mixed).
pub fn several_meeting_case(rule: AllocationRule) -> Case {
    let chain = Chain::Ethereum;
    let (mut b, mut rng) = fixed_builder(chain, true, 96);
    let a = |n| address(chain, n);
    let (f, s, aa, k, z) = (a(0xF), a(0x5), a(0xA), a(0x1C), a(0x2A));
    let t = payments(
        &mut b,
        &mut rng,
        &[
            (&f, &s, 100),
            (&f, &aa, 50),
            (&s, &aa, 100),
            (&aa, &k, 150),
            (&k, &z, 150),
        ],
    );
    let cfg = config(Direction::Forward, rule, 5);
    several_fixed(
        &format!("rule 1a, two starts meet and are paid on into a third ({rule:?})"),
        b,
        (t[0].clone(), s.clone()),
        vec![start(&t[1], &aa, None), start(&t[3], &k, None)],
        cfg,
    )
}

/// Rule 1a, a later piece at one seed transfer: F pays S 100 (t1) and A 100 (t2); S pays K 30
/// (t3, a start), A pays S 100 (t4, a start: S is reached again, one hop on), S pays K 40 (t5),
/// K pays Z. Starts: t1 → S, t2 → A, t4 → S, t3 → K, t5 → K. A's funds end at t4 (a seed
/// transfer at S); S's funds end at t3 and at t5, one lead each.
pub fn several_two_leads_case(direction: Direction) -> Case {
    let chain = Chain::Tron;
    let (mut b, mut rng) = fixed_builder(chain, true, 97);
    let a = |n| address(chain, n);
    let (f, s, aa, k, z) = (a(0xF), a(0x5), a(0xA), a(0x1C), a(0x2A));
    let t = payments(
        &mut b,
        &mut rng,
        &[
            (&f, &s, 100),
            (&f, &aa, 100),
            (&s, &k, 30),
            (&aa, &s, 100),
            (&s, &k, 40),
            (&k, &z, 70),
        ],
    );
    let cfg = config(direction, AllocationRule::Fifo, 5);
    several_fixed(
        &format!("rule 1a, starts paid on into two starts at one address ({direction:?})"),
        b,
        (t[0].clone(), s.clone()),
        vec![
            start(&t[1], &aa, None),
            start(&t[3], &s, None),
            start(&t[2], &k, None),
            start(&t[4], &k, None),
        ],
        cfg,
    )
}

/// Rule 1a, a piece of a transfer with another amount than the seed transfer it ends at: a Tron token whose histories number an address's own
/// transfers per transaction. F pays X 1,000 (t1). In t2, X pays R 10 (the lookup's index 1)
/// and 500 (index 2); X's history numbers them 0 and 1. The starts are t1 → X and t2 → R,
/// forward. X's payment of 500, which its history numbers 1, is by the first test of "Reaching a
/// key again" the same transfer as the seed transfer of 10 (index 1): no room, so it ends
/// there. With a minimum branch of 100 the payment of 10 is a small branch and the 500 are the
/// first piece of that seed transfer's `at_start` lead ("gives its amount": 500); without, the
/// 10 end there first (matched by amount) and the 500 are a later piece ("the sum at most the
/// transfer's amount": 10, with the seed equivalent of both, 510).
pub fn several_renumbered_case(min: Option<u128>) -> Case {
    let chain = Chain::Tron;
    let (mut b, mut rng) = fixed_builder(chain, true, 98);
    let a = |n| address(chain, n);
    let (f, x, r) = (a(0xF), a(0x5), a(0x1C));
    let t1 = b.tx(&mut rng, &f, &[(f.clone(), x.clone(), 1_000)], true);
    b.block += 1;
    b.next_log = 1;
    let t2 = b.tx(
        &mut rng,
        &x,
        &[(x.clone(), r.clone(), 10), (x.clone(), r.clone(), 500)],
        true,
    );
    let mut cfg = config(Direction::Forward, AllocationRule::ProRata, 5);
    cfg.min_amount = min;
    let mut c = several_fixed(
        &format!(
            "rule 1a, a part numbered like another seed transfer of its transaction (minimum {min:?})"
        ),
        b,
        (t1, x),
        vec![start(&t2, &r, None)],
        cfg,
    );
    c.ordinals = true;
    c
}

/// The fixed cases from several starts.
pub fn several_fixed_cases() -> Vec<Case> {
    let mut v = Vec::new();
    for direction in [Direction::Forward, Direction::Backward] {
        for share in [None, Some(40), Some(100), Some(1)] {
            for second_first in [false, true] {
                v.push(several_chain_case(
                    direction,
                    share,
                    second_first,
                    AllocationRule::ProRata,
                ));
            }
        }
        v.push(several_chain_case(
            direction,
            Some(40),
            false,
            AllocationRule::Poison,
        ));
        v.push(several_two_leads_case(direction));
    }
    v.push(several_meeting_case(AllocationRule::ProRata));
    v.push(several_meeting_case(AllocationRule::Lifo));
    v.push(several_renumbered_case(Some(100)));
    v.push(several_renumbered_case(None));
    v
}

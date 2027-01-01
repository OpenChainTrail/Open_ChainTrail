//! Wallets the person watches (ADR-0199): while the program is open, what each of them paid out
//! since it was put on the list is read every [`EVERY`] seconds. Money coming in is not said:
//! anybody can send a little to any address.
//!
//! The list is a file of its own in the app's data folder, written under a lock, so two windows
//! never lose each other's changes. Nothing of it reaches a trace.

use std::collections::HashSet;
use std::path::PathBuf;

use ct_core::{Address, Asset, Chain};
use ct_providers::between::{PaymentsAsked, Side};
use ct_providers::{AccountProvider, BitcoinProvider};
use serde::{Deserialize, Serialize};

use crate::AppService;
use crate::error::{Result, ServiceError, short_path, short_reason};
use crate::fsutil::{FileLock, write_atomic};
use crate::label_commands::label_view;
use crate::labels::Labels;
use crate::views::{AssetView, WatchCheckRequest, WatchPlace, WatchView, WatchedMove, WatchedView};

const FORMAT: &str = "chaintrail-watched-wallets";
const VERSION: u32 = 1;

/// Wallets on the list at most: a check asks the free sources about each of them.
pub const MAX_WATCHED: usize = 20;
/// Seconds between two checks of one wallet.
pub const EVERY: u64 = 15 * 60;
/// Payments out kept of one wallet, the newest.
const KEPT: usize = 20;
/// Every check reads this many seconds again before where the last one ended, for a source whose
/// list trails its chain: what is known already is not counted twice.
const AGAIN: u64 = 30 * 60;
/// The same on Bitcoin, whose blocks bear the time their miner says: two hours off at most.
const AGAIN_BITCOIN: u64 = 3 * 3_600;
/// How far ahead of now a Bitcoin block's time can be.
const AHEAD_BITCOIN: u64 = 2 * 3_600;

/// One payment out. Several to one address in one transaction and coin are one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Move {
    tx: String,
    time: u64,
    /// Who got it; `None` where a Bitcoin payment has several receivers.
    to: Option<String>,
    receivers: u32,
    asset: Asset,
    #[serde(with = "ct_trace::account::report::units")]
    amount: u128,
}

impl Move {
    fn key(&self) -> (String, Option<String>, Option<String>) {
        let coin = self.asset.contract.as_ref().map(ToString::to_string);
        (self.tx.clone(), self.to.clone(), coin)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Watched {
    chain: Chain,
    address: Address,
    /// When it was put on the list: only payments after that count.
    since: u64,
    /// The same as a Bitcoin block: times there are not exact.
    #[serde(default)]
    since_height: Option<u64>,
    /// Everything up to here was read.
    read_to: u64,
    /// The last check, and the last one that got an answer.
    #[serde(default)]
    tried: Option<u64>,
    #[serde(default)]
    checked: Option<u64>,
    /// Why the last check got none.
    #[serde(default)]
    problem: Option<String>,
    /// It pays out more often than one check reads.
    #[serde(default)]
    busy: bool,
    /// The newest payments out, newest first, and how many there were in all.
    #[serde(default)]
    moves: Vec<Move>,
    #[serde(default)]
    moved: u64,
    /// How many of them the person has seen.
    #[serde(default)]
    seen: u64,
}

impl Watched {
    fn is(&self, chain: Chain, address: &Address) -> bool {
        self.chain == chain && self.address == *address
    }

    fn again(&self) -> u64 {
        if self.chain == Chain::Bitcoin {
            AGAIN_BITCOIN
        } else {
            AGAIN
        }
    }

    /// Takes in what a check read, and says how many payments were new.
    fn take(&mut self, read: Read, now: u64) -> u64 {
        let known: HashSet<_> = self.moves.iter().map(Move::key).collect();
        let fresh: Vec<Move> = read
            .moves
            .into_iter()
            .filter(|m| !known.contains(&m.key()))
            .collect();
        let new = fresh.len() as u64;
        self.moved = self.moved.saturating_add(new);
        self.moves.extend(fresh);
        self.moves.sort_by_key(|m| std::cmp::Reverse(m.time));
        self.read_to = read.to.max(self.read_to);
        self.busy = !read.complete;
        // What the next check reads again stays, or it would count as new.
        let again = self.read_to.saturating_sub(self.again());
        let mut at = 0;
        self.moves.retain(|m| {
            at += 1;
            at <= KEPT || m.time >= again
        });
        (self.tried, self.checked) = (Some(now), Some(now));
        self.problem = None;
        new
    }
}

/// What one check read.
struct Read {
    moves: Vec<Move>,
    /// Everything up to here.
    to: u64,
    complete: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    wallets: Vec<Watched>,
}

/// The coins watched on a chain: its own and the official tokens the app follows. Others are
/// left out, as anybody can make a token that says a wallet sent it.
fn coins(chain: Chain) -> Vec<Asset> {
    let tokens = Asset::well_known_tokens();
    std::iter::once(Asset::native(chain))
        .chain(tokens.into_iter().filter(|a| a.chain == chain))
        .collect()
}

/// The list's file, and one check at a time.
pub(crate) struct WatchList {
    path: Option<PathBuf>,
    checking: tokio::sync::Mutex<()>,
}

impl WatchList {
    pub(crate) fn new(path: Option<PathBuf>) -> Self {
        WatchList {
            path,
            checking: tokio::sync::Mutex::new(()),
        }
    }

    fn read(&self) -> Result<Vec<Watched>> {
        let Some(path) = &self.path else {
            return Ok(Vec::new());
        };
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let bad = |why: String| {
            ServiceError::internal(format!(
                "the list of watched wallets ({}) cannot be read: {why}",
                short_path(path)
            ))
        };
        let f: File = serde_json::from_slice(&bytes).map_err(|e| bad(short_reason(e)))?;
        if f.format != FORMAT || f.version != VERSION {
            return Err(bad("another version of OpenChainTrail wrote it".into()));
        }
        Ok(f.wallets)
    }

    /// Changes the list as it is now; a list that cannot be read is never written over.
    fn change<T>(&self, change: impl FnOnce(&mut Vec<Watched>) -> Result<T>) -> Result<T> {
        let path = self.path.as_ref().ok_or_else(|| {
            ServiceError::internal("no user data folder found for the list of watched wallets")
        })?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let _lock = FileLock::acquire(
            path.with_extension("lock"),
            "the list of watched wallets is busy (another OpenChainTrail window is saving it); try again",
        )?;
        let mut wallets = self.read()?;
        let out = change(&mut wallets)?;
        let file = File {
            format: FORMAT.into(),
            version: VERSION,
            wallets,
        };
        let text = serde_json::to_vec_pretty(&file)
            .map_err(|e| ServiceError::internal(short_reason(e)))?;
        write_atomic(path, text)?;
        Ok(out)
    }

    /// Deletes the list and its backup ("Forget my data").
    pub(crate) fn forget(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut backup = path.clone().into_os_string();
        backup.push(".bak");
        for p in [path.clone(), backup.into()] {
            match std::fs::remove_file(p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }
}

/// What a Bitcoin address paid out in `t`: what left it, the fee with it.
fn bitcoin_move(address: &Address, t: &ct_core::UtxoTx) -> Option<Move> {
    let mine = |a: &Option<Address>| a.as_ref() == Some(address);
    let sum = |values: Vec<u64>| values.into_iter().fold(0u64, u64::saturating_add);
    let sent = sum(t
        .inputs
        .iter()
        .filter(|i| mine(&i.address))
        .map(|i| i.value)
        .collect());
    let back = sum(t
        .outputs
        .iter()
        .filter(|o| mine(&o.address))
        .map(|o| o.value)
        .collect());
    let others: Vec<_> = t
        .outputs
        .iter()
        .filter(|o| o.value > 0 && !mine(&o.address))
        .collect();
    if sent <= back || others.is_empty() {
        return None;
    }
    let to = match others.as_slice() {
        [one] => one.address.as_ref().map(ToString::to_string),
        _ => None,
    };
    Some(Move {
        tx: t.txid.clone(),
        time: t.block.as_ref()?.time,
        to,
        receivers: u32::try_from(others.len()).unwrap_or(u32::MAX),
        asset: Asset::native(Chain::Bitcoin),
        amount: u128::from(sent - back),
    })
}

async fn read_bitcoin(p: &dyn BitcoinProvider, w: &Watched, now: u64) -> Result<Read> {
    let from = w.read_to.saturating_sub(AGAIN_BITCOIN);
    let found = p
        .address_txs_between(&w.address, from, now.saturating_add(AHEAD_BITCOIN))
        .await?;
    let after = |t: &&ct_core::UtxoTx| match (&t.block, w.since_height) {
        (Some(b), Some(h)) => b.height > h,
        (Some(b), None) => b.time > w.since,
        (None, _) => false,
    };
    Ok(Read {
        moves: found
            .txs
            .iter()
            .filter(after)
            .filter_map(|t| bitcoin_move(&w.address, t))
            .collect(),
        to: now,
        complete: found.complete,
    })
}

async fn read_account(p: &dyn AccountProvider, w: &Watched, now: u64) -> Result<Read> {
    // A wallet too busy for one check goes on where that one ended.
    let again = if w.busy { 0 } else { AGAIN };
    let from = w.read_to.saturating_sub(again).max(w.since + 1);
    let coins = coins(w.chain);
    let found = p
        .payments_between(&PaymentsAsked {
            address: w.address.clone(),
            side: Side::Out,
            other: None,
            coins: coins.iter().map(|a| a.contract.clone()).collect(),
            from,
            to: now.max(from),
        })
        .await?;
    let to = match found.payments.last() {
        Some(last) if !found.complete => last.time,
        _ => now,
    };
    let mut moves: Vec<Move> = Vec::new();
    for paid in found.payments {
        if paid.to == w.address || paid.amount.raw == 0 {
            continue;
        }
        let m = Move {
            tx: paid.tx_hash,
            time: paid.time,
            to: Some(paid.to.to_string()),
            receivers: 1,
            asset: paid.asset,
            amount: paid.amount.raw,
        };
        match moves.iter_mut().rev().find(|x| x.key() == m.key()) {
            Some(same) => same.amount = same.amount.saturating_add(m.amount),
            None => moves.push(m),
        }
    }
    Ok(Read {
        moves,
        to,
        complete: found.complete,
    })
}

impl AppService {
    fn watch_view(&self, wallets: &[Watched], new: u64) -> WatchView {
        let labels = self.labels();
        WatchView {
            wallets: wallets.iter().map(|w| watched_view(&labels, w)).collect(),
            new,
            most: MAX_WATCHED,
        }
    }

    /// The wallets on the list, as the last check left them. Nothing is asked of a chain.
    pub fn watch_list(&self) -> Result<WatchView> {
        Ok(self.watch_view(&self.watch.read()?, 0))
    }

    /// Puts a wallet on the list; one that is there already stays as it is.
    pub async fn watch_add(&self, req: WatchPlace) -> Result<WatchView> {
        let _work = self.work();
        let address = Address::parse(req.chain, req.address.trim())?;
        let since_height = if req.chain == Chain::Bitcoin {
            Some(self.provider.tip_height().await?)
        } else {
            self.account_provider(req.chain)?;
            None
        };
        let now = crate::now_secs();
        self.watch.change(|wallets| {
            if wallets.iter().any(|w| w.is(req.chain, &address)) {
                return Ok(());
            }
            if wallets.len() >= MAX_WATCHED {
                return Err(ServiceError::invalid(format!(
                    "You are watching {MAX_WATCHED} wallets, the most there can be. Stop watching one first."
                )));
            }
            wallets.push(Watched {
                chain: req.chain,
                address,
                since: now,
                since_height,
                read_to: now,
                tried: Some(now),
                checked: Some(now),
                problem: None,
                busy: false,
                moves: Vec::new(),
                moved: 0,
                seen: 0,
            });
            Ok(())
        })?;
        self.watch_list()
    }

    /// Takes a wallet off the list.
    pub fn watch_remove(&self, req: WatchPlace) -> Result<WatchView> {
        let address = Address::parse(req.chain, req.address.trim())?;
        self.watch.change(|wallets| {
            wallets.retain(|w| !w.is(req.chain, &address));
            Ok(())
        })?;
        self.watch_list()
    }

    /// The person has seen every payment said so far.
    pub fn watch_seen(&self) -> Result<WatchView> {
        self.watch.change(|wallets| {
            for w in wallets.iter_mut() {
                w.seen = w.moved;
            }
            Ok(())
        })?;
        self.watch_list()
    }

    /// Checks the wallets that are due (`now`: all of them), one after another.
    pub async fn watch_check(&self, req: WatchCheckRequest) -> Result<WatchView> {
        self.watch_check_at(req.now, crate::now_secs()).await
    }

    pub(crate) async fn watch_check_at(&self, all: bool, now: u64) -> Result<WatchView> {
        let work = self.work();
        let _one = self.watch.checking.lock().await;
        let due = |w: &Watched| {
            // A clock set back does not stop the checks.
            all || w
                .tried
                .is_none_or(|t| t > now || now.saturating_sub(t) >= EVERY)
        };
        let mut new = 0u64;
        for w in self.watch.read()?.into_iter().filter(due) {
            let read = match w.chain {
                Chain::Bitcoin => {
                    ct_providers::one_round(read_bitcoin(self.provider.as_ref(), &w, now)).await
                }
                chain => match self.account_provider(chain) {
                    Ok(p) => read_account(p, &w, now).await,
                    Err(e) => Err(e),
                },
            };
            if work.forgotten() {
                break;
            }
            new = new.saturating_add(self.watch.change(|wallets| {
                // Taken off the list meanwhile: nothing to write down.
                let Some(kept) = wallets.iter_mut().find(|k| k.is(w.chain, &w.address)) else {
                    return Ok(0);
                };
                Ok(match read {
                    Ok(read) => kept.take(read, now),
                    Err(e) => {
                        kept.tried = Some(now);
                        kept.problem = Some(e.message);
                        0
                    }
                })
            })?);
        }
        Ok(self.watch_view(&self.watch.read()?, new))
    }
}

fn watched_view(labels: &Labels, w: &Watched) -> WatchedView {
    let name = |a: &Address| labels.all(a).into_iter().next().map(|r| label_view(&r));
    WatchedView {
        chain: w.chain,
        address: w.address.to_string(),
        label: name(&w.address),
        coins: coins(w.chain).into_iter().map(|a| a.symbol).collect(),
        since: w.since,
        checked: w.checked,
        problem: w.problem.clone(),
        busy: w.busy,
        moved: w.moved,
        new: w.moved.saturating_sub(w.seen),
        moves: w
            .moves
            .iter()
            .take(KEPT)
            .map(|m| WatchedMove {
                tx_hash: m.tx.clone(),
                time: m.time,
                to: m.to.clone(),
                to_label: m
                    .to
                    .as_deref()
                    .and_then(|a| Address::parse(w.chain, a).ok())
                    .and_then(|a| name(&a)),
                receivers: m.receivers,
                asset: AssetView::from(&m.asset),
                amount: m.amount,
            })
            .collect(),
    }
}

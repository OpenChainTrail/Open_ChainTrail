//! Everything but histories, from Alchemy (ADR-0023): transactions from the node (transaction,
//! receipt, block) plus the block's internal transfers from the Transfers API; address facts
//! from `eth_getCode`, `eth_getBalance`, the nonce and the Transfers API; token balances from
//! `alchemy_getTokenBalances`; recent activity from the Transfers API read newest first.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ct_core::{
    AccountSummary, AccountTx, Address, Amount, Asset, BlockRef, Chain, HistoryPage, TokenBalance,
    TokenBalances, Transfer, TransferKind,
};
use serde_json::{Value, json};

use super::{Alchemy, Cat, Row, sort, take};
use crate::account::{Paid, normalize_tx_hash};
use crate::error::{ProviderError, Result};
use crate::evm::{self, hex_u64, hex_u128};
use crate::window::{self, Dir};

/// Busy-wallet bands (`ct_heuristics::account`): counts are exact below the first, "at least"
/// above it, so a list is never read whole to count it.
const COUNT_MEDIUM: u64 = 1_000;
const COUNT_HIGH: u64 = 10_000;
/// Token balances are listed for at most this many tokens (one metadata call each) beside the
/// official ones, which are always listed.
pub const MAX_BALANCE_TOKENS: usize = 100;
/// Rows a page of recent activity asks for from each side (newest first).
const RECENT_ROWS: usize = 100;

/// Where a transaction is: what every transfer in it carries.
struct Place<'h> {
    chain: Chain,
    hash: &'h str,
    height: u64,
    tx_index: u32,
    time: u64,
}

impl Place<'_> {
    fn transfer(
        &self,
        index: u32,
        from: Address,
        to: Address,
        asset: Asset,
        raw: u128,
        kind: TransferKind,
    ) -> Transfer {
        Transfer {
            tx_hash: self.hash.to_string(),
            index,
            block_height: self.height,
            tx_index: self.tx_index,
            time: self.time,
            from,
            to,
            amount: Amount::new(raw, asset.decimals),
            asset,
            kind,
        }
    }
}

/// A transaction in a block, as its receipt and that block state it.
struct Mined<'h> {
    at: Place<'h>,
    block_hash: String,
    success: bool,
    fee: u128,
}

impl Alchemy {
    /// A transaction with every movement in it: the node's transaction and receipt (status,
    /// fee, `Transfer` logs, WETH `Deposit` and `Withdrawal` logs as moves from and to the WETH
    /// contract), the block's time, and the transaction's internal transfers (the Transfers
    /// API's for its block, kept for its hash).
    pub(super) async fn read_tx(&self, hash: &str) -> Result<AccountTx> {
        self.need_key()?;
        let chain = self.chain_id();
        let hash = normalize_tx_hash(chain, hash)?;
        let internal_unlisted = !self.net.lists_internal;
        // Bridge deposits are decoded on Ethereum (the canonical bridges' L1 side, ADR-0025),
        // withdrawals to Ethereum on the rollups (ADR-0027).
        let decode_deposits = chain == Chain::Ethereum || Chain::ROLLUPS.contains(&chain);
        let mut both = self
            .batch(&[
                ("eth_getTransactionByHash", json!([hash])),
                ("eth_getTransactionReceipt", json!([hash])),
            ])
            .await?;
        let r = both.pop().unwrap_or_default();
        let t = both.pop().unwrap_or_default();
        if t.is_null() {
            return Err(ProviderError::NotFound(format!(
                "transaction {hash} on {}",
                self.name
            )));
        }
        if t["hash"].as_str().map(str::to_ascii_lowercase).as_deref() != Some(hash.as_str()) {
            return Err(self.bad(format!("{hash}: the node answered for {}", t["hash"])));
        }
        let from = self
            .parse_address(&t["from"], "sender")?
            .ok_or_else(|| self.bad(format!("{hash}: no sender")))?;
        let to = self.parse_address(&t["to"], "recipient")?;
        let method = t["input"].as_str().and_then(crate::evm::method_id);
        let Some(height) = hex_u64(&t["blockNumber"]) else {
            // Not mined yet: nothing has moved.
            return Ok(AccountTx {
                chain,
                hash,
                block: None,
                tx_index: 0,
                from,
                to,
                success: false,
                fee: 0,
                method,
                transfers: Vec::new(),
                bridge_deposits: decode_deposits.then(Vec::new),
                internal_unlisted,
            });
        };
        let Mined {
            at,
            block_hash,
            success,
            fee,
        } = self.mined(&t, &r, &hash, &from, height).await?;
        let mut transfers = Vec::new();
        let mut bridge_deposits = Vec::new();
        let shift = self.minted(&t, &at, &from, &mut transfers)?;
        if success {
            self.ether_moves(&t, &r, &at, (&from, &to), shift, &mut transfers)
                .await?;
            let logs = r["logs"]
                .as_array()
                .ok_or_else(|| self.bad(format!("{hash}: receipt without logs")))?;
            if internal_unlisted && shift == 1 {
                self.bridge_payouts(logs, &at, &mut transfers)?;
            }
            if chain == Chain::Ethereum {
                let read = self
                    .confirm_zk_chains(crate::bridges::bridge_deposits(logs), height)
                    .await?;
                let mut read = self.confirm_synapse(read, height).await?;
                read.extend(self.wormhole_deposits(logs, height).await?);
                bridge_deposits = read;
            } else if decode_deposits {
                bridge_deposits = crate::withdrawals::rollup_withdrawals(chain, logs);
            }
            if decode_deposits {
                bridge_deposits.extend(crate::bridges::cctp::burns(chain, logs, at.time));
                bridge_deposits.sort_by_key(|d| d.index);
            }
            self.token_moves(logs, &at, &mut transfers).await?;
        }
        // Ether transfers by number (an OP Stack deposit's mint first), then tokens.
        let rank = |k: TransferKind| match k {
            TransferKind::Native | TransferKind::Internal => 0u8,
            TransferKind::Token => 1,
        };
        transfers.sort_by_key(|t| (rank(t.kind), t.index));
        let (tx_index, time) = (at.tx_index, at.time);
        Ok(AccountTx {
            chain,
            block: Some(BlockRef {
                height,
                hash: block_hash,
                time,
            }),
            hash,
            tx_index,
            from,
            to,
            success,
            fee,
            method,
            transfers,
            bridge_deposits: decode_deposits.then_some(bridge_deposits),
            internal_unlisted,
        })
    }

    /// What the receipt and the block say of a transaction in block `height`: its position,
    /// time, result and fee, the two answers naming the same block.
    async fn mined<'h>(
        &self,
        t: &Value,
        r: &Value,
        hash: &'h str,
        from: &Address,
        height: u64,
    ) -> Result<Mined<'h>> {
        let chain = self.chain_id();
        let tx_index = hex_u64(&t["transactionIndex"])
            .and_then(|i| u32::try_from(i).ok())
            .ok_or_else(|| self.bad(format!("{hash}: position {}", t["transactionIndex"])))?;
        if r.is_null() || hex_u64(&r["blockNumber"]) != Some(height) {
            return Err(self.bad(format!(
                "{hash}: no receipt in block {height}: {}",
                r.to_string().chars().take(200).collect::<String>()
            )));
        }
        let block_hash = r["blockHash"]
            .as_str()
            .filter(|h| h.len() == 66)
            .map(str::to_ascii_lowercase)
            .ok_or_else(|| self.bad(format!("{hash}: block hash {}", r["blockHash"])))?;
        let success = match r["status"].as_str() {
            Some("0x1") => true,
            Some("0x0") => false,
            // Receipts before the Byzantium upgrade (block 4,370,000) carry no status.
            None => self.listed_as_sent(hash, from, height).await?,
            Some(s) => return Err(self.bad(format!("{hash}: receipt status {s}"))),
        };
        let fee = evm::receipt_fee(chain, r, hex_u128(&t["gasPrice"]))
            .map_err(|e| self.bad(format!("transaction {hash}: {e}")))?;
        let b = self
            .call(
                "eth_getBlockByNumber",
                json!([format!("0x{height:x}"), false]),
            )
            .await?;
        if b["hash"].as_str().map(str::to_ascii_lowercase).as_deref() != Some(block_hash.as_str()) {
            return Err(self.bad(format!(
                "{hash}: block {height} is {} for the block, {block_hash} for the receipt",
                b["hash"]
            )));
        }
        let time = hex_u64(&b["timestamp"])
            .ok_or_else(|| self.bad(format!("block {height}: time {}", b["timestamp"])))?;
        Ok(Mined {
            at: Place {
                chain,
                hash,
                height,
                tx_index,
                time,
            },
            block_hash,
            success,
            fee,
        })
    }

    /// The ether an OP Stack deposit's transaction brings, as its first transfer. Returns by how
    /// much the numbers of the transaction's own transfers shift: 1 for such a deposit.
    fn minted(
        &self,
        t: &Value,
        at: &Place<'_>,
        from: &Address,
        transfers: &mut Vec<Transfer>,
    ) -> Result<u32> {
        let (chain, hash) = (at.chain, at.hash);
        // OP Stack deposits credit their sender with the ether they bring, even when their
        // call fails: transfer 0 from the zero address, the transaction's own transfer 1.
        if !chain.is_op_stack() || t["type"].as_str() != Some(evm::OP_DEPOSIT_TYPE) {
            return Ok(0);
        }
        let mint = match &t["mint"] {
            Value::Null => 0,
            v => hex_u128(v).ok_or_else(|| self.bad(format!("{hash}: mint {v}")))?,
        };
        if mint > 0 {
            let zero = Address::parse(chain, super::ZERO_ADDRESS).expect("valid address");
            transfers.push(at.transfer(
                0,
                zero,
                from.clone(),
                Asset::native(chain),
                mint,
                TransferKind::Internal,
            ));
        }
        Ok(1)
    }

    /// The ether a successful transaction sent itself and by its contracts' calls (where the
    /// source lists those).
    async fn ether_moves(
        &self,
        t: &Value,
        r: &Value,
        at: &Place<'_>,
        (from, to): (&Address, &Option<Address>),
        shift: u32,
        transfers: &mut Vec<Transfer>,
    ) -> Result<()> {
        let hash = at.hash;
        let native = Asset::native(at.chain);
        let value = hex_u128(&t["value"])
            .ok_or_else(|| self.bad(format!("{hash}: value {}", t["value"])))?;
        let recipient = match to {
            Some(a) => Some(a.clone()),
            None => self.parse_address(&r["contractAddress"], "created contract")?,
        };
        if let (true, Some(recipient)) = (value > 0, recipient) {
            transfers.push(at.transfer(
                shift,
                from.clone(),
                recipient,
                native.clone(),
                value,
                TransferKind::Native,
            ));
        }
        let internal = if !self.net.lists_internal {
            Vec::new()
        } else {
            self.internal_moves(hash, at.height, at.time).await?
        };
        for (index, sender, recipient, raw) in internal {
            transfers.push(at.transfer(
                index + shift,
                sender,
                recipient,
                native.clone(),
                raw,
                TransferKind::Internal,
            ));
        }
        Ok(())
    }

    /// Where internal transfers are not listed, an OP Stack deposit's ether paid out by
    /// the L2 standard bridge is known from the bridge's own `ETHBridgeFinalized`,
    /// emitted in the call that pays (ADR-0026): numbered after the transaction's own.
    fn bridge_payouts(
        &self,
        logs: &[Value],
        at: &Place<'_>,
        transfers: &mut Vec<Transfer>,
    ) -> Result<()> {
        let (chain, hash) = (at.chain, at.hash);
        for (k, (recipient, raw)) in super::arrivals::eth_bridge_payouts(logs)
            .into_iter()
            .enumerate()
        {
            let recipient = Address::parse(chain, &recipient)
                .map_err(|e| self.bad(format!("{hash}: recipient {recipient}: {e}")))?;
            let bridge = Address::parse(chain, super::arrivals::OP_L2_STANDARD_BRIDGE)
                .expect("valid address");
            transfers.push(at.transfer(
                2 + k as u32,
                bridge,
                recipient,
                Asset::native(chain),
                raw,
                TransferKind::Internal,
            ));
        }
        Ok(())
    }

    /// The tokens a successful transaction moved, by its logs.
    async fn token_moves(
        &self,
        logs: &[Value],
        at: &Place<'_>,
        transfers: &mut Vec<Transfer>,
    ) -> Result<()> {
        let (chain, hash) = (at.chain, at.hash);
        let mut skipped = 0usize;
        for l in logs {
            let index = || {
                hex_u64(&l["logIndex"])
                    .and_then(|i| u32::try_from(i).ok())
                    .ok_or_else(|| self.bad(format!("{hash}: log index {}", l["logIndex"])))
            };
            // WETH wrapping and unwrapping: moves from and to the WETH contract.
            if let Some((sender, recipient, raw)) = evm::wrap_move(chain, l) {
                if raw > 0 {
                    let weth = evm::weth9(chain).expect("a wrap is of the chain's WETH");
                    transfers.push(at.transfer(
                        index()?,
                        sender,
                        recipient,
                        evm::weth_asset(&weth),
                        raw,
                        TransferKind::Token,
                    ));
                }
                continue;
            }
            match evm::transfer_log(chain, l) {
                None => {}
                Some(Err(())) => skipped += 1,
                // Moves nothing (zero-value transfers are a common address-poisoning trick).
                Some(Ok((_, _, _, 0))) => {}
                Some(Ok((contract, sender, recipient, raw))) => {
                    match self.asset_of(&contract).await? {
                        Some(asset) => transfers.push(at.transfer(
                            index()?,
                            sender,
                            recipient,
                            asset,
                            raw,
                            TransferKind::Token,
                        )),
                        None => skipped += 1,
                    }
                }
            }
        }
        if skipped > 0 {
            tracing::warn!(
                skipped,
                "token transfers without decimals or with amounts beyond 128 bits (likely spam) skipped"
            );
        }
        Ok(())
    }

    /// The internal ether transfers of a transaction in block `block` (whose time is `time`):
    /// (index, from, to, amount), numbered from 1 in call order (the transaction's own transfer
    /// is 0). A row with another time is from a block the network replaced (ADR-0029): what the
    /// calls moved in the block that stayed is then not known.
    async fn internal_moves(
        &self,
        hash: &str,
        block: u64,
        time: u64,
    ) -> Result<Vec<(u32, Address, Address, u128)>> {
        let filter = json!({"category": ["internal"], "excludeZeroValue": true});
        let (rows, _) = self
            .list(
                &filter,
                Dir::Asc,
                Some(block),
                Some(block),
                block,
                super::PAGE_ROWS,
            )
            .await?;
        let mut mine: Vec<&Row> = rows.iter().filter(|r| r.hash == hash).collect();
        if let Some(r) = mine.iter().find(|r| r.time != time) {
            return Err(self.unavailable(format!(
                "Alchemy lists an internal transfer of transaction {hash} from a block the network replaced (block {block} at time {}; the block that stayed is at {time}): what its calls moved in the block that stayed is not known",
                r.time
            )));
        }
        mine.sort_by(|a, b| a.path.cmp(&b.path));
        let mut out = Vec::with_capacity(mine.len());
        for (n, r) in mine.into_iter().enumerate() {
            let raw = r.raw.unwrap_or(0);
            if raw == 0 {
                continue;
            }
            let to = r.to.clone().ok_or_else(|| {
                self.bad(format!(
                    "{}: an internal transfer of {raw} wei without recipient",
                    r.uid
                ))
            })?;
            out.push((
                u32::try_from(n + 1).unwrap_or(u32::MAX),
                r.from.clone(),
                to,
                raw,
            ));
        }
        Ok(out)
    }

    /// Success of a transaction mined before Byzantium (its receipt has no status): the
    /// Transfers API lists every transaction that succeeded, zero-value ones too, and never a
    /// failed one (ADR-0023). Listed: it succeeded. Not listed: unknown, an
    /// error (never guessed).
    async fn listed_as_sent(&self, hash: &str, from: &Address, block: u64) -> Result<bool> {
        let filter = json!({"category": ["external"], "excludeZeroValue": false,
                            "fromAddress": from.as_str()});
        let (rows, _) = self
            .list(
                &filter,
                Dir::Asc,
                Some(block),
                Some(block),
                block,
                super::PAGE_ROWS,
            )
            .await?;
        if rows.iter().any(|r| r.hash == hash) {
            Ok(true)
        } else {
            Err(self.unavailable(format!(
                "transaction {hash} (block {block}, before Byzantium): its receipt does not say whether it succeeded and Alchemy does not list it; its success is unknown"
            )))
        }
    }

    /// The newest listed transaction whose sender is `address` (zero-value ones too): the
    /// sender of a transaction is the account whose key signed it.
    pub(super) async fn read_last_sent(&self, address: &Address) -> Result<Option<String>> {
        self.need_key()?;
        let q = json!({"category": ["external"], "excludeZeroValue": false, "fromBlock": "0x0",
                       "toBlock": "latest", "order": "desc", "maxCount": "0x1",
                       "withMetadata": true, "fromAddress": address.as_str()});
        let v = self.call("alchemy_getAssetTransfers", json!([q])).await?;
        let list = v["transfers"]
            .as_array()
            .ok_or_else(|| self.bad(format!("alchemy_getAssetTransfers: {v}")))?;
        let Some(row) = list.first() else {
            return Ok(None);
        };
        let row = self.row(row)?;
        if row.from != *address {
            return Err(self.bad(format!(
                "alchemy_getAssetTransfers: a row from {}, asked for {address}",
                row.from
            )));
        }
        Ok(Some(row.hash))
    }

    /// [`AccountProvider::newest_paid`](crate::AccountProvider::newest_paid), one request.
    pub(super) async fn read_newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>> {
        self.need_key()?;
        let tokens: Vec<&str> = tokens.iter().map(Address::as_str).collect();
        let side = if out { "fromAddress" } else { "toAddress" };
        let wanted: &[&str] = if inside {
            &["external", "internal", "erc20"]
        } else {
            &["external", "erc20"]
        };
        let mut q = json!({"category": self.categories(wanted), "contractAddresses": tokens,
                           "excludeZeroValue": true, "fromBlock": "0x0", "toBlock": "latest",
                           "order": "desc", "withMetadata": true,
                           "maxCount": format!("0x{:x}", rows.clamp(1, super::PAGE_ROWS))});
        q[side] = json!(address.as_str());
        let v = self.call("alchemy_getAssetTransfers", json!([q])).await?;
        let list = v["transfers"]
            .as_array()
            .ok_or_else(|| self.bad(format!("alchemy_getAssetTransfers: {v}")))?;
        let mut paid = Vec::new();
        for r in list {
            let row = self.row(r)?;
            let asked = if out {
                Some(&row.from)
            } else {
                row.to.as_ref()
            };
            let listed = (row.token.as_ref()).is_none_or(|t| tokens.contains(&t.as_str()));
            if (asked.is_some() && asked != Some(address)) || !listed {
                return Err(self.bad(format!(
                    "alchemy_getAssetTransfers: a row not of {address} or of another token"
                )));
            }
            // A contract made, or a sum beyond 128 bits: no payment.
            if let (Some(to), Some(raw)) = (row.to, row.raw) {
                paid.push(Paid {
                    block: row.block,
                    other: if out { to } else { row.from },
                    contract: row.token,
                    raw,
                });
            }
        }
        Ok(paid)
    }

    /// [`AccountProvider::contracts_called`](crate::AccountProvider::contracts_called), one request.
    pub(super) async fn read_contracts_called(
        &self,
        address: &Address,
        rows: usize,
    ) -> Result<Vec<Address>> {
        self.need_key()?;
        let q = json!({"category": ["external"], "excludeZeroValue": false, "fromAddress": address.as_str(),
                       "fromBlock": "0x0", "toBlock": "latest", "order": "desc", "withMetadata": true,
                       "maxCount": format!("0x{:x}", rows.clamp(1, super::PAGE_ROWS))});
        let v = self.call("alchemy_getAssetTransfers", json!([q])).await?;
        let list = v["transfers"]
            .as_array()
            .ok_or_else(|| self.bad(format!("alchemy_getAssetTransfers: {v}")))?;
        let mut called: Vec<Address> = Vec::new();
        for r in list {
            let row = self.row(r)?;
            if &row.from != address {
                return Err(self.bad(format!(
                    "alchemy_getAssetTransfers: a row not from {address}"
                )));
            }
            if let (Some(to), Some(0)) = (row.to, row.raw)
                && !called.contains(&to)
            {
                called.push(to);
            }
        }
        Ok(called)
    }

    /// Facts about an address: contract code (and its hash), ether balance, the name in a
    /// contract's verified source (Sourcify), activity counted from the nonce and the Transfers API (exact below 1,000;
    /// "at least 1,000" or "at least 10,000" above, the busy-wallet bands), first and last
    /// activity.
    pub(super) async fn read_account(&self, address: &Address) -> Result<AccountSummary> {
        self.need_key()?;
        let a = address.as_str();
        let code_hash = self.code_hash(address).await?;
        let is_contract = code_hash.is_some();
        let mut v = self
            .batch(&[
                ("eth_getBalance", json!([a, "latest"])),
                ("eth_getTransactionCount", json!([a, "latest"])),
            ])
            .await?;
        let nonce = hex_u64(&v[1]).ok_or_else(|| self.bad(format!("nonce of {a}: {}", v[1])))?;
        let balance =
            hex_u128(&v[0]).ok_or_else(|| self.bad(format!("balance of {a}: {}", v[0])))?;
        v.clear();
        // The name in the contract's verified source (Sourcify, ADR-0024). Sourcify being
        // unreachable leaves it unnamed: a name never decides an amount.
        let (contract_name, contract_name_source) = match (&self.names, is_contract) {
            (Some(names), true) => match names.contract_name(address).await {
                Ok(n) => (n, Some(crate::SOURCIFY_HOST.to_string())),
                Err(e) => {
                    tracing::warn!(
                        "contract name not read: {}",
                        crate::redact_ids(&e.to_string())
                    );
                    (None, None)
                }
            },
            _ => (None, None),
        };
        // A contract's nonce counts the contracts it created, not transactions it sent.
        let sent = if is_contract { 0 } else { nonce };
        let received = self
            .count_rows(
                &[json!({"category": ["external"], "excludeZeroValue": false, "toAddress": a})],
                Some(address),
                COUNT_HIGH.saturating_sub(sent),
                true,
            )
            .await?;
        let (tx_count, tx_count_at_least) = band(sent + received);
        let tokens = self
            .count_rows(
                &[
                    json!({"category": ["erc20"], "excludeZeroValue": false, "fromAddress": a}),
                    json!({"category": ["erc20"], "excludeZeroValue": false, "toAddress": a}),
                ],
                None,
                COUNT_HIGH,
                false,
            )
            .await?;
        let (token_transfer_count, token_transfer_count_at_least) = band(tokens);
        let (first_seen, last_seen) = self.seen(address, is_contract, nonce).await?;
        Ok(AccountSummary {
            address: address.clone(),
            is_contract,
            contract_name,
            contract_name_source,
            code_hash,
            tx_count,
            token_transfer_count,
            tx_count_at_least,
            token_transfer_count_at_least,
            balance,
            first_seen,
            last_seen,
        })
    }

    /// Rows of the queries `filters` counted (each distinct row once; `by_hash`: distinct
    /// transactions, leaving out those `skip_sender` sent), stopping once `limit` is reached.
    async fn count_rows(
        &self,
        filters: &[Value],
        skip_sender: Option<&Address>,
        limit: u64,
        by_hash: bool,
    ) -> Result<u64> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for f in filters {
            let mut q = f.clone();
            q["fromBlock"] = json!("0x0");
            q["toBlock"] = json!("latest");
            q["maxCount"] = json!(format!("0x{:x}", super::PAGE_ROWS));
            // Counted, not shown: no block times needed.
            q["withMetadata"] = json!(false);
            loop {
                if seen.len() as u64 >= limit {
                    return Ok(seen.len() as u64);
                }
                let mut v = self
                    .call("alchemy_getAssetTransfers", json!([q.clone()]))
                    .await?;
                let Some(list) = v["transfers"].as_array() else {
                    return Err(self.bad(format!("alchemy_getAssetTransfers: {v}")));
                };
                for r in list {
                    let field = |f: &str| {
                        r[f].as_str().map(str::to_ascii_lowercase).ok_or_else(|| {
                            self.bad(format!("alchemy_getAssetTransfers row ({f}): {r}"))
                        })
                    };
                    if skip_sender.is_some_and(|s| field("from").is_ok_and(|f| f == s.as_str())) {
                        continue;
                    }
                    seen.insert(if by_hash {
                        field("hash")?
                    } else {
                        field("uniqueId")?
                    });
                }
                match take(&mut v, "pageKey").as_str() {
                    Some(k) if !k.is_empty() => q["pageKey"] = json!(k),
                    _ => break,
                }
            }
        }
        Ok(seen.len() as u64)
    }

    /// First and last activity: the oldest and newest rows of every kind, from and to it. For
    /// an account that sends, the nonce must not show transactions it sent before the first
    /// row or after the last (failed ones are in no list): then that end is unknown.
    async fn seen(
        &self,
        address: &Address,
        is_contract: bool,
        nonce: u64,
    ) -> Result<(Option<u64>, Option<u64>)> {
        let a = address.as_str();
        let mut ends: Vec<Option<Row>> = Vec::new();
        for order in ["asc", "desc"] {
            let mut best: Option<Row> = None;
            for side in ["fromAddress", "toAddress"] {
                let mut q = json!({"category": self.categories(&["external", "internal", "erc20"]),
                                   "excludeZeroValue": false, "fromBlock": "0x0",
                                   "toBlock": "latest", "order": order, "maxCount": "0x1",
                                   "withMetadata": true});
                q[side] = json!(a);
                let v = self.call("alchemy_getAssetTransfers", json!([q])).await?;
                if let Some(r) = v["transfers"].as_array().and_then(|l| l.first()) {
                    let r = self.row(r)?;
                    let better = best.as_ref().is_none_or(|b| match order {
                        "asc" => r.block < b.block,
                        _ => r.block > b.block,
                    });
                    if better {
                        best = Some(r);
                    }
                }
            }
            ends.push(best);
        }
        let (first, last) = (ends[0].take(), ends[1].take());
        if is_contract || nonce == 0 {
            return Ok((first.map(|r| r.time), last.map(|r| r.time)));
        }
        let first_seen = match &first {
            Some(r) if self.nonce_at(address, r.block.saturating_sub(1)).await? == 0 => {
                Some(r.time)
            }
            _ => None,
        };
        let last_seen = match &last {
            Some(r) if self.nonce_at(address, r.block).await? == nonce => Some(r.time),
            _ => None,
        };
        Ok((first_seen, last_seen))
    }

    /// Current balances of the address's ERC-20 tokens (`alchemy_getTokenBalances`), in its
    /// order, zero balances and tokens without decimals left out. Anyone can send an address
    /// a token, so one in use for long holds hundreds: past [`MAX_BALANCE_TOKENS`] the list
    /// is cut, and the official tokens are asked for by their contracts and put first.
    pub(super) async fn read_token_balances(&self, address: &Address) -> Result<TokenBalances> {
        self.need_key()?;
        let mut held: Vec<(Address, u128)> = Vec::new();
        let mut page_key: Option<String> = None;
        let more = loop {
            let mut opts = json!({});
            if let Some(k) = &page_key {
                opts["pageKey"] = json!(k);
            }
            let mut v = self
                .call(
                    "alchemy_getTokenBalances",
                    json!([address.as_str(), "erc20", opts]),
                )
                .await?;
            // A balance beyond 128 bits is spam; zero is nothing held.
            held.extend(
                self.balances_in(&v)?
                    .into_iter()
                    .filter_map(|(c, n)| Some((c, n.filter(|n| *n > 0)?))),
            );
            if held.len() > MAX_BALANCE_TOKENS {
                break true;
            }
            match take(&mut v, "pageKey").as_str() {
                Some(k) if !k.is_empty() => page_key = Some(k.to_string()),
                _ => break false,
            }
        };
        if more {
            let official = self.official_balances(address).await?;
            held.retain(|(c, _)| official.iter().all(|(o, _)| o != c));
            held.truncate(MAX_BALANCE_TOKENS);
            held.splice(0..0, official.into_iter().filter(|(_, n)| *n > 0));
        }
        self.learn_assets(held.iter().map(|(c, _)| c)).await;
        let mut tokens = Vec::with_capacity(held.len());
        for (contract, amount) in held {
            if let Some(asset) = self.asset_of(&contract).await? {
                tokens.push(TokenBalance { asset, amount });
            }
        }
        Ok(TokenBalances { tokens, more })
    }

    /// What the address holds of the chain's official tokens, zero included: one request that
    /// names their contracts. One without a balance in the answer is an error, never "none".
    pub(super) async fn official_balances(
        &self,
        address: &Address,
    ) -> Result<Vec<(Address, u128)>> {
        let contracts: Vec<Address> = Asset::well_known_tokens()
            .into_iter()
            .filter(|a| a.chain == self.chain_id())
            .filter_map(|a| a.contract)
            .collect();
        let named: Vec<&str> = contracts.iter().map(Address::as_str).collect();
        let v = self
            .call("alchemy_getTokenBalances", json!([address.as_str(), named]))
            .await?;
        let mut said = self.balances_in(&v)?;
        contracts
            .into_iter()
            .map(|c| {
                let at = said.iter().position(|(x, n)| *x == c && n.is_some());
                let amount = at.and_then(|i| said.swap_remove(i).1);
                amount
                    .map(|n| (c.clone(), n))
                    .ok_or_else(|| self.bad(format!("alchemy_getTokenBalances: none for {c}")))
            })
            .collect()
    }

    /// The contracts and amounts of one `alchemy_getTokenBalances` answer; `None` for an
    /// amount that is absent or beyond 128 bits.
    fn balances_in(&self, v: &Value) -> Result<Vec<(Address, Option<u128>)>> {
        let list = v["tokenBalances"]
            .as_array()
            .ok_or_else(|| self.bad(format!("alchemy_getTokenBalances: {v}")))?;
        let mut out = Vec::with_capacity(list.len());
        for b in list {
            if let Some(contract) = self.parse_address(&b["contractAddress"], "token")? {
                let amount = b["tokenBalance"].as_str().and_then(evm::hex_str_u128);
                out.push((contract, amount));
            }
        }
        Ok(out)
    }

    /// One page of the address's movements of every asset, newest first: transfers from and
    /// to it read newest first from the cursor's block, merged up to the least advanced. Not
    /// fees, and not positions in the block (display only: `tx_index` 0).
    pub(super) async fn read_recent(
        &self,
        address: &Address,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        self.need_key()?;
        let dir = Dir::Desc;
        let from = self.cursor_block(dir, cursor)?;
        let tip = self.tip().await?;
        let filter = json!({"category": self.categories(&["external", "internal", "erc20"]),
                            "excludeZeroValue": true});
        let (rows, h) = self
            .both_ways(
                address,
                [filter.clone(), filter],
                dir,
                from,
                tip,
                RECENT_ROWS,
            )
            .await?;
        let on: Vec<Row> = rows
            .iter()
            .filter(|r| window::on_page(dir, r.block, h))
            .cloned()
            .collect();
        let on = self.settle(on, address, &mut HashMap::new()).await?;
        let on: Vec<&Row> = on.iter().collect();
        let tokens: Vec<&Row> = on.iter().copied().filter(|r| r.cat == Cat::Erc20).collect();
        let mut transfers = self.token_transfers(&tokens, &HashMap::new()).await?;
        let eth = Asset::native(self.chain_id());
        let mut internals: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
        for r in on.iter().filter(|r| r.cat == Cat::Internal) {
            internals.entry(r.hash.as_str()).or_default().push(r);
        }
        for list in internals.values_mut() {
            list.sort_by(|a, b| a.path.cmp(&b.path));
        }
        for r in on.iter().filter(|r| r.cat != Cat::Erc20) {
            let Some(to) = r.to.clone() else {
                // A contract creation: the created contract is not in the row.
                continue;
            };
            let (kind, index) = match r.cat {
                Cat::External => (TransferKind::Native, 0),
                _ => (
                    TransferKind::Internal,
                    internals[r.hash.as_str()]
                        .iter()
                        .position(|x| x.uid == r.uid)
                        .map_or(0, |p| u32::try_from(p + 1).unwrap_or(u32::MAX)),
                ),
            };
            transfers.push(Transfer {
                tx_hash: r.hash.clone(),
                index,
                block_height: r.block,
                tx_index: 0,
                time: r.time,
                from: r.from.clone(),
                to,
                asset: eth.clone(),
                amount: Amount::new(r.raw.unwrap_or(0), eth.decimals),
                kind,
            });
        }
        sort(&mut transfers);
        transfers.reverse();
        let blocks: Vec<u64> = rows.iter().map(|r| r.block).collect();
        Ok(HistoryPage {
            unaddressed: Vec::new(),
            transfers,
            fees: Vec::new(),
            next: super::next_of_blocks(dir, from, &blocks, h, self.tag()),
            unlisted: Vec::new(),
            complete_to: None,
        })
    }
}

/// A count as the busy-wallet bands report it: exact below 1,000, else the band's floor.
/// A count put in its band, and whether it is a lower bound ("at least").
fn band(n: u64) -> (u64, bool) {
    if n >= COUNT_HIGH {
        (COUNT_HIGH, true)
    } else if n >= COUNT_MEDIUM {
        (COUNT_MEDIUM, true)
    } else {
        (n, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_in_bands() {
        assert_eq!(band(0), (0, false));
        assert_eq!(band(999), (999, false));
        assert_eq!(band(1_000), (1_000, true));
        assert_eq!(band(9_999), (1_000, true));
        assert_eq!(band(25_000), (10_000, true));
    }
}

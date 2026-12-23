//! The verifier's own reading of Circle's CCTP (ADR-0116), apart from the trace's reader
//! (`ct_providers::bridges::cctp` and `alchemy::cctp`): the burn, the mint on the other chain
//! and the message it names, each written again from the contracts' ABI and message format, and
//! the sender's other burns from the messenger's own events.

use ct_core::Chain;
use ct_providers::{ProviderError, Result};
use serde_json::{Value, json};
use sha3::{Digest, Keccak256};

use super::super::facts::{BurnsAsked, CctpFact, DepositFact, MintFact, hex_u128};
use super::EthRpc;
use super::bridges::{Log, addr, bytes_at, hx, is, num, parse, word};
use super::infura::LOG_BLOCKS;

/// keccak256 of `DepositForBurn(uint64,address,uint256,address,bytes32,uint32,bytes32,bytes32)`.
const BURN_1: &str = "2fa9ca894982930190727e75500a97d8dc500233a5065e0f3126c48fbe0343c0";
/// keccak256 of `DepositForBurn(address,uint256,address,bytes32,uint32,bytes32,bytes32,uint256,uint32,bytes)`.
const BURN_2: &str = "0c8c1cbdc5190613ebd485511d4e2812cfa45eecb79d845893331fedad5130a5";
/// keccak256 of `MintAndWithdraw(address,uint256,address)`.
const MINT_1: &str = "1b2a7ff080b8cb6ff436ce0372e399692bbfb6d4ae5766fd8d58a7b8cc6142e6";
/// keccak256 of `MintAndWithdraw(address,uint256,address,uint256)`.
const MINT_2: &str = "50c55e915134d457debfa58eb6f4342956f8b0616d51a89a3659360178e1ab63";
/// keccak256 of `MessageReceived(address,uint32,uint64,bytes32,bytes)`.
const MESSAGE_1: &str = "58200b4c34ae05ee816d710053fff3fb75af4395915d3d2a771b24aa10e3cc5d";
/// keccak256 of `MessageReceived(address,uint32,bytes32,bytes32,uint32,bytes)`.
const MESSAGE_2: &str = "ff48c13eda96b1cceacc6b9edeedc9e9db9d6226afbc30146b720c19d3addb1c";

/// Circle's TokenMessenger and MessageTransmitter (its documentation), version 2: the same on
/// every chain.
const SECOND: (&str, &str) = (
    "28b5a0e9c621a5badaa536219b3a228c8168cf5d",
    "81d40f21f12a8f0e3252bccb954d722d4c464b64",
);

/// A chain CCTP serves that this verifier reads: Circle's number of it, version 1's
/// TokenMessenger and MessageTransmitter there, and its USDC.
struct Place {
    chain: Chain,
    domain: u32,
    first: (&'static str, &'static str),
    usdc: &'static str,
}

const PLACES: [Place; 4] = [
    Place {
        chain: Chain::Ethereum,
        domain: 0,
        first: (
            "bd3fa81b58ba92a82136038b25adec7066af3155",
            "0a992d191deec32afe36203ad87d7d289a738f81",
        ),
        usdc: "a0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
    },
    Place {
        chain: Chain::Optimism,
        domain: 2,
        first: (
            "2b4069517957735be00cee0fadae88a26365528f",
            "4d41f22c5a0e5c74090899e5a8fb597a8842b3e8",
        ),
        usdc: "0b2c639c533813f4aa9d7837caf62653d097ff85",
    },
    Place {
        chain: Chain::Arbitrum,
        domain: 3,
        first: (
            "19330d10d9cc8751218eaf51e8885d058642e08a",
            "c30362313fbba5cf9163f0bb16a0e01f01a896ca",
        ),
        usdc: "af88d065e77c8cc2239327c5edb3a432268e5831",
    },
    Place {
        chain: Chain::Base,
        domain: 6,
        first: (
            "1682ae6375c4e4a97e4b583bc394c861a46d8962",
            "ad09780d193884d503182ad4588450c416d6f9d4",
        ),
        usdc: "833589fcd6edb6e08f4c7c32d4f71b54bda02913",
    },
];

impl Place {
    fn of(chain: Chain) -> Option<&'static Place> {
        PLACES.iter().find(|p| p.chain == chain)
    }

    fn messenger(&self, version: u8) -> &'static str {
        if version == 1 { self.first.0 } else { SECOND.0 }
    }

    fn transmitter(&self, version: u8) -> &'static str {
        if version == 1 { self.first.1 } else { SECOND.1 }
    }
}

/// Circle's number of `chain`.
pub(crate) fn domain_of(chain: Chain) -> Option<u32> {
    Place::of(chain).map(|p| p.domain)
}

/// Domains whose accounts fill the 32-byte word (Noble, Solana, Sui, Aptos, Starknet, Stellar).
fn long_account(domain: u32) -> bool {
    matches!(domain, 4 | 5 | 8 | 9 | 25 | 27)
}

fn hook(b: &[u8]) -> Option<(u64, String)> {
    (!b.is_empty()).then(|| (b.len() as u64, hx(&Keccak256::digest(b))))
}

fn small(w: &[u8]) -> Option<u32> {
    u32::try_from(num(w)?).ok()
}

/// The USDC burns Circle's contracts on `chain` record in a receipt, whose block is of `time`.
pub(crate) fn burns(chain: Chain, logs: &[Value], time: u64) -> Vec<DepositFact> {
    let Some(p) = Place::of(chain) else {
        return Vec::new();
    };
    logs.iter()
        .filter_map(parse)
        .filter_map(|l| burn(p, &l, time))
        .collect()
}

fn burn(p: &Place, l: &Log, time: u64) -> Option<DepositFact> {
    let t = &l.topics;
    let first = is(t.first()?, BURN_1);
    if !(first || is(&t[0], BURN_2)) || t.len() != 4 {
        return None;
    }
    let version = if first { 1 } else { 2 };
    if hex::encode(l.address) != p.messenger(version) {
        return None;
    }
    let d = &l.data;
    let amount = num(word(d, 0)?).filter(|a| *a > 0)?;
    let to = word(d, 1)?;
    let domain = small(word(d, 2)?)?;
    let (token, depositor, cctp) = if first {
        if d.len() != 160 {
            return None;
        }
        let nonce = u64::try_from(num(&t[1])?).ok()?;
        (&t[2], &t[3], (Some(nonce), 0, 0, None))
    } else {
        let carried = hook(bytes_at(d, 6)?);
        (
            &t[1],
            &t[2],
            (None, num(word(d, 5)?)?, small(&t[3])?, carried),
        )
    };
    let recipient = match addr(to) {
        Some(a) if !long_account(domain) => hx(&a),
        _ => hx(to),
    };
    let (nonce, max_fee, min_finality, hook) = cctp;
    Some(DepositFact {
        index: l.index,
        contract: hx(&l.address),
        relay: None,
        depositor: Some(hx(&addr(depositor)?)),
        recipient,
        token: Some(hx(&addr(token)?)),
        remote_token: None,
        amount,
        fee: None,
        fee_unstated: false,
        refund_to: None,
        withdrawal: None,
        chain_id: Some(u64::from(domain)),
        chain_contract: None,
        asks_swap: false,
        swap: None,
        wormhole_numbering: false,
        wormhole: None,
        cctp: Some(CctpFact {
            version,
            nonce,
            from_domain: p.domain,
            max_fee,
            min_finality,
            hook,
            time,
        }),
    })
}

/// The mint of USDC whose record is log `index` of a receipt on `chain`, with the message it
/// was made for: the messenger's `MintAndWithdraw` and the transmitter's next `MessageReceived`,
/// no other mint of the messenger's between them; the token minted is the chain's USDC and the
/// amount the message's less its fee.
pub(crate) fn mint(
    chain: Chain,
    logs: &[Value],
    index: u32,
) -> std::result::Result<MintFact, String> {
    let p = Place::of(chain).ok_or("CCTP is not read there")?;
    let logs: Vec<Log> = logs.iter().filter_map(parse).collect();
    let at = logs
        .iter()
        .position(|l| l.index == index)
        .ok_or_else(|| format!("log {index} is not in the receipt"))?;
    let l = &logs[at];
    let sig = l.topics.first().ok_or("the log names no event")?;
    let version = match (is(sig, MINT_1), is(sig, MINT_2)) {
        (true, _) => 1,
        (_, true) => 2,
        _ => return Err(format!("log {index} is not a CCTP mint")),
    };
    if hex::encode(l.address) != p.messenger(version) || l.topics.len() != 3 {
        return Err(format!("log {index} is not by Circle's TokenMessenger"));
    }
    let (mint_sig, message_sig) = if version == 1 {
        (MINT_1, MESSAGE_1)
    } else {
        (MINT_2, MESSAGE_2)
    };
    let message = logs[at + 1..]
        .iter()
        .find(|m| {
            let by = hex::encode(m.address);
            m.topics.first().is_some_and(|s| {
                (is(s, message_sig) && by == p.transmitter(version))
                    || (is(s, mint_sig) && by == p.messenger(version))
            })
        })
        .filter(|m| is(&m.topics[0], message_sig))
        .ok_or_else(|| format!("no message of Circle's follows the mint at log {index}"))?;
    let broken = || format!("the message after log {index} is not in Circle's format");
    let fact = received(p, version, l, message).ok_or_else(broken)?;
    let (to, token) = (addr(&l.topics[1]), addr(&l.topics[2]));
    if to.map(|a| hx(&a)).as_deref() != Some(fact.recipient.as_str())
        || token.map(hex::encode).as_deref() != Some(p.usdc)
        || fact.minted.checked_add(fact.fee) != Some(fact.amount)
    {
        return Err(format!(
            "the mint at log {index} does not pay what its message says"
        ));
    }
    Ok(fact)
}

fn received(p: &Place, version: u8, mint: &Log, l: &Log) -> Option<MintFact> {
    let d = &l.data;
    let source = small(word(d, 0)?)?;
    let from = PLACES.iter().find(|x| x.domain == source)?;
    if hex::encode(addr(word(d, 1)?)?) != from.messenger(version) {
        return None;
    }
    let body = bytes_at(d, 2)?;
    let (head, rest) = body.split_at_checked(4)?;
    if head != [0, 0, 0, version - 1] || (version == 1 && rest.len() != 128) {
        return None;
    }
    let name = |i: usize| Some(hx(&addr(word(rest, i)?)?));
    // Version 2: the largest fee, the fee, an expiry block, then the bytes carried.
    let (max_fee, fee, hook) = if version == 1 {
        (0, 0, None)
    } else {
        let stated = num(word(&mint.data, 1)?)?;
        let fee = num(word(rest, 5)?)?;
        if stated != fee {
            return None;
        }
        (num(word(rest, 4)?)?, fee, hook(rest.get(224..)?))
    };
    let nonce = &l.topics.get(2)?;
    Some(MintFact {
        to_domain: p.domain,
        version,
        nonce: if version == 1 {
            num(&nonce[..])?.to_string()
        } else {
            hx(&nonce[..])
        },
        from_domain: source,
        token: name(0)?,
        recipient: name(1)?,
        amount: num(word(rest, 2)?)?,
        depositor: name(3)?,
        max_fee,
        fee,
        hook,
        minted: num(word(&mint.data, 0)?)?,
    })
}

/// The most queries the sender's burns may take: about twenty days on Arbitrum One.
const MAX_QUERIES: u64 = 700;

/// Blocks a day and the least seconds between two blocks (as a fraction), per chain: how far
/// back and on the sender's burns are read. Wide of the mark is only more blocks read.
fn pace(chain: Chain) -> (u64, u64) {
    match chain {
        Chain::Ethereum => (7_200, 1),
        Chain::Arbitrum => (345_600, 10),
        _ => (43_200, 1),
    }
}

impl EthRpc {
    /// The burns `asked` for (see [`super::super::facts::FactSource::cctp_burns_like`]).
    pub(super) async fn burns_like(&self, asked: &BurnsAsked<'_>) -> Result<usize> {
        let p = Place::of(self.chain)
            .ok_or_else(|| ProviderError::Unsupported(format!("{}: CCTP", self.name)))?;
        let (d, c) = (asked.burn, asked.burn.cctp.as_ref());
        let c = c.ok_or_else(|| self.bad("not a CCTP burn"))?;
        let (day, a_second) = pace(self.chain);
        let on = asked.until.saturating_sub(c.time).saturating_add(60) * a_second;
        let tip = self.call("eth_blockNumber", json!([])).await?;
        let tip = tip
            .as_str()
            .and_then(hex_u128)
            .and_then(|n| u64::try_from(n).ok())
            .ok_or_else(|| self.bad(format!("block number {tip}")))?;
        let (from, to) = (
            asked.block.saturating_sub(day),
            asked.block.saturating_add(on).min(tip),
        );
        if to.saturating_sub(from) / LOG_BLOCKS > MAX_QUERIES {
            return Err(ProviderError::Unsupported(format!(
                "{}: the sender's burns in blocks {from} to {to}, too many to search",
                self.name
            )));
        }
        let word = |a: &Option<String>| {
            format!(
                "0x{:0>64}",
                a.as_deref().unwrap_or_default().trim_start_matches("0x")
            )
        };
        let (token, depositor) = (word(&d.token), word(&d.depositor));
        let topics = if c.version == 1 {
            json!([format!("0x{BURN_1}"), null, token, depositor])
        } else {
            json!([format!("0x{BURN_2}"), token, depositor])
        };
        let messenger = format!("0x{}", p.messenger(c.version));
        let mut same = 0;
        let mut lo = from;
        while lo <= to {
            let hi = (lo + LOG_BLOCKS - 1).min(to);
            for l in self.logs(&messenger, &topics, lo, hi).await? {
                let Some(b) = parse(&l).and_then(|l| burn(p, &l, c.time)) else {
                    continue;
                };
                if !b.says_what(d) {
                    continue;
                }
                let block = l["blockNumber"].as_str().and_then(hex_u128);
                let block = block.ok_or_else(|| self.bad("a log without its block"))? as u64;
                // Burned after the mint: it cannot be the one minted.
                if block > asked.block && self.time_of(block).await? > asked.until {
                    continue;
                }
                same += 1;
            }
            lo = hi + 1;
        }
        Ok(same)
    }

    async fn time_of(&self, block: u64) -> Result<u64> {
        let b = self
            .call(
                "eth_getBlockByNumber",
                json!([format!("0x{block:x}"), false]),
            )
            .await?;
        b["timestamp"]
            .as_str()
            .and_then(hex_u128)
            .and_then(|t| u64::try_from(t).ok())
            .ok_or_else(|| self.bad(format!("block {block}: time {}", b["timestamp"])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_by_their_signatures() {
        for (topic, sig) in [
            (
                BURN_1,
                "DepositForBurn(uint64,address,uint256,address,bytes32,uint32,bytes32,bytes32)",
            ),
            (
                BURN_2,
                "DepositForBurn(address,uint256,address,bytes32,uint32,bytes32,bytes32,uint256,uint32,bytes)",
            ),
            (MINT_1, "MintAndWithdraw(address,uint256,address)"),
            (MINT_2, "MintAndWithdraw(address,uint256,address,uint256)"),
            (
                MESSAGE_1,
                "MessageReceived(address,uint32,uint64,bytes32,bytes)",
            ),
            (
                MESSAGE_2,
                "MessageReceived(address,uint32,bytes32,bytes32,uint32,bytes)",
            ),
        ] {
            assert_eq!(topic, hex::encode(Keccak256::digest(sig.as_bytes())));
        }
    }
}

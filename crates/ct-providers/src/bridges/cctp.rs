//! Circle's CCTP for USDC (ADR-0116): what a chain's own contracts record when USDC is burned
//! there to be minted on another chain (`DepositForBurn`) and when it is minted
//! (`MintAndWithdraw` with `MessageReceived`), versions 1 and 2.
//!
//! Only Circle's listed contracts are read. A mint is a burn's when the message it names says
//! what the burn's record says: the chain, token, depositor, recipient and amount, and in
//! version 1 the message's number, in version 2 the largest fee and the bytes carried (version
//! 2 numbers its messages off the chain).

use ct_core::{
    Address, BridgeDeposit, BridgeProtocol, CctpMessage, Chain, ChainNumbering, DepositFee,
    ToChain, WormholePayload, cctp_domain,
};
use serde_json::Value;

use super::{data_bytes, dynamic_bytes, hex_address, hex32, keccak, topics, u128_of, word_u128};
use crate::evm::{hex_u64, word_address};

/// Version 1: `DepositForBurn(uint64 indexed nonce, address indexed burnToken, uint256 amount,
/// address indexed depositor, bytes32 mintRecipient, uint32 destinationDomain, bytes32
/// destinationTokenMessenger, bytes32 destinationCaller)`.
pub(crate) const BURN_V1: &str = super::hop::DEPOSIT_FOR_BURN;
/// Version 2: `DepositForBurn(address indexed burnToken, uint256 amount, address indexed
/// depositor, bytes32 mintRecipient, uint32 destinationDomain, bytes32
/// destinationTokenMessenger, bytes32 destinationCaller, uint256 maxFee, uint32 indexed
/// minFinalityThreshold, bytes hookData)`.
pub(crate) const BURN_V2: &str =
    "0x0c8c1cbdc5190613ebd485511d4e2812cfa45eecb79d845893331fedad5130a5";
/// Version 1: `MintAndWithdraw(address indexed mintRecipient, uint256 amount, address indexed
/// mintToken)`.
pub(crate) const MINT_V1: &str =
    "0x1b2a7ff080b8cb6ff436ce0372e399692bbfb6d4ae5766fd8d58a7b8cc6142e6";
/// Version 2: `MintAndWithdraw(address indexed mintRecipient, uint256 amount, address indexed
/// mintToken, uint256 feeCollected)`.
pub(crate) const MINT_V2: &str =
    "0x50c55e915134d457debfa58eb6f4342956f8b0616d51a89a3659360178e1ab63";
/// Version 1: `MessageReceived(address indexed caller, uint32 sourceDomain, uint64 indexed
/// nonce, bytes32 sender, bytes messageBody)`.
pub(crate) const RECEIVED_V1: &str =
    "0x58200b4c34ae05ee816d710053fff3fb75af4395915d3d2a771b24aa10e3cc5d";
/// Version 2: `MessageReceived(address indexed caller, uint32 sourceDomain, bytes32 indexed
/// nonce, bytes32 sender, uint32 indexed finalityThresholdExecuted, bytes messageBody)`.
pub(crate) const RECEIVED_V2: &str =
    "0xff48c13eda96b1cceacc6b9edeedc9e9db9d6226afbc30146b720c19d3addb1c";

/// Circle's contracts of one version on one chain, and the chain's own USDC (Circle's
/// documentation: "EVM Smart Contracts" of each version, "USDC Contract Addresses"),
/// lowercase.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Contracts {
    pub messenger: &'static str,
    pub transmitter: &'static str,
    pub minter: &'static str,
}

const V2: Contracts = Contracts {
    messenger: "0x28b5a0e9c621a5badaa536219b3a228c8168cf5d",
    transmitter: "0x81d40f21f12a8f0e3252bccb954d722d4c464b64",
    minter: "0xfd78ee919681417d192449715b2594ab58f5d002",
};

/// Circle's contracts of `version` on `chain`.
pub(crate) fn contracts(chain: Chain, version: u8) -> Option<Contracts> {
    if version == 2 {
        return cctp_domain(chain).map(|_| V2);
    }
    Some(match chain {
        Chain::Ethereum => Contracts {
            messenger: "0xbd3fa81b58ba92a82136038b25adec7066af3155",
            transmitter: "0x0a992d191deec32afe36203ad87d7d289a738f81",
            minter: "0xc4922d64a24675e16e1586e3e3aa56c06fabe907",
        },
        Chain::Optimism => Contracts {
            messenger: "0x2b4069517957735be00cee0fadae88a26365528f",
            transmitter: "0x4d41f22c5a0e5c74090899e5a8fb597a8842b3e8",
            minter: "0x33e76c5c31cb928dc6fe6487ab3b2c0769b1a1e3",
        },
        Chain::Arbitrum => Contracts {
            messenger: "0x19330d10d9cc8751218eaf51e8885d058642e08a",
            transmitter: "0xc30362313fbba5cf9163f0bb16a0e01f01a896ca",
            minter: "0xe7ed1fa7f45d05c508232aa32649d89b73b8ba48",
        },
        Chain::Base => Contracts {
            messenger: "0x1682ae6375c4e4a97e4b583bc394c861a46d8962",
            transmitter: "0xad09780d193884d503182ad4588450c416d6f9d4",
            minter: "0xe45b133ddc64be80252b0e9c75a8e74ef280eed6",
        },
        _ => return None,
    })
}

/// The chain's own USDC, which CCTP burns and mints there, lowercase.
pub(crate) fn usdc(chain: Chain) -> Option<&'static str> {
    Some(match chain {
        Chain::Ethereum => "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
        Chain::Optimism => "0x0b2c639c533813f4aa9d7837caf62653d097ff85",
        Chain::Arbitrum => "0xaf88d065e77c8cc2239327c5edb3a432268e5831",
        Chain::Base => "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913",
        _ => return None,
    })
}

/// Domains whose accounts are not 20-byte addresses: a recipient there is kept as its 32-byte
/// word (Noble, Solana, Sui, Aptos, Starknet, Stellar).
const LONG_ACCOUNTS: [u128; 6] = [4, 5, 8, 9, 25, 27];

fn emitted_by(l: &Value, contract: &str) -> bool {
    l["address"]
        .as_str()
        .is_some_and(|a| a.eq_ignore_ascii_case(contract))
}

fn index_of(l: &Value) -> Option<u32> {
    hex_u64(&l["logIndex"]).and_then(|i| u32::try_from(i).ok())
}

/// The burns CCTP's listed contracts on `chain` record in a receipt's logs, in log order.
/// `time`: the block's.
pub(crate) fn burns(chain: Chain, logs: &[Value], time: u64) -> Vec<BridgeDeposit> {
    logs.iter()
        .filter(|l| l["removed"].as_bool() != Some(true))
        .filter_map(|l| burn(chain, l, time))
        .collect()
}

fn burn(chain: Chain, l: &Value, time: u64) -> Option<BridgeDeposit> {
    let from_domain = cctp_domain(chain)?;
    let t = topics(l);
    let version = match t.first()?.to_ascii_lowercase().as_str() {
        BURN_V1 => 1,
        BURN_V2 => 2,
        _ => return None,
    };
    if t.len() != 4 || !emitted_by(l, contracts(chain, version)?.messenger) {
        return None;
    }
    let data = data_bytes(l)?;
    let word = |i: usize| data.get(i * 32..i * 32 + 32);
    let small = |w: &[u8]| u128_of(w).and_then(|v| u32::try_from(v).ok());
    // amount, mintRecipient, destinationDomain, destinationTokenMessenger, destinationCaller;
    // version 2 adds maxFee and the hook's bytes.
    let amount = u128_of(word(0)?).filter(|a| *a > 0)?;
    let recipient: [u8; 32] = word(1)?.try_into().ok()?;
    let domain = u128::from(small(word(2)?)?);
    let (token, depositor, message) = if version == 1 {
        if data.len() != 5 * 32 {
            return None;
        }
        let message = CctpMessage {
            version,
            nonce: Some(u64::try_from(word_u128(t[1])?).ok()?),
            from_domain,
            max_fee: 0,
            min_finality: 0,
            hook: None,
            time,
        };
        (t[2], t[3], message)
    } else {
        let hook = dynamic_bytes(&data, 6)?;
        let message = CctpMessage {
            version,
            nonce: None,
            from_domain,
            max_fee: u128_of(word(5)?)?,
            min_finality: u32::try_from(word_u128(t[3])?).ok()?,
            hook: hook_of(hook),
            time,
        };
        (t[1], t[2], message)
    };
    let evm = recipient[..12].iter().all(|b| *b == 0) && !LONG_ACCOUNTS.contains(&domain);
    Some(BridgeDeposit {
        index: index_of(l)?,
        protocol: BridgeProtocol::Cctp,
        contract: Address::parse(chain, l["address"].as_str()?).ok()?,
        relay: None,
        depositor: Some(word_address(chain, depositor)?),
        recipient: if evm {
            format!("0x{}", hex::encode(&recipient[12..]))
        } else {
            hex32(&recipient)
        },
        token: Some(word_address(chain, token)?),
        remote_token: None,
        amount,
        fee: DepositFee::default(),
        arrival: None,
        withdrawal: None,
        to_chain: Some(ToChain {
            id: u64::try_from(domain).ok()?,
            numbering: ChainNumbering::Circle,
            contract: None,
        }),
        swap: None,
        wormhole: None,
        cctp: Some(message),
    })
}

fn hook_of(bytes: &[u8]) -> Option<WormholePayload> {
    (!bytes.is_empty()).then(|| WormholePayload {
        len: bytes.len() as u64,
        keccak: hex32(&keccak(bytes)),
    })
}

/// One mint CCTP's listed contracts record in a receipt, with the message it was made for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mint {
    /// `MintAndWithdraw`'s log index.
    pub index: u32,
    pub version: u8,
    pub from_domain: u32,
    /// Version 1, a decimal number; version 2, a 32-byte word.
    pub nonce: String,
    /// What was minted to the recipient, after the fee.
    pub amount: u128,
    pub fee: u128,
    /// The message's own fields.
    pub burn_token: String,
    pub recipient: String,
    pub burned: u128,
    pub depositor: String,
    pub max_fee: u128,
    pub hook: Option<WormholePayload>,
}

impl Mint {
    /// Whether this mint's message says what the burn `d` recorded.
    pub fn is_of(&self, d: &BridgeDeposit) -> bool {
        let Some(m) = &d.cctp else {
            return false;
        };
        self.version == m.version
            && self.from_domain == m.from_domain
            && m.nonce.is_none_or(|n| n.to_string() == self.nonce)
            && d.token.as_ref().map(hex_address).as_deref() == Some(self.burn_token.as_str())
            && d.depositor.as_ref().map(hex_address).as_deref() == Some(self.depositor.as_str())
            && d.recipient == self.recipient
            && d.amount == self.burned
            && m.max_fee == self.max_fee
            && m.hook == self.hook
    }
}

/// The mints of USDC CCTP's listed contracts on `chain` record in a receipt's logs, in log
/// order. The transmitter records each message after the messenger minted for it: a mint is
/// the message's when it is the only one since the message before.
pub(crate) fn mints(chain: Chain, logs: &[Value]) -> Vec<Mint> {
    let mut out = Vec::new();
    for version in [1, 2] {
        let Some(c) = contracts(chain, version) else {
            continue;
        };
        let mut since: Vec<&Value> = Vec::new();
        for l in logs {
            if l["removed"].as_bool() == Some(true) {
                continue;
            }
            let t = topics(l);
            let topic = t.first().map(|t| t.to_ascii_lowercase());
            let (mint, received) = if version == 1 {
                (MINT_V1, RECEIVED_V1)
            } else {
                (MINT_V2, RECEIVED_V2)
            };
            if topic.as_deref() == Some(mint) && emitted_by(l, c.messenger) {
                since.push(l);
            } else if topic.as_deref() == Some(received) && emitted_by(l, c.transmitter) {
                if let [one] = since.as_slice()
                    && let Some(m) = minted(chain, version, one, l)
                {
                    out.push(m);
                }
                since.clear();
            }
        }
    }
    out.sort_by_key(|m| m.index);
    out
}

/// The mint the event `mint` records for the message `received` names.
fn minted(chain: Chain, version: u8, mint: &Value, received: &Value) -> Option<Mint> {
    let (mt, rt) = (topics(mint), topics(received));
    let words = if version == 1 { 1 } else { 2 };
    let paid = data_bytes(mint)?;
    let data = data_bytes(received)?;
    if mt.len() != 3 || rt.len() != words + 2 || paid.len() != words * 32 {
        return None;
    }
    let from_domain = u32::try_from(u128_of(data.get(..32)?)?).ok()?;
    let sender = data.get(32..64)?;
    let body = dynamic_bytes(&data, 2)?;
    let at = |i: usize| body.get(4 + i * 32..4 + i * 32 + 32);
    let account = |w: &[u8]| {
        w[..12]
            .iter()
            .all(|b| *b == 0)
            .then(|| format!("0x{}", hex::encode(&w[12..])))
    };
    // The message comes from the messenger of the chain it says, where this app knows it.
    let source = ct_core::cctp_chain(u64::from(from_domain))?;
    if account(sender)? != contracts(source, version)?.messenger {
        return None;
    }
    // The body: its version (0 in version 1, 1 in version 2), token, recipient, amount, sender;
    // version 2 adds the largest fee, the fee, an expiry block and the hook's bytes.
    let expected = u32::from(version == 2);
    if body.get(..4)? != expected.to_be_bytes() || (version == 1 && body.len() != 132) {
        return None;
    }
    let (max_fee, fee, hook) = if version == 1 {
        (0, 0, None)
    } else {
        (
            u128_of(at(4)?)?,
            u128_of(at(5)?)?,
            hook_of(body.get(228..)?),
        )
    };
    let burned = u128_of(at(2)?)?;
    let amount = u128_of(paid.get(..32)?)?;
    let recipient = account(at(1)?)?;
    let stated = if version == 2 {
        u128_of(paid.get(32..64)?)?
    } else {
        0
    };
    // The mint pays the message's recipient the burned amount less the message's fee, in the
    // chain's own USDC.
    if word_address(chain, mt[1]).map(|a| hex_address(&a))? != recipient
        || word_address(chain, mt[2])
            .map(|a| hex_address(&a))
            .as_deref()
            != usdc(chain)
        || stated != fee
        || amount.checked_add(fee) != Some(burned)
    {
        return None;
    }
    Some(Mint {
        index: index_of(mint)?,
        version,
        from_domain,
        nonce: if version == 1 {
            word_u128(rt[2])?.to_string()
        } else {
            rt[2].to_ascii_lowercase()
        },
        amount,
        fee,
        burn_token: account(at(0)?)?,
        recipient,
        burned,
        depositor: account(at(3)?)?,
        max_fee,
        hook,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_are_the_events_signatures() {
        for (topic, sig) in [
            (
                BURN_V1,
                "DepositForBurn(uint64,address,uint256,address,bytes32,uint32,bytes32,bytes32)",
            ),
            (
                BURN_V2,
                "DepositForBurn(address,uint256,address,bytes32,uint32,bytes32,bytes32,uint256,uint32,bytes)",
            ),
            (MINT_V1, "MintAndWithdraw(address,uint256,address)"),
            (MINT_V2, "MintAndWithdraw(address,uint256,address,uint256)"),
            (
                RECEIVED_V1,
                "MessageReceived(address,uint32,uint64,bytes32,bytes)",
            ),
            (
                RECEIVED_V2,
                "MessageReceived(address,uint32,bytes32,bytes32,uint32,bytes)",
            ),
        ] {
            assert_eq!(topic, hex32(&keccak(sig.as_bytes())), "{sig}");
        }
    }
}

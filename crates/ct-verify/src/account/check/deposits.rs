//! Bridge deposits and withdrawals as the checker compares and words them.

use crate::account::facts::DepositFact;

/// A deposit the trace read, in the form a source gives it.
pub(crate) fn deposit_fact(d: &ct_core::BridgeDeposit) -> DepositFact {
    let lower = |a: &ct_core::Address| a.as_str().to_ascii_lowercase();
    DepositFact {
        index: d.index,
        contract: lower(&d.contract),
        relay: d.relay.as_ref().map(lower),
        depositor: d.depositor.as_ref().map(lower),
        recipient: d.recipient.to_ascii_lowercase(),
        token: d.token.as_ref().map(lower),
        remote_token: d.remote_token.as_ref().map(|t| t.to_ascii_lowercase()),
        amount: d.amount,
        fee: d.fee.stated,
        fee_unstated: d.fee.unstated,
        refund_to: d.fee.refund_to.as_ref().map(|r| r.to_ascii_lowercase()),
        withdrawal: d.withdrawal.as_ref().map(withdrawal_fact),
        chain_id: d.to_chain.as_ref().map(|c| c.id),
        chain_contract: d
            .to_chain
            .as_ref()
            .and_then(|c| c.contract.as_ref())
            .map(lower),
        asks_swap: d.protocol == ct_core::BridgeProtocol::SynapseAndSwap,
        swap: d.swap.as_ref().map(|s| crate::account::facts::SwapFact {
            indexes: s.indexes,
            min_out: s.min_out.clone(),
            deadline: s.deadline.clone(),
        }),
        wormhole_numbering: d
            .to_chain
            .as_ref()
            .is_some_and(|c| c.numbering == ct_core::ChainNumbering::Wormhole),
        wormhole: d
            .wormhole
            .as_ref()
            .map(|w| crate::account::facts::WormholeFact {
                sequence: w.sequence,
                with_payload: d.protocol == ct_core::BridgeProtocol::WormholeWithPayload,
                amount: w.amount,
                fee: w.fee,
                decimals: w.decimals,
                origin: w
                    .origin
                    .as_ref()
                    .map(|o| (o.chain, o.address.to_ascii_lowercase())),
                payload: w
                    .payload
                    .as_ref()
                    .map(|p| (p.len, p.keccak.to_ascii_lowercase())),
                message_fee: w.message_fee,
            }),
        // Stated only where the record names the chain in Circle's numbering, as its own does.
        cctp: d
            .cctp
            .as_ref()
            .filter(|_| {
                d.protocol == ct_core::BridgeProtocol::Cctp
                    && d.to_chain
                        .as_ref()
                        .is_some_and(|c| c.numbering == ct_core::ChainNumbering::Circle)
            })
            .map(|m| crate::account::facts::CctpFact {
                version: m.version,
                nonce: m.nonce,
                from_domain: m.from_domain,
                max_fee: m.max_fee,
                min_finality: m.min_finality,
                hook: m
                    .hook
                    .as_ref()
                    .map(|p| (p.len, p.keccak.to_ascii_lowercase())),
                time: m.time,
            }),
    }
}

pub(crate) fn withdrawal_fact(w: &ct_core::WithdrawalRef) -> crate::account::facts::WithdrawalFact {
    crate::account::facts::WithdrawalFact {
        contract: w.contract.to_ascii_lowercase(),
        id: w.id.to_ascii_lowercase(),
        message: w.message.as_ref().map(|m| m.to_ascii_lowercase()),
    }
}

pub(super) fn describe_deposit(d: &DepositFact) -> String {
    let what = match &d.withdrawal {
        Some(w) => format!(
            "a withdrawal (known on Ethereum to {} as {})",
            w.contract, w.id
        ),
        None => "a bridge deposit".into(),
    };
    let fee = match (d.fee, d.fee_unstated) {
        (Some(f), _) => format!(
            " (and a fee of {f}{})",
            d.refund_to
                .as_ref()
                .map(|r| format!(", unused refunded to {r}"))
                .unwrap_or_default()
        ),
        (None, true) => " (and a fee it does not state)".into(),
        (None, false) => String::new(),
    };
    let chain = match (d.chain_id, &d.chain_contract) {
        (Some(id), Some(c)) => format!(" into chain {id} (whose contract {c} names the recipient)"),
        (Some(id), None) => format!(" into chain {id}"),
        _ => String::new(),
    };
    let by = d
        .depositor
        .as_ref()
        .map(|a| format!(" by {a}"))
        .unwrap_or_else(|| " (no depositor named)".into());
    let chain = match &d.wormhole {
        Some(w) => format!(
            "{} in Wormhole's numbering; Wormhole message {}{}: {} and {} in its units at {} \
             decimals{}{}, the core's message fee {}",
            chain,
            w.sequence,
            if w.with_payload { " with payload" } else { "" },
            w.amount,
            w.fee,
            w.decimals,
            w.origin
                .as_ref()
                .map(|(c, a)| format!(", wrapped from chain {c} token {a}"))
                .unwrap_or_default(),
            w.payload
                .as_ref()
                .map(|(n, k)| format!(", payload of {n} bytes keccak {k}"))
                .unwrap_or_default(),
            w.message_fee
                .map(|f| f.to_string())
                .unwrap_or_else(|| "not read the same before and after the block".into())
        ),
        None if d.wormhole_numbering => format!("{chain} in Wormhole's numbering"),
        None => chain,
    };
    let chain = match &d.cctp {
        Some(c) => format!(
            "{chain} in Circle's numbering; CCTP version {} message from its chain {}{}: at most {} \
             kept, finality {}{}, burned at {}",
            c.version,
            c.from_domain,
            c.nonce.map(|n| format!(" number {n}")).unwrap_or_default(),
            c.max_fee,
            c.min_finality,
            c.hook
                .as_ref()
                .map(|(n, k)| format!(", {n} bytes carried keccak {k}"))
                .unwrap_or_default(),
            c.time
        ),
        None => chain,
    };
    format!(
        "{what} (log {}, contract {}) of {}{}{fee}{by} for {}{chain}",
        d.index,
        d.contract,
        d.amount,
        d.token
            .as_ref()
            .map(|t| format!(" of {t}"))
            .unwrap_or_default(),
        d.recipient
    )
}

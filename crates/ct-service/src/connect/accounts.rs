//! The comparison on Ethereum, its rollups and Tron (ADR-0115): who paid whom and whom several
//! of them paid. No sign that joins wallets has been measured there, so there are no groups
//! and no search further out; the answer says so.

use ct_core::{AccountSummary, Transfer};
use ct_heuristics::account::connect::{Dealings, dealings};
use ct_heuristics::account::{contract_wallet, service_from_account};
use ct_providers::AccountProvider;

use super::*;

/// Pages of an address's newest movements that are read.
const MAX_ACCOUNT_PAGES: usize = 4;

/// Addresses compared, on an account chain.
#[derive(Debug, Clone, Deserialize)]
pub struct AccountConnectRequest {
    pub chain: Chain,
    pub addresses: Vec<String>,
}

struct AccountHistory {
    summary: AccountSummary,
    transfers: Vec<Transfer>,
    whole: bool,
}

/// Transactions and token transfers, whichever are more: how busy an address is.
fn activity(s: &AccountSummary) -> u64 {
    s.tx_count.max(s.token_transfer_count)
}

async fn read(provider: &dyn AccountProvider, address: &Address) -> Result<AccountHistory> {
    let summary = provider.account(address).await?;
    let (mut transfers, mut cursor) = (Vec::new(), None);
    for _ in 0..MAX_ACCOUNT_PAGES {
        let page = provider.recent(address, cursor.as_deref()).await?;
        transfers.extend(page.transfers);
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    Ok(AccountHistory {
        summary,
        transfers,
        whole: cursor.is_none(),
    })
}

/// A sign that never joins: its wallets and transactions, with why it is Low.
fn weak(
    kind: LinkKind,
    wallets: &BTreeSet<&Address>,
    via: Option<&Address>,
    txs: &BTreeSet<&(u64, String)>,
    both_ways: bool,
) -> ConnectLinkView {
    ConnectLinkView {
        kind,
        wallets: names(wallets),
        via: via.map(|a| a.to_string()),
        change: None,
        time: txs.first().map_or(0, |t| t.0),
        tx_count: txs.len() as u32,
        txids: txs.iter().take(MAX_TXIDS).map(|t| t.1.clone()).collect(),
        both_ways,
        claim: Claim::Inference {
            heuristic: kind.heuristic().into(),
            confidence: Confidence::Low,
            evidence: vec![signs::weak_evidence(kind, both_ways).into()],
        },
    }
}

/// Each two that paid each other, one way or both.
fn payments(met: &Dealings) -> Vec<ConnectLinkView> {
    let mut out = Vec::new();
    for ((from, to), txs) in &met.paid {
        let back = met.paid.get(&(to.clone(), from.clone()));
        if back.is_some() && from > to {
            continue; // told with the other direction
        }
        let all = txs.iter().chain(back.into_iter().flatten()).collect();
        let pair = BTreeSet::from([from, to]);
        out.push(weak(LinkKind::Paid, &pair, None, &all, back.is_some()));
    }
    out
}

/// What the wallets say of the addresses two or more of them dealt with.
async fn between(
    provider: &dyn AccountProvider,
    labels: &LabelIndex,
    met: &Dealings,
    run: &mut Run<'_>,
) -> Result<(Vec<ConnectLinkView>, Vec<ConnectSetAsideView>, u32)> {
    let mut users: BTreeMap<&Address, BTreeSet<&Address>> = BTreeMap::new();
    for (a, by) in &met.paid_out {
        users.entry(a).or_default().extend(by.keys());
    }
    for (a, of) in &met.paid_by {
        users.entry(a).or_default().extend(of);
    }
    let mut order: Vec<_> = users.into_iter().filter(|(_, u)| u.len() > 1).collect();
    order.sort_by_key(|(a, u)| (std::cmp::Reverse(u.len()), *a));

    let (mut links, mut aside, mut looked, mut left) = (Vec::new(), Vec::new(), 0, 0);
    for (a, used) in order {
        let (address, used_by) = (a.to_string(), names(&used));
        if let Some(l) = labels.lookup(a) {
            aside.push(ConnectSetAsideView::Named {
                address,
                entity: l.entity,
                used_by,
            });
            continue;
        }
        if looked == MAX_BETWEEN_LOOKED {
            left += 1;
            continue;
        }
        looked += 1;
        run.next(1)?;
        let s = provider.account(a).await?;
        if s.is_contract && !contract_wallet(&s) {
            aside.push(ConnectSetAsideView::Contract { address, used_by });
            continue;
        }
        if activity(&s) > CONNECT_QUIET_MAX_TXS {
            aside.push(ConnectSetAsideView::Busy {
                address,
                tx_count: activity(&s),
                used_by,
            });
            continue;
        }
        let paid = met.paid_out.get(a).filter(|by| by.len() > 1);
        if let Some(by) = paid {
            let txs = by.values().flatten().collect();
            let wallets = by.keys().collect();
            links.push(weak(
                LinkKind::SharedReceiver,
                &wallets,
                Some(a),
                &txs,
                false,
            ));
        }
        if let Some(of) = met.paid_by.get(a).filter(|of| of.len() > 1) {
            aside.push(ConnectSetAsideView::Payer {
                address,
                used_by: names(of),
            });
        }
    }
    Ok((links, aside, left))
}

pub async fn compare_accounts(
    provider: &dyn AccountProvider,
    labels: &LabelIndex,
    req: &AccountConnectRequest,
    progress: &mut (dyn FnMut(Progress) + Send),
    stop: &AtomicBool,
) -> Result<ConnectView> {
    let mut run = Run {
        stop,
        progress,
        done: 0,
    };
    let asked = parse(req.chain, &req.addresses)?;
    let mut histories = Vec::new();
    for (n, a) in asked.iter().enumerate() {
        run.next(asked.len() - n)?;
        histories.push((a.clone(), read(provider, a).await?));
    }
    let met = dealings(
        &asked.iter().cloned().collect(),
        histories.iter().flat_map(|(_, h)| &h.transfers),
    );
    let (shared, set_aside, not_looked_at) = between(provider, labels, &met, &mut run).await?;
    let mut links = payments(&met);
    links.extend(shared);
    Ok(ConnectView {
        chain: req.chain,
        answer: answer(&asked, &[], &links),
        groups: Vec::new(),
        links,
        waves: Vec::new(),
        set_aside,
        not_looked_at,
        search: None,
        source: provider.name().to_string(),
        addresses: histories
            .iter()
            .map(|(a, h)| ConnectAddressView {
                address: a.to_string(),
                asked: true,
                labels: labels.all(a).iter().map(|r| label_view(r)).collect(),
                tx_count: activity(&h.summary),
                at_least: h.summary.tx_count_at_least || h.summary.token_transfer_count_at_least,
                read: h.transfers.len() as u32,
                whole: h.whole,
                busy: service_from_account(&h.summary).is_some(),
                deposit: false,
            })
            .collect(),
    })
}

impl AppService {
    /// As [`AppService::btc_connect`] for Ethereum, the rollups and Tron: dealings only.
    pub async fn account_connect(
        &self,
        req: AccountConnectRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &AtomicBool,
    ) -> Result<ConnectView> {
        let provider = self.account_provider(req.chain)?;
        compare_accounts(provider, &self.labels(), &req, progress, stop).await
    }
}

#[cfg(test)]
mod tests {
    use ct_core::Asset;
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether};

    use super::*;

    async fn ask(provider: &MemoryAccount, of: &[u16]) -> ConnectView {
        let req = AccountConnectRequest {
            chain: Chain::Ethereum,
            addresses: of.iter().map(|n| eth(*n).to_string()).collect(),
        };
        let stop = AtomicBool::new(false);
        compare_accounts(provider, &LabelIndex::new(), &req, &mut |_| {}, &stop)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn dealings_are_listed_and_join_nobody() {
        let pay = |n: u32, from: u16, to: u16| {
            atx(
                n,
                n.into(),
                0,
                &eth(from),
                1,
                &[(eth(from), eth(to), ether(), 1_000)],
            )
        };
        let txs = vec![
            pay(1, 1, 2),
            pay(2, 2, 1),
            pay(3, 1, 9), // both pay a quiet address
            pay(4, 2, 9),
            pay(5, 8, 1), // one address pays both
            pay(6, 8, 2),
            pay(7, 1, 7), // a busy one, and a contract
            pay(8, 2, 7),
            pay(9, 1, 6),
            pay(10, 2, 6),
        ];
        let p = MemoryAccount::new(txs)
            .with_activity(&eth(7), 5_000, 0)
            .with_contract(&eth(6), None);
        let v = ask(&p, &[1, 2, 3]).await;
        assert_eq!(v.answer, ConnectAnswer::Weak);
        assert!(v.groups.is_empty() && v.search.is_none());
        let kinds: Vec<_> = v.links.iter().map(|l| (l.kind, l.both_ways)).collect();
        assert_eq!(
            kinds,
            [(LinkKind::Paid, true), (LinkKind::SharedReceiver, false)]
        );
        assert!(
            v.links
                .iter()
                .all(|l| l.claim.confidence() == Confidence::Low)
        );
        assert_eq!(v.links[1].via, Some(eth(9).to_string()));
        assert_eq!(v.set_aside.len(), 3);
        assert_eq!(ask(&p, &[1, 3]).await.answer, ConnectAnswer::NoneFound);
    }

    /// The demo's answer (`app/ui/fixtures/synthetic-eth_connect.json`), made by this code on a
    /// made-up chain: three wallets that paid each other and one shop.
    #[tokio::test]
    async fn the_demo_answer_is_this_codes() {
        let at = |n: u16| {
            let hex = format!(
                "{:040x}",
                0x9e37_79b9_7f4a_7c15_u128.pow(2).rotate_left(n.into())
            );
            Address::parse(Chain::Ethereum, &format!("0x{hex}")).unwrap()
        };
        let pay = |n: u32, from: u16, to: u16| {
            let moves = [(at(from), at(to), ether(), 50_000_000_000_000_000)];
            atx(n, n.into(), 0, &at(from), 1, &moves)
        };
        let txs = [
            pay(1, 1, 2),
            pay(2, 2, 1),
            pay(3, 1, 9),
            pay(4, 3, 9),
            pay(5, 1, 7),
            pay(6, 2, 7),
        ];
        let p = MemoryAccount::new(txs).with_activity(&at(7), 48_210, 0);
        let req = AccountConnectRequest {
            chain: Chain::Ethereum,
            addresses: (1..=3).map(|n| at(n).to_string()).collect(),
        };
        let stop = AtomicBool::new(false);
        let mut v = compare_accounts(&p, &LabelIndex::new(), &req, &mut |_| {}, &stop)
            .await
            .unwrap();
        v.source = "made-up".into();
        assert_eq!(v.answer, ConnectAnswer::Weak);
        let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/ui/fixtures/synthetic-eth_connect.json");
        if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        assert!(
            std::fs::read_to_string(&path).unwrap().replace('\r', "") == text,
            "the demo's answer is not what the code gives: run with CT_WRITE_UI_FIXTURES=1"
        );
    }

    #[tokio::test]
    async fn a_made_up_token_is_no_payment() {
        let fake = Asset::token(Chain::Ethereum, eth(99), "USDT", 6);
        let moves = [(eth(1), eth(2), fake, 1_000)];
        let p = MemoryAccount::new([atx(1, 1, 0, &eth(5), 1, &moves)]);
        assert_eq!(ask(&p, &[1, 2]).await.answer, ConnectAnswer::NoneFound);
    }
}

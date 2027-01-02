//! The comparison on Ethereum, its rollups and Tron (ADR-0115): who paid whom and whom several
//! of them paid. Only one key that signed for two accounts joins them, on Tron (ADR-0121); on
//! Ethereum the first ether is listed. There is no search further out; the answer says so.

use ct_core::{AccountSummary, OwnerRight, Transfer};
use ct_heuristics::account::connect::{
    Dealings, Signer, busy_giver, dealings, first_ether, one_key,
};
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
    payer: Option<&Address>,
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
        payer: payer.map(|p| p.to_string()),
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
        let payer = back.is_none().then_some(from);
        out.push(weak(
            LinkKind::Paid,
            &pair,
            None,
            &all,
            back.is_some(),
            payer,
        ));
    }
    out
}

/// Which of the others asked about has full control over `account`.
fn controlled<'a>(
    account: &'a Address,
    right: &'a OwnerRight,
    asked: &'a [Address],
) -> impl Iterator<Item = ConnectControlView> + 'a {
    asked
        .iter()
        .filter(move |a| *a != account && right.alone(a))
        .map(move |holder| ConnectControlView {
            holder: holder.to_string(),
            over: account.to_string(),
            own_key: right.alone(account),
        })
}

/// The accounts each key signed for, as signs. The transactions listed are the newest of each
/// account first, so that both sides of the proof are there.
fn key_links(signers: &[Signer]) -> Vec<ConnectLinkView> {
    signers
        .iter()
        .map(|(key, accounts)| {
            let mut newest: Vec<&(u64, String)> =
                accounts.values().filter_map(BTreeSet::last).collect();
            newest.sort();
            ConnectLinkView {
                kind: LinkKind::OneKey,
                wallets: names(accounts.keys()),
                via: Some(key.to_string()),
                change: None,
                time: newest[0].0,
                tx_count: accounts.values().map(|t| t.len() as u32).sum(),
                txids: newest.iter().map(|t| t.1.clone()).collect(),
                both_ways: false,
                payer: None,
                claim: Claim::Inference {
                    heuristic: LinkKind::OneKey.heuristic().into(),
                    confidence: LinkKind::OneKey.confidence(),
                    evidence: KEY_EVIDENCE.map(String::from).into(),
                },
            }
        })
        .collect()
}

/// What one key behind several accounts proves, and what it does not.
const KEY_EVIDENCE: [&str; 3] = [
    "the signatures on their transactions, checked here, were made by one key: whoever held it could move the funds of each at that time",
    "only transactions with one signature count, and only those that pay, call a contract or use the owner's right",
    "that is control, not a person: a service holds the keys of many customers, and a thief can take an owner's rights",
];

/// Accounts joined by keys that signed for them.
fn key_groups(
    asked: &[Address],
    signers: &[Signer],
    labels: &LabelIndex,
    busy: &BTreeSet<Address>,
) -> Vec<ConnectGroupView> {
    let mut sets: Vec<BTreeSet<&Address>> = Vec::new();
    for (_, accounts) in signers {
        let mut set: BTreeSet<&Address> = accounts.keys().collect();
        sets.retain(|s| {
            let apart = s.is_disjoint(&set);
            if !apart {
                set.extend(s);
            }
            apart
        });
        sets.push(set);
    }
    sets.sort_by_key(|s| (std::cmp::Reverse(s.len()), s.first().copied()));
    sets.into_iter()
        .map(|set| ConnectGroupView {
            members: names(asked.iter().filter(|a| set.contains(a))),
            between: Vec::new(),
            claim: Claim::Inference {
                heuristic: LinkKind::OneKey.heuristic().into(),
                confidence: LinkKind::OneKey.confidence(),
                evidence: KEY_EVIDENCE.map(String::from).into(),
            },
            maybe_service: set.iter().any(|a| {
                busy.contains(a) || labels.lookup(a).is_some_and(|l| l.category.is_endpoint())
            }),
            swept_into: None,
            emptied_among: None,
        })
        .collect()
}

/// Each wallet whose first ether another of them gave.
async fn first_ethers(
    provider: &dyn AccountProvider,
    labels: &LabelIndex,
    histories: &[(Address, AccountHistory)],
) -> Result<Vec<ConnectLinkView>> {
    let mut out = Vec::new();
    for (a, _) in histories {
        let page = provider.history(a, None, None).await?;
        let Some(first) = first_ether(a, &page.transfers) else {
            continue;
        };
        let giver = histories.iter().find(|(g, _)| *g == first.from);
        let Some((g, _)) = giver.filter(|(g, h)| {
            !busy_giver(&h.summary, &h.transfers)
                && labels.lookup(g).is_none_or(|l| !l.category.is_endpoint())
        }) else {
            continue;
        };
        let tx = (first.time, first.tx_hash.clone());
        let pair = BTreeSet::from([a, g]);
        let txs = BTreeSet::from([&tx]);
        out.push(weak(
            LinkKind::FirstEther,
            &pair,
            None,
            &txs,
            false,
            Some(g),
        ));
    }
    Ok(out)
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
        if let Some(entity) = labels.shown_name(a) {
            aside.push(ConnectSetAsideView::Named {
                address,
                entity,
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
                at_least: s.tx_count_at_least || s.token_transfer_count_at_least,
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
                None,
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
    let mut signed = BTreeMap::new();
    let (mut links, mut controls) = (Vec::new(), Vec::new());
    match req.chain {
        Chain::Tron => {
            for a in &asked {
                signed.insert(a.clone(), provider.signed_by(a).await?);
                if let Some(right) = provider.owner_right(a).await? {
                    controls.extend(controlled(a, &right, &asked));
                }
            }
        }
        // Measured on Ethereum itself only.
        Chain::Ethereum => links = first_ethers(provider, labels, &histories).await?,
        _ => {}
    }
    let signers = one_key(&signed);
    links.extend(key_links(&signers));
    links.extend(payments(&met));
    links.extend(shared);
    let busy = histories
        .iter()
        .filter(|(_, h)| service_from_account(&h.summary).is_some())
        .map(|(a, _)| a.clone())
        .collect();
    let groups = key_groups(&asked, &signers, labels, &busy);
    Ok(ConnectView {
        chain: req.chain,
        answer: answer(&asked, &groups, &links),
        groups,
        controls,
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
    /// As [`AppService::btc_connect`] for Ethereum, the rollups and Tron: dealings, and on Tron
    /// one key behind two accounts.
    pub async fn account_connect(
        &self,
        req: AccountConnectRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &AtomicBool,
    ) -> Result<ConnectView> {
        let _work = self.work();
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
            [
                (LinkKind::FirstEther, false),
                (LinkKind::Paid, true),
                (LinkKind::SharedReceiver, false)
            ]
        );
        assert!(
            v.links
                .iter()
                .all(|l| l.claim.confidence() == Confidence::Low)
        );
        assert_eq!(v.links[2].via, Some(eth(9).to_string()));
        assert_eq!(v.set_aside.len(), 3);
        assert_eq!(ask(&p, &[1, 3]).await.answer, ConnectAnswer::NoneFound);
    }

    #[tokio::test]
    async fn one_key_joins_two_accounts_on_tron_and_only_them() {
        let tron = |n: u8| Address::tron_from_hex(&format!("41{n:040x}")).unwrap();
        let by = |n: u32, key: u8| ct_core::SignedTx {
            time: n.into(),
            tx_hash: format!("{n:064x}"),
            key: tron(key),
        };
        let mut p = MemoryAccount::new([]).with_chain(Chain::Tron);
        p.signed = std::collections::HashMap::from([
            (tron(1), vec![by(9, 1), by(2, 1)]),
            (tron(2), vec![by(7, 1)]),
            (tron(3), vec![by(8, 3)]),
        ]);
        let ask = async |of: &[u8], labels: &LabelIndex| {
            let req = AccountConnectRequest {
                chain: Chain::Tron,
                addresses: of.iter().map(|n| tron(*n).to_string()).collect(),
            };
            let stop = AtomicBool::new(false);
            compare_accounts(&p, labels, &req, &mut |_| {}, &stop)
                .await
                .unwrap()
        };
        let v = ask(&[1, 2, 3], &LabelIndex::new()).await;
        assert_eq!(v.answer, ConnectAnswer::Some);
        assert_eq!(v.groups.len(), 1);
        assert_eq!(v.groups[0].members, names([tron(1), tron(2)]));
        let l = &v.links[0];
        assert_eq!(l.kind, LinkKind::OneKey);
        assert_eq!(l.via, Some(tron(1).to_string()));
        // A transaction of each account is there to be looked up.
        assert_eq!((l.tx_count, l.txids.len()), (3, 2));
        assert_eq!(l.txids[0], by(7, 1).tx_hash);
        assert_eq!(
            ask(&[1, 2], &LabelIndex::new()).await.answer,
            ConnectAnswer::All
        );
        assert_eq!(
            ask(&[2, 3], &LabelIndex::new()).await.answer,
            ConnectAnswer::NoneFound
        );
    }

    #[tokio::test]
    async fn full_control_is_stated_and_joins_nobody() {
        let tron = |n: u8| Address::tron_from_hex(&format!("41{n:040x}")).unwrap();
        let mut p = MemoryAccount::new([]).with_chain(Chain::Tron);
        let mut hold = |of: u8, threshold, keys: &[(u8, u64)]| {
            let keys = keys.iter().map(|(k, w)| (tron(*k), *w)).collect();
            p.owners.insert(tron(of), OwnerRight { threshold, keys });
        };
        hold(1, 3, &[(1, 1), (2, 3)]); // handed over whole
        hold(2, 1, &[(2, 1)]);
        hold(3, 1, &[(3, 1), (2, 1)]); // either can
        hold(4, 2, &[(4, 1), (2, 1)]); // only both together
        hold(5, 1, &[(9, 1)]); // a key nobody asked about
        let req = AccountConnectRequest {
            chain: Chain::Tron,
            addresses: (1..=5).map(|n| tron(n).to_string()).collect(),
        };
        let stop = AtomicBool::new(false);
        let v = compare_accounts(&p, &LabelIndex::new(), &req, &mut |_| {}, &stop)
            .await
            .unwrap();
        let of = |over: u8, own_key| ConnectControlView {
            holder: tron(2).to_string(),
            over: tron(over).to_string(),
            own_key,
        };
        assert_eq!(v.controls, [of(1, false), of(3, true)]);
        assert_eq!(v.answer, ConnectAnswer::NoneFound);
        assert!(v.groups.is_empty() && v.links.is_empty());
    }

    #[test]
    fn keys_that_meet_at_one_account_make_one_group() {
        let signer = |key: u16, of: &[u16]| -> Signer {
            let txs = |n: &u16| (eth(*n), BTreeSet::from([(1, format!("{key}{n}"))]));
            (eth(key), of.iter().map(txs).collect())
        };
        let asked: Vec<Address> = (1..=6).map(eth).collect();
        let signers = [
            signer(20, &[1, 2]),
            signer(21, &[4, 5]),
            signer(22, &[2, 3]),
        ];
        let busy = BTreeSet::from([eth(5)]);
        let groups = key_groups(&asked, &signers, &LabelIndex::new(), &busy);
        let sizes: Vec<_> = groups.iter().map(|g| g.members.len()).collect();
        assert_eq!(sizes, [3, 2]);
        assert_eq!(groups[0].members, names([eth(1), eth(2), eth(3)]));
        assert!(!groups[0].maybe_service && groups[1].maybe_service);
    }

    #[tokio::test]
    async fn the_first_ether_is_listed_and_joins_nobody() {
        let pay = |n: u32, from: u16, to: u16| {
            let moves = [(eth(from), eth(to), ether(), 1_000)];
            atx(n, n.into(), 0, &eth(from), 1, &moves)
        };
        let of = |txs: Vec<ct_core::AccountTx>| MemoryAccount::new(txs);
        let first = |v: &ConnectView| {
            let l = v.links.iter().find(|l| l.kind == LinkKind::FirstEther)?;
            Some((l.txids.clone(), l.claim.confidence()))
        };
        let v = ask(&of(vec![pay(1, 1, 2), pay(2, 2, 1)]), &[1, 2]).await;
        assert_eq!(v.answer, ConnectAnswer::Weak);
        assert!(v.groups.is_empty());
        let (txids, level) = first(&v).unwrap();
        assert_eq!((txids, level), (vec![pay(1, 1, 2).hash], Confidence::Low));
        // Somebody else opened it.
        let v = ask(&of(vec![pay(1, 9, 2), pay(2, 1, 2)]), &[1, 2]).await;
        assert_eq!(first(&v), None);
        // A wallet that opens many.
        let busy = of(vec![pay(1, 1, 2)]).with_activity(&eth(1), 5_000, 0);
        assert_eq!(first(&ask(&busy, &[1, 2]).await), None);
        // Not looked for on a rollup, where it was not measured.
        let rollup = of(vec![pay(1, 1, 2)]).with_chain(Chain::Base);
        let req = AccountConnectRequest {
            chain: Chain::Base,
            addresses: [1, 2].map(|n| eth(n).to_string()).to_vec(),
        };
        let stop = AtomicBool::new(false);
        let v = compare_accounts(&rollup, &LabelIndex::new(), &req, &mut |_| {}, &stop).await;
        assert!(v.is_ok_and(|v| first(&v).is_none()));
    }

    /// The demo's answers (`app/ui/fixtures/synthetic-{eth,tron}_connect.json`), made by this code on a
    /// made-up chain: three wallets that paid each other and one shop; on Tron one holds another.
    #[tokio::test]
    async fn the_demo_answers_are_this_codes() {
        for (chain, name) in [(Chain::Ethereum, "eth"), (Chain::Tron, "tron")] {
            let at = |n: u16| {
                let hex = format!(
                    "{:040x}",
                    0x9e37_79b9_7f4a_7c15_u128.pow(2).rotate_left(n.into())
                );
                match chain {
                    Chain::Tron => Address::tron_from_hex(&format!("41{hex}")).unwrap(),
                    _ => Address::parse(chain, &format!("0x{hex}")).unwrap(),
                }
            };
            let coin = Asset::native(chain);
            // 0.05 ether, 50 TRX.
            let paid = 50
                * 10_u128.pow(u32::from(coin.decimals) - 3)
                * if chain == Chain::Tron { 1_000 } else { 1 };
            let pay = |n: u32, from: u16, to: u16| {
                let moves = [(at(from), at(to), coin.clone(), paid)];
                let mut tx = atx(n, n.into(), 0, &at(from), 1, &moves);
                if chain == Chain::Tron {
                    tx.chain = chain;
                    tx.hash = format!("{n:064x}");
                    for t in &mut tx.transfers {
                        t.tx_hash.clone_from(&tx.hash);
                    }
                }
                tx
            };
            let txs = [
                pay(1, 1, 2),
                pay(2, 2, 1),
                pay(3, 1, 9),
                pay(4, 3, 9),
                pay(5, 1, 7),
                pay(6, 2, 7),
            ];
            let mut p = MemoryAccount::new(txs)
                .with_chain(chain)
                .with_activity(&at(7), 48_210, 0);
            // The third account handed its owner's right to the first one's key.
            let right = OwnerRight {
                threshold: 1,
                keys: vec![(at(1), 1)],
            };
            p.owners.insert(at(3), right);
            let req = AccountConnectRequest {
                chain,
                addresses: (1..=3).map(|n| at(n).to_string()).collect(),
            };
            let stop = AtomicBool::new(false);
            let mut v = compare_accounts(&p, &LabelIndex::new(), &req, &mut |_| {}, &stop)
                .await
                .unwrap();
            v.source = "made-up".into();
            assert_eq!(v.answer, ConnectAnswer::Weak, "{name}");
            let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../../app/ui/fixtures/synthetic-{name}_connect.json"
            ));
            if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
                std::fs::write(&path, &text).unwrap();
            }
            assert!(
                std::fs::read_to_string(&path).unwrap().replace('\r', "") == text,
                "the demo's answer is not what the code gives: run with CT_WRITE_UI_FIXTURES=1"
            );
        }
    }

    #[tokio::test]
    async fn a_made_up_token_is_no_payment() {
        let fake = Asset::token(Chain::Ethereum, eth(99), "USDT", 6);
        let moves = [(eth(1), eth(2), fake, 1_000)];
        let p = MemoryAccount::new([atx(1, 1, 0, &eth(5), 1, &moves)]);
        assert_eq!(ask(&p, &[1, 2]).await.answer, ConnectAnswer::NoneFound);
    }
}

//! The links of a comparison as the signs they rest on: one entry for one transaction or one
//! shared address, with every wallet it links, so that ten wallets spent together once do not
//! read as 45 proofs.

use ct_heuristics::btc::connect::CONNECT_WINDOW_SECS;

use super::*;

/// The wallets of `pairs`, in sets joined to each other.
fn joined(pairs: &[&Link]) -> Vec<BTreeSet<Address>> {
    let mut out: Vec<BTreeSet<Address>> = Vec::new();
    for l in pairs {
        let (same, mut other): (Vec<_>, Vec<_>) = out
            .into_iter()
            .partition(|s| s.contains(&l.a) || s.contains(&l.b));
        let mut set = BTreeSet::from([l.a.clone(), l.b.clone()]);
        set.extend(same.into_iter().flatten());
        other.push(set);
        out = other;
    }
    out
}

/// One sign and the pairs it says it of.
struct Sign<'a> {
    kind: LinkKind,
    via: Option<Address>,
    wallets: BTreeSet<Address>,
    txids: BTreeSet<(u64, &'a str)>,
    both_ways: bool,
    /// The one that paid, where money went one way.
    payer: Option<Address>,
    /// As sure as the least sure pair of it.
    level: Confidence,
    /// For wallets emptied together: what else was found to say it of two of them.
    agrees: BTreeSet<LinkKind>,
}

/// `links` as signs, strongest first, then those that link most.
pub(super) fn signs(
    links: impl IntoIterator<Item = Link>,
    txs: &BTreeMap<&str, &UtxoTx>,
) -> Vec<ConnectLinkView> {
    let links: Vec<Link> = links.into_iter().collect();
    let at = |id: &str| txs[id].block.as_ref().map_or(0, |b| b.time);
    let mut out: Vec<Sign<'_>> = Vec::new();

    // Spent together: every transaction with all its wallets, those of the same wallets as one.
    let mut spent: BTreeMap<&str, BTreeSet<&Address>> = BTreeMap::new();
    let mut again: BTreeSet<(&Address, &Address)> = BTreeSet::new();
    for l in links.iter().filter(|l| l.kind == LinkKind::SpentTogether) {
        for id in &l.txids {
            spent.entry(id).or_default().extend([&l.a, &l.b]);
        }
        if l.again {
            again.insert((&l.a, &l.b));
        }
    }
    let mut same: BTreeMap<BTreeSet<&Address>, BTreeSet<(u64, &str)>> = BTreeMap::new();
    for (id, wallets) in spent {
        same.entry(wallets).or_default().insert((at(id), id));
    }
    for (wallets, txids) in same {
        let every = wallets
            .iter()
            .all(|a| wallets.iter().all(|b| a >= b || again.contains(&(a, b))));
        out.push(Sign {
            kind: LinkKind::SpentTogether,
            via: None,
            wallets: wallets.into_iter().cloned().collect(),
            txids,
            both_ways: false,
            payer: None,
            level: if every {
                Confidence::High
            } else {
                LinkKind::SpentTogether.confidence()
            },
            agrees: BTreeSet::new(),
        });
    }

    // Through a shared address: once for it, and apart for wallets no link joins there.
    let mut through: BTreeMap<(LinkKind, &Address), Vec<&Link>> = BTreeMap::new();
    for l in links.iter().filter(|l| l.kind != LinkKind::SpentTogether) {
        if let Some(via) = &l.via {
            through.entry((l.kind, via)).or_default().push(l);
            continue;
        }
        out.push(Sign {
            kind: l.kind,
            via: None,
            wallets: BTreeSet::from([l.a.clone(), l.b.clone()]),
            txids: l.txids.iter().map(|t| (at(t), t.as_str())).collect(),
            both_ways: l.both_ways,
            payer: l.payer.clone(),
            level: l.confidence(),
            agrees: BTreeSet::new(),
        });
    }
    for ((kind, via), pairs) in through {
        // Pairs a second sign agrees on apart from the others, which join nobody.
        let (sure, rest): (Vec<&Link>, Vec<&Link>) = pairs
            .into_iter()
            .partition(|l| l.confidence() > Confidence::Low);
        let sets = joined(&sure);
        let rest: Vec<&Link> = rest
            .into_iter()
            .filter(|l| !sets.iter().any(|s| s.contains(&l.a) && s.contains(&l.b)))
            .collect();
        let sure = sets.into_iter().map(|s| (s, &sure, Confidence::Medium));
        let weak = joined(&rest);
        let weak = weak.into_iter().map(|s| (s, &rest, Confidence::Low));
        for (wallets, pairs, level) in sure.chain(weak) {
            let txids = pairs
                .iter()
                .filter(|l| wallets.contains(&l.a))
                .flat_map(|l| &l.txids)
                .map(|t| (at(t), t.as_str()))
                .collect();
            out.push(Sign {
                kind,
                via: Some(via.clone()),
                txids,
                both_ways: false,
                payer: None,
                level,
                agrees: links
                    .iter()
                    .filter(|l| l.kind != LinkKind::SharedReceiver && l.via.as_ref() != Some(via))
                    .filter(|l| pairs.iter().any(|p| (&p.a, &p.b) == (&l.a, &l.b)))
                    .filter(|l| wallets.contains(&l.a))
                    .map(|l| l.kind)
                    .collect(),
                wallets,
            });
        }
    }
    out.sort_by(|x, y| {
        let of = |s: &Sign<'_>| (s.kind, std::cmp::Reverse((s.level, s.wallets.len())));
        (of(x), &x.txids).cmp(&(of(y), &y.txids))
    });
    out.into_iter().map(view).collect()
}

/// Why a payment, or an address several paid, joins nobody.
pub(super) fn weak_evidence(kind: LinkKind, both_ways: bool) -> &'static str {
    match (kind, both_ways) {
        (LinkKind::Paid, true) => {
            "money went both ways between them; people who know each other pay each other too"
        }
        (LinkKind::Paid, false) => {
            "one paid the other; a payment by itself says nothing about who owns the receiver"
        }
        (LinkKind::FirstEther, _) => {
            "one gave the other its first ether; often that is one owner, but people also open wallets for others"
        }
        _ => "they paid the same quiet address, which can be anyone they had business with",
    }
}

/// What one key behind two Bitcoin addresses shows.
pub(super) const ONE_KEY_MADE: &str = "one private key runs both: a payment out of one shows its public key, and that key makes the other address too";

/// The sign that agrees with wallets emptied together, in words.
fn second_sign(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::OneKey => "one key runs both",
        LinkKind::FirstEther => "one gave the other its first ether",
        LinkKind::SpentTogether => "coins of two of them were spent together",
        LinkKind::Change => "one of them took the change of a payment by another",
        LinkKind::EmptiedTogether => {
            "they were emptied together a second time, into another address"
        }
        LinkKind::PassThrough => "one handed the other's coins straight back",
        LinkKind::Paid => "one of them paid another",
        LinkKind::SharedReceiver => "they paid the same address",
    }
}

fn view(s: Sign<'_>) -> ConnectLinkView {
    let evidence = match s.kind {
        LinkKind::SpentTogether => vec![
            "coins of all of them were spent in one transaction, which takes the keys of each"
                .into(),
            "it is not shaped like a CoinJoin, a purchase or the deposit of two traders".into(),
            if s.level == Confidence::High {
                "more than one transaction says it of them, which two people who build one together seldom do"
                    .into()
            } else {
                "only one transaction says it of them all, and two people can build one together that looks like this, as in a PayJoin"
                    .into()
            },
        ],
        LinkKind::Change => vec![
            "the payment has two outputs, and one leads the other as its change by at least 99 to 1 on ten facts: \
             the kind and age of the address, how round and how large the amount is, its place, and whether \
             the coin was spent again the way the payer's software spends"
                .into(),
            "its address was never used before the payment".into(),
            "tested on payments of five periods between 2019 and 2026: about 1 to 2 answers in 100 may be wrong at small wallets and more at large ones, as when a \
             payment went to two other people"
                .into(),
        ],
        LinkKind::EmptiedTogether => vec![
            format!(
                "each sent on everything it spent, with nothing kept back, to one address within {} minutes",
                CONNECT_WINDOW_SECS / 60
            ),
            format!(
                "that address is quiet (at most {CONNECT_QUIET_MAX_TXS} transactions ever) and no label names it"
            ),
            if s.level > Confidence::Low {
                let found: Vec<&str> = s.agrees.iter().map(|k| second_sign(*k)).collect();
                format!("a second sign says the same: {}", found.join("; "))
            } else {
                "nothing else agrees: different people paying one receiver in the same hour look the same, as two victims of one thief do"
                    .into()
            },
        ],
        LinkKind::PassThrough => vec![
            "one of the two was used only to take the other's coins and hand them back in the same block"
                .into(),
        ],
        LinkKind::OneKey => vec![
            ONE_KEY_MADE.into(),
            "whoever can pay out of one can pay out of the other: that is control, not a person"
                .into(),
        ],
        LinkKind::FirstEther
        | LinkKind::Paid
        | LinkKind::SharedReceiver => {
            vec![weak_evidence(s.kind, s.both_ways).into()]
        }
    };
    let (via, change) = match s.kind {
        LinkKind::Change => (None, s.via),
        _ => (s.via, None),
    };
    ConnectLinkView {
        kind: s.kind,
        change: change.map(|v| v.to_string()),
        wallets: names(s.wallets),
        via: via.map(|v| v.to_string()),
        time: s.txids.first().map_or(0, |t| t.0),
        tx_count: s.txids.len() as u32,
        txids: names(s.txids.into_iter().take(MAX_TXIDS).map(|t| t.1)),
        both_ways: s.both_ways,
        payer: s.payer.map(|p| p.to_string()),
        claim: Claim::Inference {
            heuristic: s.kind.heuristic().into(),
            confidence: s.level,
            evidence,
        },
    }
}

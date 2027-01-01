//! The label rules of a Bitcoin trace as pure decisions, written from `docs/TRACING.md` alone:
//! §2 "Labels during a trace", "Exact rules" (ADR-0105's exception at the start), §3.3a (who a
//! sweep is named after, the listed holders of deposits) and §3.3b. What a label is (its title,
//! which categories end a trace, a sanctioned person's) is from §4.5 rule 19, which states it for
//! every chain's label index. Where the text leaves something open, DISAGREEMENTS.md, "Labels",
//! says which reading this is.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, Claim, Confidence, EntityCategory, Label, UtxoTx};

use super::rules::{Muts, spendable};

/// The labels of a case, at most one an address.
pub type Labels = BTreeMap<Address, Label>;

/// §4.5 rule 19: category names as titles show them.
fn category_name(c: EntityCategory) -> &'static str {
    use EntityCategory::*;
    match c {
        Exchange => "exchange",
        TokenIssuer => "token issuer",
        Mixer => "mixer",
        Bridge => "bridge",
        Dex => "DEX",
        Defi => "DeFi protocol",
        SwapService => "swap service",
        PaymentProcessor => "payment processor",
        WalletService => "wallet service",
        MiningPool => "mining pool",
        Gambling => "gambling",
        Darknet => "darknet market",
        Scam => "scam",
        Ransomware => "ransomware",
        Hack => "hack / theft",
        TerroristFinancing => "terrorist financing",
        Sanctioned => "sanctioned",
        Individual => "individual",
        Forfeiture => "named in a forfeiture case",
        UnknownService => "unidentified service",
    }
}

/// §2 "An account at another company": what the labels say of a payment that spends coins at the
/// addresses. The other company holds the keys, so the address is spent as one of its own.
pub fn spenders(labels: &Labels, m: &Muts) -> Labels {
    let mut all = labels.clone();
    for l in all.values_mut().filter(|_| !m.label_account_spent) {
        let of = format!("{}'s account at ", l.entity);
        let holder = (l.note.iter().flat_map(|n| n.split(';')))
            .filter(|_| !l.entity.is_empty())
            .find_map(|part| part.trim().strip_prefix(&of))
            .map(str::to_string);
        if let Some(holder) = holder {
            (l.entity, l.category, l.note) = (holder, EntityCategory::Exchange, None);
        }
    }
    all
}

/// ADR-0196: a company's account at another one is said as such; otherwise the entity.
pub fn company(l: &Label) -> String {
    let of = format!("{}'s account at ", l.entity);
    (l.note.as_deref().unwrap_or_default().split(';'))
        .map(str::trim)
        .find(|part| !l.entity.is_empty() && part.starts_with(&of))
        .unwrap_or(&l.entity)
        .to_string()
}

/// §4.5 rule 19: as [`title`], of the name [`company`] gives.
pub fn shown(l: &Label) -> String {
    match company(l) {
        name if name.is_empty() => title(l),
        name => format!("{name} ({})", category_name(l.category)),
    }
}

/// §4.5 rule 19: "*entity* (*category*)", or "*category*" when the entity is empty.
pub fn title(l: &Label) -> String {
    if l.entity.is_empty() {
        category_name(l.category).to_string()
    } else {
        format!("{} ({})", l.entity, category_name(l.category))
    }
}

/// §2: "labels of category ransomware, hack, scam, terrorist financing".
fn perpetrator(c: EntityCategory) -> bool {
    use EntityCategory::*;
    matches!(c, Ransomware | Hack | Scam | TerroristFinancing)
}

/// §2: an address on a sanctions list as an "Individual" (how a label says so: rule 19).
pub fn person(l: &Label) -> bool {
    l.category == EntityCategory::Sanctioned
        && l.note
            .as_deref()
            .is_some_and(|n| n.split(';').any(|p| p.trim() == "Individual"))
}

/// §2: "not individuals, perpetrators or addresses named in a forfeiture case".
fn endpoint(l: &Label, m: &Muts) -> bool {
    use EntityCategory::*;
    let followed = perpetrator(l.category) || matches!(l.category, Individual | Forfeiture);
    (!followed || (m.label_scam && l.category == Scam)) && (!person(l) || m.label_person)
}

/// "stops the trace if its category is an endpoint and its confidence is at least the stop level".
pub fn stops(l: &Label, stop: Confidence, m: &Muts) -> bool {
    endpoint(l, m) && (l.claim.confidence() >= stop || m.label_any_confidence)
}

/// "is **followed through** whatever its activity": the text names no level, so at any.
pub fn through(l: &Label, m: &Muts) -> bool {
    !endpoint(l, m)
}

/// "every kind that is followed through, at the stop level or above" (DISAGREEMENTS.md D12).
pub fn holder(l: &Label, stop: Confidence, m: &Muts) -> bool {
    (perpetrator(l.category) || person(l) || (!m.label_forfeit_apart && through(l, m)))
        && l.claim.confidence() >= stop
}

/// Whether labels name one service: names compared without letter case or space around them.
fn one_name<'a>(labels: impl Iterator<Item = &'a Label>, m: &Muts) -> usize {
    let names: BTreeSet<String> = labels
        .map(|l| {
            let n = l.entity.trim();
            if m.label_letter_case {
                n.to_string()
            } else {
                n.to_lowercase()
            }
        })
        .collect();
    names.len()
}

/// Whether a label names a service: one without a name counts as a name of its own
/// (DISAGREEMENTS.md D9).
fn named(l: &Label, m: &Muts) -> bool {
    !m.label_nameless_none || !l.entity.trim().is_empty()
}

/// The distinct input addresses, in input order.
pub fn input_addresses(tx: &UtxoTx) -> Vec<&Address> {
    let mut seen = BTreeSet::new();
    tx.inputs
        .iter()
        .filter_map(|i| i.address.as_ref())
        .filter(|a| seen.insert(*a))
        .collect()
}

/// §2: "input addresses are at least half such addresses".
pub fn holders_own(tx: &UtxoTx, labels: &Labels, stop: Confidence, m: &Muts) -> bool {
    let ins = input_addresses(tx);
    let held = ins
        .iter()
        .filter(|a| labels.get(**a).is_some_and(|l| holder(l, stop, m)))
        .count();
    held > 0
        && if m.label_half_gt {
            held * 2 > ins.len()
        } else {
            held * 2 >= ins.len()
        }
}

/// Of a perpetrator's or a sanctioned person's labels on the inputs, the one that is listed for
/// having decided it: the most certain, of equally certain ones the last in input order.
pub fn deciding_holder(tx: &UtxoTx, labels: &Labels, stop: Confidence, m: &Muts) -> Option<Label> {
    let rank = |l: &Label| l.claim.confidence();
    let mut best: Option<&Label> = None;
    for a in input_addresses(tx) {
        let Some(l) = labels.get(a).filter(|l| holder(l, stop, m)) else {
            continue;
        };
        if best.is_none_or(|b| rank(l) > rank(b) || (!m.label_tie_first && rank(l) == rank(b))) {
            best = Some(l);
        }
    }
    best.cloned()
}

/// §3.3a: "A sanctioned person's address swept with 20 or more others (Low by shape) is such a
/// deposit too (Medium)".
pub fn persons_sweep(tx: &UtxoTx, labels: &Labels, stop: Confidence) -> bool {
    let ins = input_addresses(tx);
    ins.len() > 20
        && ins
            .iter()
            .filter_map(|a| labels.get(*a))
            .any(|l| (person(l) || persons_deposit(l)) && l.claim.confidence() >= stop)
}

/// §3.3a: a service's label whose note says a sanctions list gives the address for the person.
fn persons_deposit(l: &Label) -> bool {
    l.note.as_deref().is_some_and(|n| {
        n.split(';')
            .any(|p| p.trim() == "on a sanctions list for the person paying in here")
    })
}

/// The labels the trace stops at on the transaction's inputs, one an address, in input order.
fn stopping<'a>(tx: &UtxoTx, labels: &'a Labels, stop: Confidence, m: &Muts) -> Vec<&'a Label> {
    input_addresses(tx)
        .into_iter()
        .filter_map(|a| labels.get(a))
        .filter(|l| stops(l, stop, m))
        .collect()
}

/// §2: a service by shape "is **named** from labels on addresses of the same wallet": the label
/// and the level it gives.
pub fn shape_name(
    tx: &UtxoTx,
    consolidation: bool,
    spenders: &Labels,
    labels: &Labels,
    stop: Confidence,
    m: &Muts,
) -> Option<(Label, Confidence)> {
    // "any labelled input of the transaction (the most certain one, a sanctions list's only where
    // no other is there)"; of equally certain ones the first in input order.
    let mut best: Option<&Label> = None;
    let rank = |l: &Label| {
        let listed = l.category == EntityCategory::Sanctioned && !m.label_sanction_first;
        (!listed, l.claim.confidence())
    };
    for l in stopping(tx, spenders, stop, m) {
        if best.is_none_or(|b| rank(l) > rank(b) || (!m.label_tie_first && rank(l) == rank(b))) {
            best = Some(l);
        }
    }
    if let Some(l) = best {
        return Some((l.clone(), l.claim.confidence()));
    }
    if !consolidation {
        return None;
    }
    // "every output that can be spent, but for those to an input address, is at an address with a
    // label the trace stops at, and all name one service (the least certain of them, capped at
    // Medium)".
    let ins: BTreeSet<&Address> = input_addresses(tx).into_iter().collect();
    let mut paid: Vec<&Label> = Vec::new();
    let mut unnamed = false;
    for o in spendable(tx) {
        if o.address.as_ref().is_some_and(|a| ins.contains(a)) {
            continue;
        }
        let l = o.address.as_ref().and_then(|a| labels.get(a));
        match l.filter(|l| stops(l, stop, m) && named(l, m)) {
            Some(l) => paid.push(l),
            None => unnamed = true,
        }
    }
    if (unnamed && !m.label_one_payee) || paid.is_empty() || one_name(paid.iter().copied(), m) > 1 {
        return None;
    }
    let least = paid
        .iter()
        .copied()
        .reduce(|a, b| {
            if b.claim.confidence() < a.claim.confidence() {
                b
            } else {
                a
            }
        })
        .expect("not empty");
    let level = least.claim.confidence().min(Confidence::Medium);
    Some((least.clone(), level))
}

/// §2 "Exact rules", the exception at the start (ADR-0105): "at least three of the *other*
/// addresses spent together with the seed address carry a label the trace stops at, and every such
/// label on those others names one service". `past`: "not in a trace the person asked
/// to take on past that end".
pub fn start_named(
    tx: &UtxoTx,
    start: impl Fn(&Address) -> bool,
    labels: &Labels,
    stop: Confidence,
    past: bool,
    m: &Muts,
) -> bool {
    if past && !m.label_start_past {
        return false;
    }
    let mut all = stopping(tx, labels, stop, m);
    // "The start address's own label then neither names nor hinders."
    if !m.label_start_hinders && !m.label_start_own {
        all.retain(|l| !start(&l.address));
    }
    let others = all
        .iter()
        .filter(|l| m.label_start_own || !start(&l.address))
        .count();
    let least = if m.label_start_two {
        2
    } else if m.label_start_four {
        4
    } else {
        3
    };
    others >= least && all.iter().all(|l| named(l, m)) && one_name(all.into_iter(), m) == 1
}

/// §3.3b: "nothing stops where labels the trace stops at name two services among the inputs ... A
/// sanctions list's label counts for no service in this section".
pub fn two_services(tx: &UtxoTx, labels: &Labels, stop: Confidence, m: &Muts) -> bool {
    let named = stopping(tx, labels, stop, m).into_iter().filter(|l| {
        (l.category != EntityCategory::Sanctioned || m.own_label_sanction) && named(l, m)
    });
    one_name(named, m) > 1
}

/// §3.3b, "With a label, going forward, no payment back is needed": the label that names the
/// wallet of the coin at `own`, and the level. The transaction is no CoinJoin and no Tx0.
pub fn spent_with(
    tx: &UtxoTx,
    own: &Address,
    start: impl Fn(&Address) -> bool,
    labels: &Labels,
    stop: Confidence,
    past: bool,
    m: &Muts,
) -> Option<(Label, Confidence)> {
    use EntityCategory::*;
    let ins = input_addresses(tx);
    // "a start address of the trace is among the inputs, unless at least three of the other input
    // addresses have a label the trace stops at and every such label names one service"
    if !m.spent_start
        && ins.iter().any(|a| start(a))
        && !start_named(tx, &start, labels, stop, past, m)
    {
        return None;
    }
    // "The start address's own label then neither names nor hinders".
    let ins: Vec<&Address> = ins
        .into_iter()
        .filter(|a| m.spent_start_label || !start(a))
        .collect();
    let at_level = |a: &Address| labels.get(a).filter(|l| l.claim.confidence() >= stop);
    let refused = |a: &Address, l: &Label| {
        let followed = through(l, m) && !(m.spent_own_through && a == own);
        followed
            || (!m.spent_other_peoples && matches!(l.category, Mixer | MiningPool | Sanctioned))
    };
    if ins
        .iter()
        .any(|a| at_level(a).is_some_and(|l| refused(a, l)))
    {
        return None;
    }
    let named: Vec<&Label> = ins
        .iter()
        .filter(|a| **a != own)
        .filter_map(|a| at_level(a))
        .filter(|l| stops(l, stop, m))
        .collect();
    if one_name(named.iter().copied(), m) > 1 && !m.spent_two_names {
        return None;
    }
    let most = if m.spent_six_equal { 5 } else { 4 };
    let alike = |v: u64| tx.outputs.iter().filter(|o| o.value == v).count();
    if tx.outputs.iter().any(|o| alike(o.value) > most) {
        return None;
    }
    // The last of the most certain ones.
    let best = named.into_iter().max_by_key(|l| l.claim.confidence())?;
    let level = if m.spent_high {
        best.claim.confidence()
    } else {
        best.claim.confidence().min(Confidence::Medium)
    };
    (level >= stop).then(|| (best.clone(), level))
}

/// §2: "A CoinJoin is named when a labelled mixer address appears in it: by the most confident
/// label with a name, then the first in the transaction's order".
pub fn mixer<'a>(tx: &UtxoTx, labels: &'a Labels, stop: Confidence, m: &Muts) -> Option<&'a Label> {
    let ins = tx.inputs.iter().map(|i| &i.address);
    let outs = tx.outputs.iter().map(|o| &o.address);
    ins.chain(outs)
        .filter_map(|a| labels.get(a.as_ref()?))
        .filter(|l| l.category == EntityCategory::Mixer && stops(l, stop, m))
        .filter(|l| !l.entity.trim().is_empty())
        .reduce(|a, b| {
            if b.claim.confidence() > a.claim.confidence() {
                b
            } else {
                a
            }
        })
}

/// §3.3a deposit forwarding: of the addresses every spend paid, "those with a label the trace
/// stops at (not a sanctioned person's), the most confident (then the first as text) names it".
pub fn deposit_name(
    paid: &BTreeSet<Address>,
    labels: &Labels,
    stop: Confidence,
    m: &Muts,
) -> Option<Label> {
    paid.iter()
        .filter_map(|a| labels.get(a))
        .filter(|l| stops(l, stop, m))
        .reduce(|a, b| {
            if b.claim.confidence() > a.claim.confidence() {
                b
            } else {
                a
            }
        })
        .cloned()
}

/// §3.3a "A busy address that hands everything on": "at least 3 payments out, each spending coins of
/// this address alone into one single output at another address; every one of those has a label the
/// trace stops at, all of one service; at least 2 are at such a label whose note has the part …".
pub fn handed_on(
    a: &Address,
    spends: &[UtxoTx],
    labels: &Labels,
    stop: Confidence,
    m: &Muts,
) -> Option<Label> {
    let mut to: Vec<Option<&Label>> = Vec::new();
    for t in spends {
        let others = t.inputs.iter().any(|i| i.address.as_ref() != Some(a));
        if (t.outputs.len() != 1 && !m.handed_on_change) || (others && !m.handed_on_beside) {
            return None;
        }
        let at = t.outputs[0].address.as_ref().filter(|x| *x != a)?;
        to.push(labels.get(at).filter(|l| stops(l, stop, m)));
    }
    if to.len() < 3 || (to.contains(&None) && !m.handed_on_some) {
        return None;
    }
    let all: Vec<&Label> = to.into_iter().flatten().collect();
    let elsewhere = |l: &&Label| {
        let mut parts = l.note.as_deref().unwrap_or_default().split(';');
        let of = |p: &str| p.trim().strip_prefix(l.entity.as_str()).map(str::to_owned);
        m.handed_on_any
            || parts.any(|p| of(p).is_some_and(|rest| rest.starts_with("'s account at ")))
    };
    let there: Vec<&Label> = all.iter().copied().filter(elsewhere).collect();
    let least = if m.handed_on_one { 1 } else { 2 };
    (there.len() >= least && one_name(all.into_iter(), m) == 1)
        .then(|| surest(there.into_iter()))
        .flatten()
}

/// §3.3a "A busy address swept with others": "at least 3 payments out, none pays anything back to it,
/// and in at least 80% of them two or more other addresses are spent too".
pub fn busy_swept(a: &Address, spends: &[UtxoTx], m: &Muts) -> bool {
    let back = (spends.iter().flat_map(|t| &t.outputs)).any(|o| o.address.as_ref() == Some(a));
    let many = (spends.iter())
        .filter(|t| input_addresses(t).iter().filter(|x| **x != a).count() >= 2)
        .count();
    spends.len() >= 3
        && (!back || m.busy_swept_back)
        && (many * 5 >= spends.len() * 4 || m.busy_swept_alone)
}

/// "the most confident, then the first as text"
fn surest<'a>(found: impl Iterator<Item = &'a Label>) -> Option<Label> {
    let mut all: Vec<&Label> = found.collect();
    all.sort_by_key(|l| {
        (
            std::cmp::Reverse(l.claim.confidence()),
            l.address.as_str().to_string(),
        )
    });
    all.first().map(|l| (*l).clone())
}

/// §3.3a deposit forwarding, 2: "every spend paid at least one with such a label, and all such
/// labels name one service".
pub fn deposit_wallets(
    swept: &[UtxoTx],
    labels: &Labels,
    stop: Confidence,
    m: &Muts,
) -> Option<Label> {
    let paid = |t: &UtxoTx| -> Vec<&Label> {
        t.outputs
            .iter()
            .filter_map(|o| labels.get(o.address.as_ref()?))
            .filter(|l| stops(l, stop, m))
            .collect()
    };
    let all: Vec<Vec<&Label>> = swept.iter().map(paid).collect();
    if all.iter().any(|v| v.is_empty()) {
        return None;
    }
    let all: Vec<&Label> = all.into_iter().flatten().collect();
    if one_name(all.iter().copied(), m) != 1 && !m.deposit_paid_two {
        return None;
    }
    surest(all.into_iter())
}

/// §3.3a deposit forwarding, 3: "at least 2 of the spends paid an address whose label is High … no spend
/// paid an address with a label of any level that names anybody else".
pub fn deposit_some(
    swept: &[UtxoTx],
    labels: &Labels,
    stop: Confidence,
    m: &Muts,
) -> Option<Label> {
    let level = if m.deposit_some_medium {
        Confidence::Medium
    } else {
        Confidence::High
    };
    let of = |t: &UtxoTx| -> Vec<&Label> {
        (t.outputs.iter().filter_map(|o| o.address.as_ref()))
            .filter_map(|a| labels.get(a))
            .collect()
    };
    let own = |l: &&Label| l.claim.confidence() >= level && stops(l, stop, m);
    let found: Vec<&Label> = swept.iter().flat_map(of).filter(own).collect();
    let spends = swept.iter().filter(|t| of(t).iter().any(own)).count();
    let all_one = one_name(swept.iter().flat_map(of), m) == 1;
    (spends >= if m.deposit_some_one { 1 } else { 2 } && (all_one || m.deposit_some_two))
        .then(|| surest(found.into_iter()))
        .flatten()
}

/// §3.3a deposit forwarding, 4: what `beside` (§3.3b) gives for each spend, weighed together.
pub fn deposit_beside(
    a: &Address,
    swept: &[UtxoTx],
    beside: impl Fn(&UtxoTx) -> Option<(Label, Confidence)>,
    labels: &Labels,
    stop: Confidence,
    m: &Muts,
) -> Option<Label> {
    let mut given = Vec::new();
    let mut others: BTreeSet<&Address> = BTreeSet::new();
    for t in swept {
        let Some((l, _)) = beside(t) else { continue };
        given.push(l);
        others.extend(
            t.inputs
                .iter()
                .filter_map(|i| i.address.as_ref())
                .filter(|x| *x != a && labels.get(x).is_some_and(|l| stops(l, stop, m))),
        );
    }
    let least = if m.deposit_beside_two { 2 } else { 3 };
    if others.len() < least
        || (given.len() * 2 < swept.len() && !m.deposit_beside_few)
        || (one_name(given.iter(), m) != 1 && !m.deposit_beside_names)
    {
        return None;
    }
    surest(given.iter())
}

/// A label's claim is an attribution (§4.5 rule 19).
pub fn attribution(l: &Label) -> Claim {
    l.claim.clone()
}

/// §3.4b: what labels say on the coins a run's payments spent. `None`: nothing yet; else the one
/// service, or nobody.
pub fn run_name(
    run: &[UtxoTx],
    labels: &Labels,
    stop: Confidence,
    m: &Muts,
) -> Option<Option<Label>> {
    use EntityCategory::*;
    let found: Vec<&Label> = run
        .iter()
        .flat_map(input_addresses)
        .filter_map(|a| labels.get(a))
        .filter(|l| stops(l, stop, m))
        .collect();
    let others = found
        .iter()
        .any(|l| matches!(l.category, Mixer | MiningPool | Sanctioned));
    let names: BTreeSet<String> = found.iter().map(|l| l.entity.to_lowercase()).collect();
    if m.batches_no_name || others || (names.len() > 1 && !m.batches_two_names) {
        return Some(None);
    }
    let sure = found.iter().map(|l| l.claim.confidence()).max()?;
    let first = found.into_iter().find(|l| l.claim.confidence() == sure);
    Some(first.cloned())
}

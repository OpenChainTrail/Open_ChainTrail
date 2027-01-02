//! The names test (ADR-0154): every case whose reading is saved traced again by the app itself,
//! with no request, judged by the fixed rules, and set against the results on file.
//!
//! `cargo test -p ct-service --test names -- --nocapture` prints the counts.
//! `CT_WRITE_NAMES=1` writes `results.json` and `docs/tracing/NAMES.md` from what it finds; do
//! that after a change to the rules, and read the difference. Labels are refreshed by themselves
//! every week, so a result that got better, or lost a name with a label that was taken back, only
//! prints; what fails is in [`worse`].

#[path = "names/mod.rs"]
mod names;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use ct_core::Chain;
use names::judge::{Judged, Verdict, judge};
use names::{App, Case, Group, Live};
use serde::{Deserialize, Serialize};

const WRITE: &str = "CT_WRITE_NAMES";
/// A case whose trace now asks for something its reading does not hold.
const READ_AGAIN: &str = "needs reading again";
/// More saved cases than this share needing that fail the test: it would be measuring nothing.
const MAX_READ_AGAIN: (usize, usize) = (1, 5);
/// ADR-0035's rule for printing a rate: at least this many decided cases, …
const MIN_CASES: usize = 35;
/// … of at least this many services, …
const MIN_ENTITIES: usize = 5;
/// … none of which holds more than this share of them.
const MAX_ENTITY_SHARE: (usize, usize) = (1, 4);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Outcome {
    /// The case was read, or tried to be.
    read: String,
    #[serde(flatten)]
    judged: Judged,
}

/// `results.json`: what each case gave when the page was written.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Results {
    /// Wrong names that are known, each case with why it stands: fixed or explained before a
    /// release (ADR-0015 point 4). Kept by hand.
    #[serde(default)]
    explained: BTreeMap<String, String>,
    #[serde(default)]
    cases: BTreeMap<String, Outcome>,
}

fn results_path() -> PathBuf {
    names::folder().join("results.json")
}

fn page_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/tracing/NAMES.md")
}

fn stored() -> Results {
    std::fs::read_to_string(results_path())
        .map(|t| serde_json::from_str(&t).expect("results.json"))
        .unwrap_or_default()
}

/// One case again, from what was saved.
async fn again(app: &App, case: &Case) -> Option<Outcome> {
    let r = names::load(&case.id)?;
    let judged = match (&r.start, &r.left_out) {
        (Some(start), None) => {
            app.tape.put(r.kept);
            let view = app.trace(case.chain, start).await;
            match (view, app.tape.misses().into_keys().next()) {
                (_, Some(miss)) => {
                    let what = miss
                        .split(['"', '{', '['])
                        .next()
                        .unwrap_or_default()
                        .trim();
                    Judged::not_decided(format!("{READ_AGAIN} ({what})"))
                }
                (Err(e), None) => Judged::not_decided(e),
                (Ok(v), None) => judge(case, start.receipt(), &v),
            }
        }
        (_, why) => Judged::not_decided(why.clone().unwrap_or_default()),
    };
    Some(Outcome {
        read: r.read,
        judged,
    })
}

/// Every saved case, on as many threads as the machine has.
fn run(cases: &[Case]) -> BTreeMap<String, Outcome> {
    let labels = names::labels(cases);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let dir = tempfile::tempdir().expect("a folder");
                let app = App::new(dir.path(), labels.clone(), Live::default());
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a runtime");
                while let Some(case) =
                    cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    if let Some(o) = rt.block_on(again(&app, case)) {
                        done.lock().unwrap().insert(case.id.clone(), o);
                    }
                }
            });
        }
    });
    done.into_inner().unwrap()
}

/// What fails the test: a wrong name nobody has explained; a right one lost to no name or to
/// nothing decided. A case that needs reading again is not a lost name: a label added by the weekly
/// refresh can send a trace another way (see [`MAX_READ_AGAIN`]).
fn worse(
    case: &Case,
    before: Option<&Outcome>,
    now: &Outcome,
    explained: &BTreeMap<String, String>,
) -> Option<String> {
    let was = before.map(|b| b.judged.verdict);
    match now.judged.verdict {
        Verdict::Wrong if !explained.contains_key(&case.id) => Some(format!(
            "{}: a wrong name, {:?} where the document says {}",
            case.id,
            now.judged.named,
            case.entity.as_deref().unwrap_or("a person's own wallet")
        )),
        Verdict::NotDecided if now.judged.why.starts_with(READ_AGAIN) => None,
        Verdict::NoName | Verdict::NotDecided
            if was == Some(Verdict::Right) && case.entity.is_some() =>
        {
            Some(format!(
                "{}: {} was named and no longer is: {}",
                case.id,
                case.entity.as_deref().unwrap_or_default(),
                now.judged.why
            ))
        }
        _ => None,
    }
}

#[derive(Default)]
struct Tally {
    cases: usize,
    right: usize,
    wrong: usize,
    no_name: usize,
    not_decided: usize,
    /// Of `no_name`: a note beside the trace says the right service, or another.
    possibly_right: usize,
    possibly_wrong: usize,
    /// Of the own wallets that are right: taken for a service without a name.
    taken: usize,
    /// Decided cases by service.
    services: BTreeMap<String, usize>,
}

impl Tally {
    fn add(&mut self, case: &Case, j: &Judged) {
        self.cases += 1;
        match j.verdict {
            Verdict::Right => self.right += 1,
            Verdict::Wrong => self.wrong += 1,
            Verdict::NoName => self.no_name += 1,
            Verdict::NotDecided => {
                self.not_decided += 1;
                return;
            }
        }
        self.taken += usize::from(case.entity.is_none() && !j.why.is_empty());
        if let Some(e) = &case.entity {
            *self.services.entry(e.clone()).or_default() += 1;
            if !j.possibly.is_empty() {
                let right = j.possibly.iter().all(|p| names::judge::same_service(p, e));
                self.possibly_right += usize::from(right);
                self.possibly_wrong += usize::from(!right);
            }
        }
    }

    fn decided(&self) -> usize {
        self.right + self.wrong + self.no_name
    }

    /// Why no percentage is printed; `None` where ADR-0035's rule allows one.
    fn no_rate(&self) -> Option<String> {
        let n = self.decided();
        let largest = self.services.iter().max_by_key(|(_, k)| **k);
        if n < MIN_CASES {
            return Some(format!("{n} decided cases, {MIN_CASES} needed"));
        }
        if self.services.len() < MIN_ENTITIES {
            let k = self.services.len();
            return Some(format!("{k} services, {MIN_ENTITIES} needed"));
        }
        let (name, k) = largest?;
        (k * MAX_ENTITY_SHARE.1 > n * MAX_ENTITY_SHARE.0)
            .then(|| format!("{k} of the {n} are {name}'s, more than a quarter"))
    }
}

fn percent(k: usize, n: usize) -> String {
    let t = (k * 1000 + n / 2) / n;
    format!("{}.{}%", t / 10, t % 10)
}

/// The cases whose missing names were studied to make the rules (ADR-0154, "No longer independent").
fn tuned_on(g: Group, c: Chain) -> bool {
    g == Group::Stated && c == Chain::Bitcoin
}

fn chain_name(c: Chain) -> &'static str {
    match c {
        Chain::Bitcoin => "Bitcoin",
        Chain::Ethereum => "Ethereum",
        _ => "Tron",
    }
}

/// A set of cases nobody had looked at, listed and sealed before the first was traced, with what the app gave
/// on the first run. A set is scored once: a later, better score of it says nothing (ADR-0195, ADR-0201).
struct NewCases {
    set: &'static str,
    cases: usize,
    right: usize,
    wrong: usize,
    /// The name fits two companies, so it is neither.
    shared: usize,
    no_name: usize,
    not_read: usize,
}

const NEW_CASES: [NewCases; 4] = [
    NewCases {
        set: "The company's own records, or said outright (ADR-0195)",
        cases: 21,
        right: 15,
        wrong: 6,
        shared: 0,
        no_name: 0,
        not_read: 0,
    },
    NewCases {
        set: "A party's own tracing, in long lists (ADR-0195)",
        cases: 34,
        right: 25,
        wrong: 0,
        shared: 3,
        no_name: 5,
        not_read: 1,
    },
    NewCases {
        set: "Papers not seen before (ADR-0201)",
        cases: 9,
        right: 3,
        wrong: 5,
        shared: 0,
        no_name: 0,
        not_read: 1,
    },
    NewCases {
        set: "The same long lists again, other addresses (ADR-0201)",
        cases: 20,
        right: 20,
        wrong: 0,
        shared: 0,
        no_name: 0,
        not_read: 0,
    },
];

/// All new cases together: cases, right, wrong, a shared name, no name, not read.
fn new_cases() -> [usize; 6] {
    NEW_CASES.iter().fold([0; 6], |n, x| {
        let row = [x.cases, x.right, x.wrong, x.shared, x.no_name, x.not_read];
        std::array::from_fn(|i| n[i] + row[i])
    })
}

fn new_cases_part() -> String {
    let mut t = String::from(NEW_HEAD);
    for x in &NEW_CASES {
        let _ = writeln!(
            t,
            "| {} | {} | {} | {} | {} | {} | {} |",
            x.set, x.cases, x.right, x.wrong, x.shared, x.no_name, x.not_read
        );
    }
    let [cases, right, wrong, shared, no_name, not_read] = new_cases();
    let _ = writeln!(
        t,
        "| **All** | {cases} | {right} | {wrong} | {shared} | {no_name} | {not_read} |"
    );
    t.push_str(NEW_FOOT);
    t
}

/// The sentence of the README, in one line.
fn readme_line() -> String {
    let [cases, right, wrong, shared, no_name, not_read] = new_cases();
    format!(
        "{cases} Bitcoin deposit addresses it had not been tried on, whose company is known from court papers and \
         records, with those answers hidden: {right} right, {wrong} wrong, {shared} with a name two companies share, \
         {no_name} without a name, {not_read} not read."
    )
}

fn page(cases: &[Case], out: &BTreeMap<String, Outcome>, results: &Results) -> String {
    let mut t = String::from(PAGE_HEAD) + &new_cases_part();
    let judged = |f: &dyn Fn(&Case) -> bool| {
        let mut tally = Tally::default();
        for c in cases.iter().filter(|c| f(c)) {
            if let Some(o) = out.get(&c.id) {
                tally.add(c, &o.judged);
            }
        }
        tally
    };
    let days: Vec<&str> = out.values().map(|o| o.read.as_str()).collect();
    if let (Some(a), Some(b)) = (days.iter().min(), days.iter().max()) {
        let _ = writeln!(
            t,
            "Read from the chains {a} to {b}: {} of {} cases.\n",
            out.len(),
            cases.len()
        );
    }
    t.push_str("## Payments into a named service\n\n");
    t.push_str("| Cases | Chain | Right name | Wrong name | No name | Not decided | \"Possibly\" the right one | \"Possibly\" another |\n|---|---|---|---|---|---|---|---|\n");
    for g in [Group::Stated, Group::OrderedOther, Group::OrderedAgreed] {
        for chain in [Chain::Bitcoin, Chain::Ethereum, Chain::Tron] {
            let y = judged(&|c| c.group == g && c.chain == chain);
            if y.cases == 0 {
                continue;
            }
            let _ = writeln!(
                t,
                "| {} | {}{} | {} | {} | {} | {} | {} | {} |",
                g.title(),
                chain_name(chain),
                if tuned_on(g, chain) {
                    ", used to improve the rules"
                } else {
                    ""
                },
                y.right,
                y.wrong,
                y.no_name,
                y.not_decided,
                y.possibly_right,
                y.possibly_wrong
            );
        }
    }
    t.push_str("\nThe last two columns are part of \"No name\": the app gave no name to the end and says beside the trace what it is possibly.\n\n");
    for g in [Group::Stated, Group::OrderedOther, Group::OrderedAgreed] {
        let y = judged(&|c| c.group == g);
        let n = y.decided();
        if n == 0 {
            continue;
        }
        let _ = match y.no_rate() {
            Some(why) => writeln!(t, "- {}: no percentage ({why}).", g.title()),
            None => writeln!(
                t,
                "- {}: right {}, wrong {}, no name {} of {n}.",
                g.title(),
                percent(y.right, n),
                percent(y.wrong, n),
                percent(y.no_name, n)
            ),
        };
    }
    t.push_str("\n## People's own wallets\n\n");
    t.push_str("| Chain | No service named there | A service named there (wrong) | Of the first: taken for a service, without a name | Not decided |\n|---|---|---|---|---|\n");
    for chain in [Chain::Bitcoin, Chain::Tron] {
        let y = judged(&|c| c.group == Group::OwnWallet && c.chain == chain);
        let _ = writeln!(
            t,
            "| {} | {} | {} | {} | {} |",
            chain_name(chain),
            y.right,
            y.wrong,
            y.taken,
            y.not_decided
        );
    }
    t.push_str("\n## Every wrong name\n\n");
    let mut any = false;
    for c in cases {
        let Some(o) = out
            .get(&c.id)
            .filter(|o| o.judged.verdict == Verdict::Wrong)
        else {
            continue;
        };
        any = true;
        let said = o.judged.named.iter();
        let said: Vec<String> = said
            .map(|(n, k)| format!("{n} ({}.{}%)", k / 10, k % 10))
            .collect();
        let _ = writeln!(
            t,
            "- `{}` ({}, `{}`): the app names {}; the document says {}. {}",
            c.id,
            chain_name(c.chain),
            c.address,
            said.join(", "),
            c.entity.as_deref().unwrap_or("it is a person's own"),
            results
                .explained
                .get(&c.id)
                .map_or("**Not explained yet.**", String::as_str)
        );
    }
    if !any {
        t.push_str("None.\n");
    }
    t.push_str("\n## Why no name was given, and why some cases decide nothing\n\n| Group | Reason | Cases |\n|---|---|---|\n");
    for g in Group::ALL {
        let mut why: BTreeMap<(Verdict, String), usize> = BTreeMap::new();
        for c in cases.iter().filter(|c| c.group == g) {
            if let Some(o) = out.get(&c.id)
                && matches!(o.judged.verdict, Verdict::NoName | Verdict::NotDecided)
            {
                *why.entry((o.judged.verdict, o.judged.why.clone()))
                    .or_default() += 1;
            }
        }
        for ((v, w), n) in why {
            let kind = match v {
                Verdict::NoName => "no name",
                _ => "not decided",
            };
            let _ = writeln!(t, "| {} | {kind}: {w} | {n} |", g.title());
        }
    }
    t
}

const PAGE_HEAD: &str = "\
# Names, measured over whole traces

Written by `crates/ct-service/tests/names.rs` (`CT_WRITE_NAMES=1`, ADR-0154); do not edit by hand.

Each case is an address a document speaks of: a customer's deposit address at a named exchange, or a
wallet the document calls a person's own. A payment is followed as the app follows it, with its normal
settings and its labels, from one payment before that address. What the documents gave the labels is
switched off: every case's address, the court packs, and every list of this project's own that says it
rests on them. So a right name comes from the app's rules and its other labels.

How an answer is judged is in ADR-0154 and `tests/names/judge.rs`, and was fixed, with the list of
cases, before the first run. Since 2027-01-01 a company's account at another one (\"Nexo's account at
Kraken\") counts as that company's name (ADR-0196). These are counts of the cases in the list, not a forecast for your trace:
court papers speak of thefts and frauds in the United States, most of them through Binance. The group
\"the ledger agreeing\" flatters the app and stands apart: its addresses are in the label pack because
their payments go to the exchange's published wallets, which is close to what a trace looks for.

";

const NEW_HEAD: &str = "\
## New cases: how the app does on what it was not built on

The Bitcoin cases a court paper states from an exchange's records, further down, were used to find out why names were missing, and
the rules were then made better on them. Their result shows that nothing got lost since. It does not say how often the app is right.

These cases do. Each set was listed and sealed before the first was traced, and scored once, on that first run.

| New cases, Bitcoin | Cases | Right name | Wrong name | A name two companies share | No name | Not read |
|---|---|---|---|---|---|---|
";

const NEW_FOOT: &str = "
- The long lists are likely the easy part: most of their addresses are at large exchanges.
- Six of the wrong names have one cause: the company spends a customer's deposit alone on one other customer, which looks like a person
  paying. The other five are one event: a swap service held a victim's coins for eight months and handed them to an account at Coinbase,
  which is what the app names.
- The first 55 were later used to make two more rules, so the app's better result on them today is not given here.

## The fixed list: has anything got worse?

";

#[test]
fn the_case_list_holds_together() {
    let cases = names::cases();
    let ids: std::collections::BTreeSet<&str> = cases.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.len(), cases.len(), "each id once");
    let labels = names::labels(&cases);
    for c in &cases {
        assert_eq!(c.entity.is_none(), c.group == Group::OwnWallet, "{}", c.id);
        assert!(labels.all(&c.address()).is_empty(), "{} is hidden", c.id);
    }
    // Whatever is saved is of a case in the list.
    for f in std::fs::read_dir(names::folder().join("read"))
        .into_iter()
        .flatten()
    {
        let name = f.unwrap().file_name().into_string().unwrap();
        let id = name.strip_suffix(".json.gz").expect("a saved case");
        assert!(ids.contains(id), "{name} is of no case");
    }
}

/// The labels that may rest on a case's document are really switched off. From 2026-12-29 to
/// 12-31 they were not, and nothing failed (ADR-0154).
#[test]
fn what_is_to_be_off_is_in_the_lists() {
    let packs: Vec<ct_labels::PackFile> = ct_labels::builtin_packs()
        .iter()
        .map(|(name, text)| ct_labels::PackFile::parse(text, name).expect("a built-in list"))
        .collect();
    let holds = |list: &str, entity: Option<&str>| {
        packs.iter().filter(|p| p.pack.id == list).any(|p| {
            let is = |e: &str| entity.is_none_or(|x| x == e);
            p.groups.iter().any(|g| is(&g.entity)) || p.sets.iter().any(|s| is(&s.entity))
        })
    };
    for list in names::PACKS_OFF {
        assert!(holds(list, None), "{list} is not there: what is off now?");
    }
    for o in names::also_off() {
        assert!(holds(&o.list, Some(&o.entity)), "{o:?} is not there");
    }
}

#[test]
fn no_name_gets_worse() {
    let cases = names::cases();
    let results = stored();
    let mut out = run(&cases);
    let saved = out.len();
    let again = out
        .values()
        .filter(|o| o.judged.why.starts_with(READ_AGAIN))
        .count();
    // A reading too large for the repository is only where it was read: what it gave stands.
    for (id, o) in &results.cases {
        out.entry(id.clone()).or_insert_with(|| o.clone());
    }
    let text = page(&cases, &out, &results);
    println!("{text}");
    if std::env::var(WRITE).is_ok_and(|v| v == "1") {
        let new = Results {
            explained: results.explained,
            cases: out,
        };
        let mut json = serde_json::to_string_pretty(&new).unwrap();
        json.push('\n');
        std::fs::write(results_path(), json).unwrap();
        std::fs::write(page_path(), text).unwrap();
        return;
    }
    let mut failures = Vec::new();
    if again * MAX_READ_AGAIN.1 > saved * MAX_READ_AGAIN.0 {
        failures.push(format!("{again} of {saved} saved cases need reading again"));
    }
    for c in &cases {
        let before = results.cases.get(&c.id);
        match out.get(&c.id) {
            None => {}
            Some(now) => {
                if before != Some(now) {
                    println!("{}: {before:?} is now {now:?}", c.id);
                }
                failures.extend(worse(c, before, now, &results.explained));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{}\n\nFix it, or say why it stands in results.json (`explained`) with an ADR's reason, then \
         write the results again with {WRITE}=1.",
        failures.join("\n")
    );
}

/// The README and the page give the result on new cases, never the one on the cases the rules were made on.
#[test]
fn the_readme_and_the_page_give_the_new_cases() {
    for x in &NEW_CASES {
        let sum = x.right + x.wrong + x.shared + x.no_name + x.not_read;
        assert_eq!(x.cases, sum, "{}", x.set);
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let one_line = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let readme = one_line(&std::fs::read_to_string(root.join("README.md")).unwrap());
    assert!(
        readme.contains(&readme_line()),
        "README.md: {}",
        readme_line()
    );
    // While the page is being written again, the one on disk is still the old one.
    if std::env::var(WRITE).is_ok_and(|v| v == "1") {
        return;
    }
    let page = std::fs::read_to_string(page_path())
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        page.starts_with(&(String::from(PAGE_HEAD) + &new_cases_part())),
        "write docs/tracing/NAMES.md again with {WRITE}=1"
    );
}

#[test]
fn a_percentage_needs_enough_cases_of_enough_services() {
    let mut t = Tally {
        right: 40,
        ..Tally::default()
    };
    t.services = (0..5).map(|i| (format!("S{i}"), 8)).collect();
    assert_eq!(t.no_rate(), None);
    t.services.insert("S0".into(), 11);
    assert!(t.no_rate().unwrap().contains("a quarter"));
    t.services = BTreeMap::from([("S0".into(), 40)]);
    assert!(t.no_rate().unwrap().contains("services"));
    t.right = 34;
    assert!(t.no_rate().unwrap().contains("needed"));
}

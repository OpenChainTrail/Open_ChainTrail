//! The sources of a Bitcoin check asked side by side, each at its own pace.
//!
//! Most of what a check asks is a **proof**: a transaction's bytes, a block header, a Merkle
//! proof. Each shows by itself whether it is right (`check.rs` hashes it), so it does not matter
//! which source serves it, and one is enough. The rest is **agreement**, which every source is
//! asked for. Asked one after another, a check waited for its first source's pace while the
//! others stood idle (ADR-0120). Here the plan's requests are sent ahead, in its order: a source
//! gets those only it can answer, and between them the next proof nobody has asked for.
//!
//! The first source serves most proofs. The others help up to [`HELPS_MAX`]: blockstream.info
//! allows about 1,400 requests in a row and then refuses all for minutes, also those only it can
//! answer.
//!
//! This changes when a request is sent and which source serves a proof, never what is checked or
//! by which rule: `check.rs` asks for everything as before and judges every answer itself. An
//! answer it never asks for is dropped.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use ct_providers::{ProviderError, Result};
use futures_util::future::{Either, select};
use futures_util::stream::{FuturesUnordered, StreamExt};

use super::source::{Counts, MerkleProof, ProofSource, Spend};

/// Requests under way at one source. At the client's quarter of a second between two requests,
/// enough to keep that pace while answers take up to a second and a half.
const UNDER_WAY: usize = 6;
/// Answers read ahead and not yet used, at most.
const AHEAD_MAX: usize = 200;
/// A proof a source has not served for this long is asked of the next one too.
const PATIENCE: Duration = Duration::from_secs(5);
/// A source after the first is asked for proofs until its requests of the last [`HELPS_IN`] are this
/// many, whichever check they were for, those only it can answer in this check counted from its
/// start; and for none more in a check once it refused or held one back.
const HELPS_MAX: usize = 600;
const HELPS_IN: Duration = Duration::from_secs(20 * 60);

/// When each source after the first was asked, by its name, for as long as that counts.
static ASKED: Mutex<BTreeMap<String, VecDeque<Instant>>> = Mutex::new(BTreeMap::new());

/// How often `source` was asked lately; `now` counts one more.
fn asked_lately(source: &str, now: bool) -> usize {
    let mut all = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let times = all.entry(source.to_string()).or_default();
    while times.front().is_some_and(|t| t.elapsed() > HELPS_IN) {
        times.pop_front();
    }
    if now {
        times.push_back(Instant::now());
    }
    times.len()
}

/// One request to a source.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Ask {
    /// A transaction's bytes.
    Raw(String),
    Header(String),
    Merkle(String),
    BlockAt(u64),
    Spends(String),
    Counts(String),
}

impl Ask {
    /// Whether the answer proves itself, so that any one source will do.
    fn is_proof(&self) -> bool {
        matches!(self, Ask::Raw(_) | Ask::Header(_) | Ask::Merkle(_))
    }
}

pub(super) enum Answer {
    Bytes(Vec<u8>),
    Merkle(MerkleProof),
    Hash(String),
    Spends(Vec<Spend>),
    Counts(Counts),
}

/// A request and the source it is for.
type Sent = (usize, Ask);
type UnderWay<'a> = Pin<Box<dyn Future<Output = (Sent, Result<Answer>)> + Send + 'a>>;

pub(super) struct Shared<'a> {
    sources: &'a [&'a dyn ProofSource],
    /// What the plan will ask, in its order: per source what only it can say, and the proofs.
    each: Vec<VecDeque<(usize, Ask)>>,
    proofs: VecDeque<(usize, Ask)>,
    under_way: FuturesUnordered<UnderWay<'a>>,
    /// What `under_way` holds, and how much of it is at each source.
    sent: HashSet<Sent>,
    busy: Vec<usize>,
    /// Asked for once: never sent ahead again.
    seen: HashSet<Sent>,
    seen_proofs: HashSet<Ask>,
    ready: HashMap<Sent, Result<Answer>>,
    /// The proofs each source may still be asked for ahead.
    room: Vec<usize>,
}

impl<'a> Shared<'a> {
    pub(super) fn new(sources: &'a [&'a dyn ProofSource], plan: Vec<Ask>) -> Self {
        let mut each = vec![VecDeque::new(); sources.len()];
        let mut proofs = VecDeque::new();
        for (n, ask) in plan.into_iter().enumerate() {
            if ask.is_proof() {
                proofs.push_back((n, ask));
            } else {
                for list in &mut each {
                    list.push_back((n, ask.clone()));
                }
            }
        }
        let room = each.iter().enumerate().map(|(at, own)| match at {
            0 => usize::MAX,
            _ => HELPS_MAX.saturating_sub(own.len() + asked_lately(sources[at].name(), false)),
        });
        Shared {
            sources,
            room: room.collect(),
            each,
            proofs,
            under_way: FuturesUnordered::new(),
            sent: HashSet::new(),
            busy: vec![0; sources.len()],
            seen: HashSet::new(),
            seen_proofs: HashSet::new(),
            ready: HashMap::new(),
        }
    }

    fn send(&mut self, at: usize, ask: Ask) {
        let source = self.sources[at];
        self.seen.insert((at, ask.clone()));
        if ask.is_proof() {
            self.seen_proofs.insert(ask.clone());
            self.room[at] = self.room[at].saturating_sub(1);
        }
        self.sent.insert((at, ask.clone()));
        self.busy[at] += 1;
        if at > 0 {
            asked_lately(source.name(), true);
        }
        self.under_way.push(Box::pin(async move {
            let answer = match &ask {
                Ask::Raw(t) => source.raw_tx(t).await.map(Answer::Bytes),
                Ask::Header(h) => source.block_header(h).await.map(Answer::Bytes),
                Ask::Merkle(t) => source.merkle_proof(t).await.map(Answer::Merkle),
                Ask::BlockAt(h) => source.block_hash_at(*h).await.map(Answer::Hash),
                Ask::Spends(t) => source.outspends(t).await.map(Answer::Spends),
                Ask::Counts(a) => source.address_counts(a).await.map(Answer::Counts),
            };
            ((at, ask), answer)
        }));
    }

    /// Source `at` refused, or held a proof back: it helps no more. The first goes on, since
    /// the others may not take its place.
    fn tired(&mut self, at: usize) {
        if at > 0 {
            self.room[at] = 0;
        }
    }

    /// The next request of the plan for source `at`: what only it can say, or a proof nobody
    /// was asked for, whichever the check needs first.
    fn next_for(&mut self, at: usize) -> Option<Ask> {
        while let Some((_, a)) = self.each[at].front()
            && self.seen.contains(&(at, a.clone()))
        {
            self.each[at].pop_front();
        }
        while let Some((_, a)) = self.proofs.front()
            && self.seen_proofs.contains(a)
        {
            self.proofs.pop_front();
        }
        let own = self.each[at].front().map(|(n, _)| *n);
        let proof = self.proofs.front().map(|(n, _)| *n);
        let proof = proof.filter(|_| self.room[at] > 0);
        let from = match (own, proof) {
            (Some(o), Some(p)) if p < o => &mut self.proofs,
            (Some(_), _) => &mut self.each[at],
            (None, Some(_)) => &mut self.proofs,
            (None, None) => return None,
        };
        from.pop_front().map(|(_, a)| a)
    }

    /// Sends what the plan asks next, to every source with room.
    fn fill(&mut self) {
        loop {
            let mut any = false;
            for at in 0..self.sources.len() {
                if self.busy[at] < UNDER_WAY
                    && self.ready.len() + self.sent.len() < AHEAD_MAX
                    && let Some(ask) = self.next_for(at)
                {
                    self.send(at, ask);
                    any = true;
                }
            }
            if !any {
                return;
            }
        }
    }

    fn arrived(&mut self, (sent, answer): (Sent, Result<Answer>)) {
        self.sent.remove(&sent);
        self.busy[sent.0] -= 1;
        if answer.as_ref().is_err_and(ProviderError::is_transient) {
            self.tired(sent.0);
        }
        self.ready.insert(sent, answer);
    }

    /// Source `at`'s own answer: read ahead, under way, or asked for now.
    pub(super) async fn of(&mut self, at: usize, ask: &Ask) -> Result<Answer> {
        let key = (at, ask.clone());
        loop {
            if let Some(answer) = self.ready.remove(&key) {
                self.fill();
                return answer;
            }
            if !self.sent.contains(&key) {
                self.send(at, ask.clone());
            }
            self.fill();
            if let Some(done) = self.under_way.next().await {
                self.arrived(done);
            }
        }
    }

    /// A proof from whichever source serves it first, and which that was. An error where the
    /// source asked had none; the caller asks the others.
    pub(super) async fn any(&mut self, ask: &Ask) -> (usize, Result<Answer>) {
        let mut late = pin!(tokio::time::sleep(PATIENCE));
        loop {
            let mut ready: Vec<usize> = (0..self.sources.len())
                .filter(|at| self.ready.contains_key(&(*at, ask.clone())))
                .collect();
            let waiting =
                |s: &Self| (0..s.sources.len()).any(|at| s.sent.contains(&(at, ask.clone())));
            // An answer before a failure, and a failure only once nobody else is still asked.
            ready.sort_by_key(|at| self.ready[&(*at, ask.clone())].is_err());
            if let Some(&at) = ready.first()
                && (self.ready[&(at, ask.clone())].is_ok() || !waiting(self))
                && let Some(answer) = self.ready.remove(&(at, ask.clone()))
            {
                self.fill();
                return (at, answer);
            }
            if !waiting(self) {
                self.send(0, ask.clone());
            }
            self.fill();
            let next = match select(self.under_way.next(), late.as_mut()).await {
                Either::Left((done, _)) => done,
                Either::Right(_) => {
                    late.set(tokio::time::sleep(PATIENCE));
                    let (slow, others): (Vec<usize>, Vec<usize>) = (0..self.sources.len())
                        .partition(|at| self.sent.contains(&(*at, ask.clone())));
                    slow.into_iter().for_each(|at| self.tired(at));
                    if let Some(&at) = others.first() {
                        self.send(at, ask.clone());
                    }
                    None
                }
            };
            if let Some(done) = next {
                self.arrived(done);
            }
        }
    }

    /// Waits for `work`, a request made elsewhere, while what is under way goes on.
    pub(super) async fn during<T>(&mut self, work: impl Future<Output = T>) -> T {
        let mut work = pin!(work);
        loop {
            self.fill();
            if self.under_way.is_empty() {
                return work.await;
            }
            match select(work.as_mut(), self.under_way.next()).await {
                Either::Left((out, _)) => return out,
                Either::Right((Some(done), _)) => self.arrived(done),
                Either::Right((None, _)) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::Instant;

    use super::*;

    const PACE: Duration = Duration::from_millis(250);

    /// A source that takes one request each quarter of a second and answers a tenth later.
    #[derive(Default)]
    struct Paced {
        /// Its own in each test: what was asked lately is kept by name.
        name: &'static str,
        next: Mutex<Option<Instant>>,
        asked: Mutex<Vec<String>>,
        /// Refuses this many proofs, each after half a minute of tries.
        refuses: Mutex<usize>,
        /// Holds the first proof back for this long.
        holds: Mutex<Option<Duration>>,
    }

    impl Paced {
        async fn answer(&self, what: String) -> Result<()> {
            let proof = what.starts_with("raw");
            self.asked.lock().unwrap().push(what);
            let at = {
                let mut next = self.next.lock().unwrap();
                let at = next.unwrap_or_else(Instant::now).max(Instant::now());
                *next = Some(at + PACE);
                at
            };
            tokio::time::sleep_until(at + Duration::from_millis(100)).await;
            if !proof {
                return Ok(());
            }
            let held = self.holds.lock().unwrap().take();
            if let Some(held) = held {
                tokio::time::sleep(held).await;
            }
            let refused = {
                let mut left = self.refuses.lock().unwrap();
                let refused = *left > 0;
                *left = left.saturating_sub(1);
                refused
            };
            if refused {
                tokio::time::sleep(Duration::from_secs(30)).await;
                return Err(ProviderError::RateLimited("paced".into()));
            }
            Ok(())
        }

        fn asked(&self, of: &str) -> usize {
            let asked = self.asked.lock().unwrap();
            asked.iter().filter(|a| a.starts_with(of)).count()
        }
    }

    #[async_trait::async_trait]
    impl ProofSource for Paced {
        fn name(&self) -> &str {
            self.name
        }
        async fn tip_height(&self) -> Result<u64> {
            unimplemented!()
        }
        async fn raw_tx(&self, txid: &str) -> Result<Vec<u8>> {
            self.answer(format!("raw {txid}")).await?;
            Ok(txid.as_bytes().to_vec())
        }
        async fn merkle_proof(&self, _: &str) -> Result<MerkleProof> {
            unimplemented!()
        }
        async fn block_hash_at(&self, height: u64) -> Result<String> {
            self.answer(format!("at {height}")).await?;
            Ok(height.to_string())
        }
        async fn block_header(&self, _: &str) -> Result<Vec<u8>> {
            unimplemented!()
        }
        async fn tx_block(&self, _: &str) -> Result<Option<(u64, String)>> {
            unimplemented!()
        }
        async fn outspends(&self, _: &str) -> Result<Vec<Spend>> {
            unimplemented!()
        }
        async fn address_counts(&self, _: &str) -> Result<Counts> {
            unimplemented!()
        }
    }

    fn paced(name: &'static str) -> Paced {
        Paced {
            name,
            ..Default::default()
        }
    }

    /// Asks for `proofs` transactions, and after each tenth for a block of both sources; every
    /// answer must be the one asked for. How long it took.
    async fn check(a: &Paced, b: &Paced, proofs: u64) -> Duration {
        let mut plan = Vec::new();
        for n in 0..proofs {
            plan.push(Ask::Raw(n.to_string()));
            if n % 10 == 9 {
                plan.push(Ask::BlockAt(n));
            }
        }
        let sources: [&dyn ProofSource; 2] = [a, b];
        let mut shared = Shared::new(&sources, plan.clone());
        let began = Instant::now();
        for ask in &plan {
            if let Ask::Raw(txid) = ask {
                let (at, mut answer) = shared.any(ask).await;
                if answer.is_err() {
                    answer = shared.of(1 - at, ask).await;
                }
                assert!(matches!(answer, Ok(Answer::Bytes(b)) if b == txid.as_bytes()));
            } else {
                for at in 0..2 {
                    assert!(matches!(shared.of(at, ask).await, Ok(Answer::Hash(_))));
                }
            }
        }
        began.elapsed()
    }

    #[tokio::test(start_paused = true)]
    async fn proofs_are_shared_and_every_source_is_asked_for_the_rest() {
        let (a, b) = (paced("a"), paced("b-shared"));
        let took = check(&a, &b, 400).await;
        // One source would take 440 quarters of a second for its part alone, 110 seconds.
        assert!(took < Duration::from_secs(62), "{took:?}");
        // Each proof asked for once, the blocks of both.
        assert_eq!(a.asked("raw") + b.asked("raw"), 400);
        assert_eq!((a.asked("at"), b.asked("at")), (40, 40));
        assert!(a.asked("raw").abs_diff(b.asked("raw")) < 20);
    }

    #[tokio::test(start_paused = true)]
    async fn the_second_source_helps_only_so_far() {
        let (a, b) = (paced("a"), paced("b-capped"));
        check(&a, &b, 2_000).await;
        assert_eq!((b.asked("at"), b.asked("raw")), (200, HELPS_MAX - 200));
        assert_eq!(a.asked("raw") + b.asked("raw"), 2_000);
        // The next check soon after gets no help; what only the second can say is asked as ever.
        check(&a, &b, 100).await;
        assert_eq!((b.asked("at"), b.asked("raw")), (210, HELPS_MAX - 200));
        // A check whose agreement alone is past it: no proof from the second source.
        let (a, b) = (paced("a"), paced("b-agrees"));
        check(&a, &b, 7_000).await;
        assert_eq!((b.asked("at"), b.asked("raw")), (700, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn a_source_that_refuses_serves_no_proof_for_a_while_and_the_other_does() {
        let (a, b) = (paced("a"), paced("b-refuses"));
        *b.refuses.lock().unwrap() = usize::MAX;
        let took = check(&a, &b, 400).await;
        assert!(took < Duration::from_secs(150), "{took:?}");
        // What was under way when it first refused, not the half.
        assert!(b.asked("raw") <= UNDER_WAY, "{}", b.asked("raw"));
        assert_eq!((a.asked("raw"), b.asked("at")), (400, 40));
    }

    #[tokio::test(start_paused = true)]
    async fn a_proof_held_back_is_asked_of_the_other_source() {
        let (a, b) = (paced("a"), paced("b-holds"));
        *a.holds.lock().unwrap() = Some(Duration::from_secs(600));
        let took = check(&a, &b, 400).await;
        assert!(took < Duration::from_secs(70), "{took:?}");
        assert_eq!(a.asked("raw") + b.asked("raw"), 401);
    }

    #[tokio::test(start_paused = true)]
    async fn what_is_under_way_goes_on_during_other_work() {
        let (a, b) = (paced("a"), paced("b-during"));
        let sources: [&dyn ProofSource; 2] = [&a, &b];
        let plan: Vec<Ask> = (0..20).map(|n| Ask::Raw(n.to_string())).collect();
        let mut shared = Shared::new(&sources, plan.clone());
        shared
            .during(tokio::time::sleep(Duration::from_secs(10)))
            .await;
        let began = Instant::now();
        for ask in &plan {
            assert!(shared.any(ask).await.1.is_ok());
        }
        assert_eq!(began.elapsed(), Duration::ZERO);
    }
}

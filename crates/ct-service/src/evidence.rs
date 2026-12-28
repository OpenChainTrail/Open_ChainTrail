//! The facts a trace read, kept so they can be verified (ADR-0016): in memory for the traces
//! of this app run, and in the case folder for saved traces.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ct_trace::account::testing::AccountRecording;
use ct_trace::testing::Recording;
use serde::{Deserialize, Serialize};

/// `format` of an evidence file.
pub const EVIDENCE_FORMAT: &str = "chaintrail-evidence";
/// `version` of the evidence files this ChainTrail writes, and the highest it reads.
pub const EVIDENCE_VERSION: u32 = 1;
/// Traces of this run whose evidence is kept in memory (the oldest are dropped).
const KEEP: usize = 16;
/// How [`Evidence::from_file`]'s answer begins for a file of a newer version (not damaged).
pub(crate) const NEWER_RECORD: &str = "written by a newer version of OpenChainTrail";

/// Everything a trace read from its data source.
#[derive(Debug, Clone)]
pub enum Evidence {
    Bitcoin { recording: Recording },
    Account { recording: AccountRecording },
}

/// The file: one plain field per kind. (An internally tagged or flattened layout would make
/// serde buffer the content, which cannot hold the u128 amounts of address summaries.)
#[derive(Serialize, Deserialize)]
struct EvidenceFile {
    format: String,
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bitcoin: Option<Recording>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    account: Option<AccountRecording>,
}

/// [`EvidenceFile`] as written: the same fields in the same order, borrowing the recording
/// rather than copying it (a large trace's record is tens of MB).
#[derive(Serialize)]
struct EvidenceFileRef<'a> {
    format: &'a str,
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    bitcoin: Option<&'a Recording>,
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<&'a AccountRecording>,
}

impl Evidence {
    pub fn to_file(&self) -> Vec<u8> {
        let (bitcoin, account) = match self {
            Evidence::Bitcoin { recording } => (Some(recording), None),
            Evidence::Account { recording } => (None, Some(recording)),
        };
        serde_json::to_vec(&EvidenceFileRef {
            format: EVIDENCE_FORMAT,
            version: EVIDENCE_VERSION,
            bitcoin,
            account,
        })
        .unwrap_or_default()
    }

    /// The file as written before [`EvidenceFileRef`]: through an owned copy.
    #[cfg(test)]
    fn to_file_owned(&self) -> Vec<u8> {
        let (bitcoin, account) = match self {
            Evidence::Bitcoin { recording } => (Some(recording.clone()), None),
            Evidence::Account { recording } => (None, Some(recording.clone())),
        };
        serde_json::to_vec(&EvidenceFile {
            format: EVIDENCE_FORMAT.into(),
            version: EVIDENCE_VERSION,
            bitcoin,
            account,
        })
        .unwrap_or_default()
    }

    pub fn from_file(bytes: &[u8]) -> Result<Self, String> {
        // The version first, read by itself: a newer version's file may not fit this one's
        // fields, and must be called newer, not damaged.
        #[derive(Deserialize)]
        struct Head {
            format: String,
            version: u32,
        }
        let head: Head = serde_json::from_slice(bytes).map_err(crate::error::short_reason)?;
        if head.format != EVIDENCE_FORMAT {
            return Err(format!("not an evidence file ({})", head.format));
        }
        if head.version > EVIDENCE_VERSION {
            return Err(format!(
                "{NEWER_RECORD} (format version {}); update OpenChainTrail to read it",
                head.version
            ));
        }
        let f: EvidenceFile = serde_json::from_slice(bytes).map_err(crate::error::short_reason)?;
        match (f.bitcoin, f.account) {
            (Some(recording), None) => Ok(Evidence::Bitcoin { recording }),
            (None, Some(recording)) => Ok(Evidence::Account { recording }),
            _ => Err("an evidence file holds exactly one recording".into()),
        }
    }
}

/// The outcome of a "Verify facts" run, as the case's activity log keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckTally {
    pub passed: bool,
    /// Facts an independent source confirmed: with none, nothing was checked, whatever ran.
    pub confirmed: usize,
    pub wrong: usize,
    pub unverified: usize,
    pub gaps: usize,
    /// When the check ran (Unix seconds).
    pub verified_at: u64,
    /// A saved trace's result made again from its facts is not the one it shows (ADR-0088
    /// part B).
    pub differs: bool,
    /// Which facts it covered. A check of the answer's facts only, or of the payment alone
    /// (ADR-0093): `passed` is then always false, and `answer_passed` says whether those facts
    /// were all right.
    pub scope: ct_verify::CheckScope,
    pub answer_passed: bool,
    /// The person stopped it before it finished.
    pub stopped: bool,
}

impl CheckTally {
    pub fn of(v: &ct_verify::Verification) -> Self {
        CheckTally {
            passed: v.passed(),
            confirmed: v.confirmed(),
            wrong: v.count(ct_verify::Severity::Mismatch),
            unverified: v.count(ct_verify::Severity::Unverified),
            gaps: v.gaps.len(),
            verified_at: v.verified_at,
            differs: v.result_differs(),
            scope: v.scope,
            answer_passed: v.answer_passed(),
            stopped: v.gaps.iter().any(|g| g.starts_with(STOPPED)),
        }
    }

    /// Whether this check, the later one, takes the place of `earlier` as what is known of the
    /// facts. One that found something wrong always does. A check that was stopped, or of
    /// fewer facts, never replaces a finished check of more: it says less (the page and
    /// the case report decide the same way, `laterCheck` in `app/ui/src/lib/verification.ts` and
    /// `latestVerification` in `caseChecks.ts`).
    pub fn replaces(&self, earlier: &CheckTally) -> bool {
        self.wrong > 0
            || self.differs
            || earlier.confirmed == 0
            || earlier.stopped
            || !(self.stopped || self.scope < earlier.scope)
    }
}

/// How the verifier's gap for a check the person stopped begins.
const STOPPED: &str = "stopped by the user";

/// One trace's evidence, with the latest check of exactly these facts in this run.
struct Held {
    id: String,
    evidence: Arc<Evidence>,
    check: Option<CheckTally>,
    /// That latest check in full, so a page opened again (a reload, the link of a trace of this
    /// run) and every export from it say what it found (before: a check run, then
    /// lost to the PDF and the evidence bundle after a reload).
    verification: Option<Arc<ct_verify::Verification>>,
    /// Where this trace was saved in this run: (case id, saved trace id). A check that runs
    /// after "Save to case" is recorded there too.
    saved: Vec<(String, String)>,
    /// The answers as received that name the report's transactions (ADR-0072): held for the
    /// newest [`crate::answers::ANSWERS_KEEP`] traces only, never written anywhere.
    answers: Option<Arc<crate::answers::HeldAnswers>>,
    /// The facts its answer rests on: what a check of the answer only checks (ADR-0093).
    answer: Option<Arc<ct_verify::AnswerFacts>>,
}

#[derive(Default)]
pub struct EvidenceStore {
    items: Mutex<VecDeque<Held>>,
    next: Mutex<u64>,
}

impl EvidenceStore {
    /// Keep a trace's evidence; its id goes into the trace's record.
    pub fn put(&self, e: Evidence) -> String {
        let n = {
            let mut n = self.next.lock().unwrap_or_else(|e| e.into_inner());
            *n += 1;
            *n
        };
        let id = format!("e{}-{n}", crate::now_secs());
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.push_back(Held {
            id: id.clone(),
            evidence: Arc::new(e),
            check: None,
            verification: None,
            saved: Vec::new(),
            answers: None,
            answer: None,
        });
        // The oldest facts without a check go first: a trace whose facts were checked is
        // never dropped before an unchecked one (the newest, just put, always stays).
        while items.len() > KEEP {
            let older = items.len() - 1;
            let unchecked = items
                .iter()
                .take(older)
                .position(|h| h.check.is_none() && h.verification.is_none());
            items.remove(unchecked.unwrap_or(0));
        }
        id
    }

    /// Hold again the facts of a result kept from an earlier run (`recent.rs`), under the id
    /// the result carries. Nothing held is dropped for them: they are put before this run's.
    pub fn restore(&self, id: &str, e: Evidence) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if items.len() >= KEEP || items.iter().any(|h| h.id == id) {
            return;
        }
        items.push_front(Held {
            id: id.to_string(),
            evidence: Arc::new(e),
            check: None,
            verification: None,
            saved: Vec::new(),
            answers: None,
            answer: None,
        });
    }

    /// Whether a check of these facts is held (a quick one counts: it is a check the person ran).
    pub fn has_check(&self, id: &str) -> bool {
        self.items
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|h| h.id == id && (h.check.is_some() || h.verification.is_some()))
    }

    pub fn get(&self, id: &str) -> Option<Arc<Evidence>> {
        self.items
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|h| h.id == id)
            .map(|h| h.evidence.clone())
    }

    /// Keep the facts a held trace's answer rests on, for a check of those only (ADR-0093).
    pub fn set_answer(&self, id: &str, answer: ct_verify::AnswerFacts) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = items.iter_mut().find(|h| h.id == id) {
            held.answer = Some(Arc::new(answer));
        }
    }

    /// The facts a held trace's answer rests on, when kept.
    pub fn answer(&self, id: &str) -> Option<Arc<ct_verify::AnswerFacts>> {
        self.items
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|h| h.id == id)
            .and_then(|h| h.answer.clone())
    }

    /// Remember a check of a held trace's facts, so that saving the trace into a case
    /// afterwards records it there, and in full for the page opened again
    /// ([`Self::verification`]); not where an earlier check says more ([`CheckTally::replaces`]).
    pub fn set_verification(&self, id: &str, v: &ct_verify::Verification) {
        let tally = CheckTally::of(v);
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = items.iter_mut().find(|h| h.id == id)
            && held.check.is_none_or(|c| tally.replaces(&c))
        {
            held.check = Some(tally);
            held.verification = Some(Arc::new(v.clone()));
        }
    }

    #[cfg(test)]
    pub fn set_check(&self, id: &str, check: CheckTally) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = items.iter_mut().find(|h| h.id == id) {
            held.check = Some(check);
        }
    }

    /// The latest check of a held trace's facts in this run, in full, if any.
    pub fn verification(&self, id: &str) -> Option<Arc<ct_verify::Verification>> {
        self.items
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|h| h.id == id)
            .and_then(|h| h.verification.clone())
    }

    /// The latest check of a held trace's facts in this run, if any.
    pub fn check(&self, id: &str) -> Option<CheckTally> {
        self.items
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|h| h.id == id)
            .and_then(|h| h.check)
    }

    /// Remember that a held trace was saved into a case, so that a check of its facts made
    /// afterwards on the trace's own page is recorded in that case.
    pub fn note_saved(&self, id: &str, case: &str, trace: &str) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = items.iter_mut().find(|h| h.id == id) {
            held.saved.push((case.to_string(), trace.to_string()));
        }
    }

    /// Hold a trace's answers as received (ADR-0072); the older traces' answers beyond the
    /// newest [`crate::answers::ANSWERS_KEEP`] are let go.
    pub(crate) fn set_answers(&self, id: &str, answers: crate::answers::HeldAnswers) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = items.iter_mut().find(|h| h.id == id) {
            held.answers = Some(Arc::new(answers));
        }
        let mut newer = 0;
        for held in items.iter_mut().rev() {
            if held.answers.is_some() {
                newer += 1;
                if newer > crate::answers::ANSWERS_KEEP {
                    held.answers = None;
                }
            }
        }
    }

    /// Lets every trace's facts, their checks and the answers as received go ("Forget my data").
    pub(crate) fn clear(&self) {
        self.items.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Lets one trace's facts go.
    pub(crate) fn remove(&self, id: &str) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.retain(|h| h.id != id);
    }

    /// A held trace's answers as received, if they are still held.
    pub(crate) fn answers(&self, id: &str) -> Option<Arc<crate::answers::HeldAnswers>> {
        self.items
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|h| h.id == id)
            .and_then(|h| h.answers.clone())
    }

    /// Where a held trace was saved in this run: (case id, saved trace id), oldest first.
    pub fn saved(&self, id: &str) -> Vec<(String, String)> {
        self.items
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|h| h.id == id)
            .map(|h| h.saved.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_files_keep_large_amounts() {
        // Address summaries carry u128 amounts (found by a live check: a layout that serde
        // buffers could not read them back).
        let a = ct_core::Address::parse(
            ct_core::Chain::Bitcoin,
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        )
        .unwrap();
        let mut recording = Recording::default();
        recording.summaries.insert(
            a.to_string(),
            ct_core::AddressSummary {
                address: a,
                tx_count: 1,
                received_outputs: 1,
                received: u128::from(u64::MAX) * 1_000,
                spent_outputs: 0,
                spent: 0,
                unconfirmed_tx_count: 0,
                unconfirmed_delta: 0,
            },
        );
        recording.tip_height = Some(978_000);
        let file = Evidence::Bitcoin { recording }.to_file();
        let Evidence::Bitcoin { recording } = Evidence::from_file(&file).unwrap() else {
            panic!("kind changed");
        };
        assert_eq!(
            recording.summaries.values().next().unwrap().received,
            u128::from(u64::MAX) * 1_000
        );
        assert_eq!(recording.tip_height, Some(978_000));
        assert!(Evidence::from_file(br#"{"format":"other","version":1}"#).is_err());
        // A newer version's file is refused as such, whatever else it holds.
        let mut newer: serde_json::Value = serde_json::from_slice(&file).unwrap();
        newer["version"] = serde_json::json!(EVIDENCE_VERSION + 1);
        let e = Evidence::from_file(&serde_json::to_vec(&newer).unwrap()).unwrap_err();
        assert!(e.contains("newer version"), "{e}");
    }

    /// Only the newest traces' answers are held (ADR-0072); the evidence itself stays.
    #[test]
    fn answers_are_held_for_the_newest_traces_only() {
        let store = EvidenceStore::default();
        let ids: Vec<String> = (0..crate::answers::ANSWERS_KEEP + 2)
            .map(|_| {
                let id = store.put(Evidence::Bitcoin {
                    recording: Recording::default(),
                });
                store.set_answers(&id, crate::answers::HeldAnswers::default());
                id
            })
            .collect();
        let held: Vec<bool> = ids.iter().map(|id| store.answers(id).is_some()).collect();
        assert_eq!(held, [false, false, true, true, true, true]);
        assert!(ids.iter().all(|id| store.get(id).is_some()));
        assert!(store.answers("e0-0").is_none());
        // "Forget my data" lets them all go, and the facts with them.
        store.clear();
        assert!(ids.iter().all(|id| store.get(id).is_none()));
    }

    /// When the store is full, facts without a check go before checked ones, however old.
    #[test]
    fn checked_facts_are_not_dropped_before_unchecked_ones() {
        let store = EvidenceStore::default();
        let put = || {
            store.put(Evidence::Bitcoin {
                recording: Recording::default(),
            })
        };
        let tally = CheckTally {
            passed: true,
            confirmed: 1,
            wrong: 0,
            unverified: 0,
            gaps: 0,
            verified_at: 1,
            differs: false,
            scope: ct_verify::CheckScope::All,
            answer_passed: false,
            stopped: false,
        };
        let checked = put();
        store.set_check(&checked, tally);
        assert!(store.has_check(&checked));
        let second = put();
        assert!(!store.has_check(&second));
        let rest: Vec<String> = (0..KEEP).map(|_| put()).collect();
        // KEEP + 2 were put: the two oldest unchecked went, the checked one stayed.
        assert!(store.get(&checked).is_some());
        assert!(store.get(&second).is_none());
        assert!(store.get(&rest[0]).is_none());
        assert!(rest[1..].iter().all(|id| store.get(id).is_some()));
        // All checked: the oldest goes, never the one just put.
        for id in &rest[1..] {
            store.set_check(id, tally);
        }
        let newest = put();
        assert!(store.get(&checked).is_none());
        assert!(store.get(&newest).is_some());
    }

    /// A stopped check that found nothing wrong says less than one that finished: it never takes
    /// its place. One that found a wrong fact always does.
    #[test]
    fn a_stopped_check_does_not_replace_a_finished_one() {
        let done = CheckTally {
            passed: false,
            confirmed: 5,
            wrong: 0,
            unverified: 0,
            gaps: 0,
            verified_at: 1,
            differs: false,
            scope: ct_verify::CheckScope::Answer,
            answer_passed: true,
            stopped: false,
        };
        let stopped = CheckTally {
            scope: ct_verify::CheckScope::All,
            answer_passed: false,
            gaps: 1,
            stopped: true,
            ..done
        };
        let full = CheckTally {
            passed: true,
            scope: ct_verify::CheckScope::All,
            ..done
        };
        assert!(!stopped.replaces(&done));
        assert!(!stopped.replaces(&full));
        assert!(!done.replaces(&full));
        // The payment alone says less than the answer's facts.
        let payment = CheckTally {
            scope: ct_verify::CheckScope::Payment,
            ..done
        };
        assert!(!payment.replaces(&done) && !payment.replaces(&full));
        assert!(done.replaces(&payment) && payment.replaces(&payment));
        assert!(full.replaces(&done));
        assert!(done.replaces(&stopped));
        assert!(stopped.replaces(&stopped));
        assert!(
            CheckTally {
                wrong: 1,
                ..stopped
            }
            .replaces(&full)
        );
        // An earlier check that confirmed nothing is no result to keep.
        assert!(stopped.replaces(&CheckTally {
            confirmed: 0,
            ..done
        }));
    }

    /// The borrowing writer writes the same bytes as the owned layout, for both kinds, and
    /// they read back.
    #[test]
    fn written_without_a_copy_byte_for_byte() {
        let a = ct_core::Address::parse(
            ct_core::Chain::Bitcoin,
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        )
        .unwrap();
        let mut recording = Recording::default();
        recording.summaries.insert(
            a.to_string(),
            ct_core::AddressSummary {
                address: a,
                tx_count: 2,
                received_outputs: 2,
                received: 5_000_000_000,
                spent_outputs: 1,
                spent: 1,
                unconfirmed_tx_count: 0,
                unconfirmed_delta: 0,
            },
        );
        recording.tip_height = Some(1);
        let btc = Evidence::Bitcoin { recording };
        assert_eq!(btc.to_file(), btc.to_file_owned());
        assert!(matches!(
            Evidence::from_file(&btc.to_file()),
            Ok(Evidence::Bitcoin { .. })
        ));
        let account = Evidence::Account {
            recording: AccountRecording {
                chain: Some(ct_core::Chain::Tron),
                tip_height: Some(7),
                ..AccountRecording::default()
            },
        };
        assert_eq!(account.to_file(), account.to_file_owned());
        let Ok(Evidence::Account { recording }) = Evidence::from_file(&account.to_file()) else {
            panic!("kind changed");
        };
        assert_eq!(recording.tip_height, Some(7));
    }
}

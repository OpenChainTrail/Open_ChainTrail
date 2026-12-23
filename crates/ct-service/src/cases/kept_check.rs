//! The latest "Verify facts" of a saved trace, kept whole beside it (ADR-0093 addendum of
//! 2026-12-23): `traces/<trace id>.check.json`. A report made from the saved trace prints this
//! check instead of asking the same sources the same questions again, after a restart too.
//!
//! It is bound to what was checked: SHA-256 of the saved request and result, and of the record
//! of its facts. It is handed out only while both files still give these, and only by the version
//! of ChainTrail that made it. It is never part of an export and never read from an import: an
//! imported trace has a check only once it was checked here.

use serde::{Deserialize, Serialize};

use super::{CaseStore, SavedTrace, check_trace_id};
use crate::error::{Result, ServiceError};
use crate::evidence::CheckTally;
use crate::fsutil::write_atomic_no_backup;
use crate::views::VerificationView;

const FORMAT: &str = "chaintrail-check";
const VERSION: u32 = 1;

/// What a check was of: a saved trace's request and result, and the record of its facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CheckedOf {
    /// SHA-256 of the request and the result as saved (not of what was on screen, which the
    /// person may change afterwards).
    result: String,
    /// SHA-256 of the evidence file.
    pub(crate) facts: String,
}

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    app_version: String,
    of: CheckedOf,
    verification: VerificationView,
}

impl CaseStore {
    fn check_path(&self, id: &str, trace: &str) -> Result<std::path::PathBuf> {
        Ok(self
            .case_dir(id)?
            .join("traces")
            .join(format!("{}.check.json", check_trace_id(trace)?)))
    }

    /// What a check of this saved trace is of, as its files are now; `None`: it kept no facts.
    pub(crate) fn checked_of(&self, id: &str, trace: &str) -> Result<Option<CheckedOf>> {
        let Some(facts) = self.read_evidence(id, trace)? else {
            return Ok(None);
        };
        let SavedTrace { request, view, .. } = self.read_trace(id, trace)?;
        let result = serde_json::to_vec(&(request, view))
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        Ok(Some(CheckedOf {
            result: ct_providers::sha256_hex(&result),
            facts: ct_providers::sha256_hex(&facts),
        }))
    }

    /// Keeps a check of the saved trace, unless the one kept says more
    /// ([`CheckTally::replaces`]), it confirmed nothing, or the files are no longer those it was
    /// made of.
    pub(crate) fn keep_check(
        &self,
        id: &str,
        trace: &str,
        of: &CheckedOf,
        v: &VerificationView,
    ) -> Result<()> {
        let tally = CheckTally::of(v);
        if tally.confirmed == 0 && tally.wrong == 0 {
            return Ok(());
        }
        let _lock = self.lock(id)?;
        if !self.read(id)?.traces.iter().any(|t| t.id == trace)
            || self.checked_of(id, trace)?.as_ref() != Some(of)
        {
            return Ok(());
        }
        if self
            .kept_check(id, trace)
            .is_some_and(|k| !tally.replaces(&CheckTally::of(&k)))
        {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&File {
            format: FORMAT.into(),
            version: VERSION,
            app_version: crate::app_version(),
            of: of.clone(),
            verification: v.clone(),
        })
        .map_err(|e| ServiceError::internal(e.to_string()))?;
        write_atomic_no_backup(&self.check_path(id, trace)?, bytes)?;
        Ok(())
    }

    /// The check kept of exactly this saved trace; `None`: none, or its files are not those that
    /// were checked, or another version made it (whose checks may ask for less).
    pub(crate) fn kept_check(&self, id: &str, trace: &str) -> Option<VerificationView> {
        let bytes = std::fs::read(self.check_path(id, trace).ok()?).ok()?;
        let f: File = serde_json::from_slice(&bytes).ok()?;
        (f.format == FORMAT
            && f.version == VERSION
            && f.app_version == crate::app_version()
            && self.checked_of(id, trace).ok()?.as_ref() == Some(&f.of))
        .then_some(f.verification)
    }
}

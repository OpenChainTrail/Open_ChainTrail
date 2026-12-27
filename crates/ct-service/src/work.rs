//! Work that reads the chains, and "Forget my data" pressed while it runs. A trace that began
//! before the button was pressed went on writing: its lookups into the cache just emptied, and at
//! its end its result and its facts into the `recent` folder. Every command that reads holds a
//! [`Work`]; what began before the last "Forget my data" keeps nothing, and empties the cache
//! once more when it ends.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::AppService;

/// How often "Forget my data" was pressed in this run.
#[derive(Debug, Default)]
pub(crate) struct Forgets(AtomicU64);

impl Forgets {
    /// Said before anything is deleted: whatever ends from now on knows it.
    pub(crate) fn pressed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn count(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// One command that reads, from its start to its end (a stop or a fault too).
pub(crate) struct Work<'a> {
    service: &'a AppService,
    began: u64,
}

impl Work<'_> {
    /// Whether "Forget my data" was pressed since it began.
    pub(crate) fn forgotten(&self) -> bool {
        self.service.forgets.count() != self.began
    }
}

impl Drop for Work<'_> {
    fn drop(&mut self) {
        if !self.forgotten() {
            return;
        }
        // The whole cache, not this command's lookups alone: a cache may be emptied at any time.
        if let Some(store) = &self.service.store
            && let Err(e) = store.clear()
        {
            tracing::warn!(
                "the lookup cache could not be cleared again: {}",
                ct_providers::redact_ids(&e.to_string())
            );
        }
    }
}

impl AppService {
    pub(crate) fn work(&self) -> Work<'_> {
        Work {
            service: self,
            began: self.forgets.count(),
        }
    }
}

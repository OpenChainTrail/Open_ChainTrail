//! The last finished traces of this run of the app, kept in memory so that opening a trace's
//! link again (a reload, a new window) shows the result as it was traced instead of reading
//! every address again (review 4: a three-minute Tron trace ran again on reopening its link).
//!
//! Only what the same request gave is returned, with the time it was traced
//! (`generated_at`), and the UI says so beside a "Trace again" button. A trace stopped by the
//! user is not kept. Nothing is written to disk; "Forget my data" empties the list.

use std::collections::VecDeque;
use std::sync::Mutex;

use serde::Serialize;

use crate::views::{AccountTraceView, TraceView};

/// How many finished traces are kept: as many as the evidence store holds the facts of
/// (`evidence.rs`), so a result shown again still has its facts to check. A result is small
/// beside those facts: the recorded traces the UI's tests use are 4 kB to 750 kB as JSON, half
/// of them under 45 kB, so sixteen cost some megabytes at most.
pub const MAX_RECENT: usize = 16;

#[derive(Clone)]
enum Kept {
    Bitcoin(Box<TraceView>),
    Account(Box<AccountTraceView>),
}

impl Kept {
    /// The id of the facts it read, in the evidence store.
    fn evidence(&self) -> Option<&str> {
        match self {
            Kept::Bitcoin(v) => v.data.as_ref()?.evidence.as_deref(),
            Kept::Account(v) => v.data.as_ref()?.evidence.as_deref(),
        }
    }
}

#[derive(Default)]
pub struct RecentTraces {
    items: Mutex<VecDeque<(String, Kept)>>,
}

/// The request as the service reads it, so that two spellings of one request (a field left
/// out or given as null) are the same trace. `None` if it cannot be written, which keeps
/// nothing.
pub fn key<R: Serialize>(kind: &str, request: &R) -> Option<String> {
    serde_json::to_string(request)
        .ok()
        .map(|r| format!("{kind}:{r}"))
}

impl RecentTraces {
    /// `checked`: whether the facts with this evidence id have a check attached. When the
    /// list is full the oldest result without one goes first: a checked result is never
    /// dropped before an unchecked one (the newest, just put, always stays).
    fn put(&self, key: Option<String>, kept: Kept, checked: &dyn Fn(&str) -> bool) {
        let Some(key) = key else { return };
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.retain(|(k, _)| *k != key);
        items.push_back((key, kept));
        while items.len() > MAX_RECENT {
            let older = items.len() - 1;
            let unchecked = items
                .iter()
                .take(older)
                .position(|(_, k)| !k.evidence().is_some_and(checked));
            items.remove(unchecked.unwrap_or(0));
        }
    }

    fn get(&self, key: Option<String>) -> Option<Kept> {
        let key = key?;
        let items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    }

    pub fn put_bitcoin(
        &self,
        key: Option<String>,
        view: &TraceView,
        checked: &dyn Fn(&str) -> bool,
    ) {
        self.put(key, Kept::Bitcoin(Box::new(view.clone())), checked);
    }

    pub fn put_account(
        &self,
        key: Option<String>,
        view: &AccountTraceView,
        checked: &dyn Fn(&str) -> bool,
    ) {
        self.put(key, Kept::Account(Box::new(view.clone())), checked);
    }

    pub fn bitcoin(&self, key: Option<String>) -> Option<TraceView> {
        match self.get(key)? {
            Kept::Bitcoin(v) => Some(*v),
            Kept::Account(_) => None,
        }
    }

    pub fn account(&self, key: Option<String>) -> Option<AccountTraceView> {
        match self.get(key)? {
            Kept::Account(v) => Some(*v),
            Kept::Bitcoin(_) => None,
        }
    }

    pub fn clear(&self) {
        self.items.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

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

/// How many finished traces are kept. A view can be some megabytes.
pub const MAX_RECENT: usize = 8;

#[derive(Clone)]
enum Kept {
    Bitcoin(Box<TraceView>),
    Account(Box<AccountTraceView>),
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
    fn put(&self, key: Option<String>, kept: Kept) {
        let Some(key) = key else { return };
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.retain(|(k, _)| *k != key);
        items.push_back((key, kept));
        while items.len() > MAX_RECENT {
            items.pop_front();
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

    pub fn put_bitcoin(&self, key: Option<String>, view: &TraceView) {
        self.put(key, Kept::Bitcoin(Box::new(view.clone())));
    }

    pub fn put_account(&self, key: Option<String>, view: &AccountTraceView) {
        self.put(key, Kept::Account(Box::new(view.clone())));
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

//! Whether a saved trace's result hangs together: every link of its
//! graph joins two points the graph holds, no two points share a name, and a point's lead is
//! one of the trace's leads. The engine never writes a result that breaks one of these; a
//! damaged file, or one changed by hand, can, and the page would then fail to draw it with a
//! programmer's error. Checked on the result as stored (JSON), at saving, importing and opening.
//!
//! Then whether its amounts add up ([`sums`], ADR-0088 part B): the engine's accounting and
//! every amount its graph shows, which a file changed by hand can break while it still hangs
//! together (one lead's amount raised in the file, and the trace once printed 113% of
//! its seed as "every satoshi accounted for").

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;

use super::TraceKind;
use crate::views::{AccountTraceView, TraceView};

/// The first sum of a saved trace result that does not hold, in plain words
/// ([`ct_trace::sums`]); `None` when every one does, or when the result cannot be read as a
/// trace of its kind at all (said by whoever reads it as one: saving and importing refuse it,
/// opening hands the page what the file holds, as before).
pub(crate) fn sums(kind: TraceKind, view: &Value) -> Option<String> {
    match kind {
        TraceKind::Bitcoin => {
            let v = TraceView::deserialize(view).ok()?;
            ct_trace::sums::bitcoin_fault(&v.report, &v.graph)
        }
        TraceKind::Account => {
            let v = AccountTraceView::deserialize(view).ok()?;
            ct_trace::sums::account_fault(&v.report, &v.graph)
        }
    }
}

/// The words a result whose amounts do not add up is refused with.
pub(crate) fn sums_text(fault: &str) -> String {
    format!("its amounts do not add up: {fault}")
}

/// What is wrong with a saved trace result, in plain words; `None` when its parts agree.
pub(crate) fn damage(view: &Value) -> Option<&'static str> {
    let Some(nodes) = view.pointer("/graph/nodes").and_then(Value::as_array) else {
        return Some("it has no graph");
    };
    let Some(edges) = view.pointer("/graph/edges").and_then(Value::as_array) else {
        return Some("it has no graph");
    };
    let Some(leads) = view.pointer("/report/leads").and_then(Value::as_array) else {
        return Some("it has no list of leads");
    };
    let a_lead = |v: &Value| v.as_u64().is_some_and(|i| i < leads.len() as u64);
    let mut ids = HashSet::new();
    for n in nodes {
        let Some(id) = n.get("id").and_then(Value::as_str) else {
            return Some("a point of its graph has no name");
        };
        if !ids.insert(id) {
            return Some("two points of its graph have the same name");
        }
        if let Some(lead) = n.get("lead").filter(|l| !l.is_null()) {
            let others = lead.get("others").and_then(Value::as_array);
            if !lead.get("index").is_some_and(a_lead)
                || !others.is_none_or(|o| o.iter().all(a_lead))
            {
                return Some("a point of its graph names a lead the trace does not have");
            }
        }
    }
    for e in edges {
        for end in ["source", "target"] {
            if !e
                .get(end)
                .and_then(Value::as_str)
                .is_some_and(|id| ids.contains(id))
            {
                return Some("a link of its graph leads to a point the graph does not hold");
            }
        }
    }
    None
}

/// How much of a trace's text may be nothing a trace has: fields of another version, spaces.
const SPARE_BYTES: usize = 1024 * 1024;

/// Whether a trace's request is larger than any request is.
pub(super) fn request_is_large(request: &RawValue) -> bool {
    request.get().len() > SPARE_BYTES
}

/// Whether an imported trace carries far more text than the trace in it: megabytes in fields no
/// trace has, which would be held in memory and kept on disk without a word. Read here without
/// keeping such a field; what cannot be read as a trace is refused by the check after this one.
pub(super) fn carries_more(kind: TraceKind, request: &RawValue, view: &RawValue) -> bool {
    if request_is_large(request) {
        return true;
    }
    fn own_size<'a, T: serde::Deserialize<'a> + serde::Serialize>(raw: &'a str) -> Option<usize> {
        let read: T = serde_json::from_str(raw).ok()?;
        serde_json::to_vec(&read).ok().map(|v| v.len())
    }
    let raw = view.get();
    if raw.len() <= SPARE_BYTES {
        return false;
    }
    let own = match kind {
        TraceKind::Bitcoin => own_size::<TraceView>(raw),
        TraceKind::Account => own_size::<AccountTraceView>(raw),
    };
    // An export is written with spaces and line ends, up to about three times the bare text.
    own.is_some_and(|own| raw.len() > SPARE_BYTES + 4 * own)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn view() -> Value {
        json!({
            "report": { "leads": [{}, {}] },
            "graph": {
                "nodes": [
                    { "id": "a", "lead": null },
                    { "id": "b", "lead": { "index": 0, "others": [1] } },
                ],
                "edges": [{ "id": "e", "source": "a", "target": "b" }],
            },
        })
    }

    #[test]
    fn a_result_whose_parts_agree_is_sound() {
        assert_eq!(damage(&view()), None);
        // A lead without `others` (as older versions may write it) is sound too.
        let mut v = view();
        v["graph"]["nodes"][1]["lead"] = json!({ "index": 1 });
        assert_eq!(damage(&v), None);
    }

    /// A change to a sound result, and the words its damage is named by.
    type Damage = (fn(&mut Value), &'static str);

    #[test]
    fn each_kind_of_damage_is_named() {
        let cases: [Damage; 8] = [
            (
                |v| v["graph"]["edges"][0]["source"] = json!("x"),
                "leads to a point",
            ),
            (
                |v| v["graph"]["edges"][0]["target"] = json!(null),
                "leads to a point",
            ),
            (|v| v["graph"]["nodes"][1]["id"] = json!("a"), "same name"),
            (|v| v["graph"]["nodes"][0] = json!({}), "has no name"),
            (
                |v| v["graph"]["nodes"][1]["lead"]["index"] = json!(2),
                "names a lead",
            ),
            (
                |v| v["graph"]["nodes"][1]["lead"]["others"] = json!([7]),
                "names a lead",
            ),
            (|v| v["graph"] = json!(5), "no graph"),
            (|v| v["report"] = json!({}), "no list of leads"),
        ];
        for (change, said) in cases {
            let mut v = view();
            change(&mut v);
            let what = damage(&v).unwrap_or_else(|| panic!("{said}: not found in {v}"));
            assert!(what.contains(said), "{said}: {what}");
        }
    }
}

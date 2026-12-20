//! Every string an imported case file brings is checked as text typed here is (ADR-0090): a
//! saved trace's request and result may hold no character that reorders the text around it or
//! shows nothing ("Coin" + RLO + "esab" reads "Coinbase"), and the screen state kept with it (the
//! person's own marks among it) none that reorders text, as in their notes. The case's own text
//! (titles, notes, findings, the words on pictures) is checked where it is read, by `check_text`.
//!
//! One kind of text is the chain's, not a person's or a label source's: a token's own symbol
//! (`symbol`), as the trace read it from the token's contract. It is kept as it is; the app marks
//! a token whose symbol only looks like a known one (`lib/assets.ts`).

use serde_json::Value;

/// Where the first string of a trace's request or result with a hidden character sits, and that
/// character; `None` when all its text is plain.
pub(super) fn hidden_in_result(v: &Value) -> Option<(String, char)> {
    find(v, &mut String::new(), true, ct_core::text::hidden_char)
}

/// The same for the screen state kept with a saved trace: only a character that reorders text.
pub(super) fn hidden_in_screen(v: &Value) -> Option<(String, char)> {
    find(v, &mut String::new(), false, ct_core::text::reordering_char)
}

/// Depth first, in the file's order. The parser refuses nesting deeper than 128 levels, so the
/// recursion is bounded.
fn find(
    v: &Value,
    path: &mut String,
    symbols_kept: bool,
    test: fn(&str) -> Option<char>,
) -> Option<(String, char)> {
    match v {
        Value::String(s) => test(s).map(|c| (place(path), c)),
        Value::Array(items) => {
            let len = path.len();
            for (i, x) in items.iter().enumerate() {
                path.push_str(&format!("[{i}]"));
                let found = find(x, path, symbols_kept, test);
                path.truncate(len);
                if found.is_some() {
                    return found;
                }
            }
            None
        }
        Value::Object(fields) => {
            let len = path.len();
            for (k, x) in fields {
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(&ct_core::text::visible(k));
                let found = match test(k) {
                    Some(c) => Some((format!("{}, in the name of a field", place(path)), c)),
                    None if symbols_kept && k == "symbol" && x.is_string() => None,
                    None => find(x, path, symbols_kept, test),
                };
                path.truncate(len);
                if found.is_some() {
                    return found;
                }
            }
            None
        }
        _ => None,
    }
}

fn place(path: &str) -> String {
    if path.is_empty() {
        "its top".into()
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_first_hidden_character_and_where() {
        let v = json!({
            "report": { "leads": [
                { "title": "Plain", "asset": { "symbol": "\u{202E}USDT" } },
                { "label": { "entity": "Coin\u{202E}esab\u{202C}" } },
            ] },
        });
        assert_eq!(
            hidden_in_result(&v),
            Some(("report.leads[1].label.entity".into(), '\u{202E}'))
        );
        // A token's own symbol is the chain's text, kept as read; anywhere else it is not.
        let symbol_only = json!({ "asset": { "symbol": "\u{202E}USDT" }, "note": "x" });
        assert_eq!(hidden_in_result(&symbol_only), None);
        let in_a_note = json!({ "note": "swapped \u{202E}USDT" });
        assert_eq!(
            hidden_in_result(&in_a_note),
            Some(("note".into(), '\u{202E}'))
        );
        let zero_width = json!({ "nodes": [{ "label": "Bin\u{200B}ance" }] });
        assert_eq!(
            hidden_in_result(&zero_width),
            Some(("nodes[0].label".into(), '\u{200B}'))
        );
        let key = json!({ "a\u{2066}b": 1 });
        let (at, c) = hidden_in_result(&key).unwrap();
        assert_eq!(c, '\u{2066}');
        assert!(
            at.contains("a<U+2066>b") && at.contains("name of a field"),
            "{at}"
        );
        assert_eq!(
            hidden_in_result(&json!("\u{FEFF}")),
            Some(("its top".into(), '\u{FEFF}'))
        );
    }

    #[test]
    fn screen_state_refuses_only_what_reorders() {
        let marks = json!({ "ws": { "marks": [{ "text": "می\u{200C}خواهم" }] } });
        assert_eq!(hidden_in_screen(&marks), None);
        let turned = json!({ "ws": { "marks": [{ "text": "a\u{202E}b" }] } });
        assert_eq!(
            hidden_in_screen(&turned),
            Some(("ws.marks[0].text".into(), '\u{202E}'))
        );
    }
}

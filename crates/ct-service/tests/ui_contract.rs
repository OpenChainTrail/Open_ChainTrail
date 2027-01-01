//! The UI contract stays in step with the Rust types (ADR-0049).
//!
//! `app/ui/src/api/types.ts` is written by hand from the Rust types the UI receives. This test
//! reads both and fails when they drift:
//! - every serialised Rust struct that has an interface of the same name in `types.ts` must have
//!   the same field names there (a field the serialiser can leave out may be optional in
//!   TypeScript, but it must be present);
//! - every variant of an internally tagged Rust enum must appear in the TypeScript union of the
//!   same name as `<tag>: "<variant>"`;
//! - the command names agree in all three places: the HTTP server (`chaintrail serve`), the
//!   desktop shell's handler list and the UI's `Commands` table.
//!
//! The parsing is plain text, deliberately simple: the files follow rustfmt and Prettier layout.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// The Rust files whose serialised types the UI mirrors.
const RUST_FILES: &[&str] = &[
    "crates/ct-service/src/views.rs",
    "crates/ct-service/src/connect.rs",
    "crates/ct-service/src/cases.rs",
    "crates/ct-service/src/cases/memory.rs",
    "crates/ct-service/src/cases/pictures.rs",
    "crates/ct-service/src/cases/activity.rs",
    "crates/ct-service/src/cases/search.rs",
    "crates/ct-service/src/evidence.rs",
    "crates/ct-service/src/update.rs",
    "crates/ct-trace/src/report.rs",
    "crates/ct-trace/src/graph.rs",
    "crates/ct-trace/src/account/report.rs",
    "crates/ct-trace/src/account/graph.rs",
];

const TS_FILE: &str = "app/ui/src/api/types.ts";

/// Rust types that `types.ts` names differently (file, Rust name, TypeScript name). A Rust name
/// listed here is not compared with the TypeScript type of the same name.
const RENAMED: &[(&str, &str, &str)] = &[(
    "crates/ct-service/src/cases/memory.rs",
    "Finding",
    "CaseFinding",
)];

/// A Rust type as the serialiser writes it.
#[derive(Debug)]
enum RustType {
    /// Field names as serialised.
    Struct(BTreeSet<String>),
    /// Tag field and the serialised variant names.
    Tagged(String, BTreeSet<String>),
}

fn snake(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn attr_value(attrs: &str, key: &str) -> Option<String> {
    let at = attrs.find(&format!("{key} = \""))?;
    let rest = &attrs[at + key.len() + 4..];
    Some(rest[..rest.find('"')?].to_string())
}

/// Serialised structs and internally tagged enums of a rustfmt-formatted file, by name.
fn rust_types(src: &str) -> BTreeMap<String, RustType> {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = BTreeMap::new();
    let mut attrs = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("#[") {
            attrs.push_str(line);
            i += 1;
            continue;
        }
        if line.starts_with("///") || line.starts_with("//") {
            i += 1;
            continue;
        }
        let serialised = attrs.contains("Serialize");
        let item = line
            .strip_prefix("pub struct ")
            .map(|r| (true, r))
            .or_else(|| line.strip_prefix("pub enum ").map(|r| (false, r)));
        let item_attrs = std::mem::take(&mut attrs);
        let Some((is_struct, rest)) = item else {
            i += 1;
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !serialised || !line.trim_end().ends_with('{') {
            i += 1;
            continue;
        }
        let rename_all = attr_value(&item_attrs, "rename_all");
        // The item's body: lines at one indent until the closing brace at column 0.
        let mut body = Vec::new();
        i += 1;
        while i < lines.len() && lines[i] != "}" {
            body.push(lines[i]);
            i += 1;
        }
        if is_struct {
            out.insert(
                name,
                RustType::Struct(struct_fields(&body, rename_all.as_deref())),
            );
        } else if let Some(tag) = attr_value(&item_attrs, "tag") {
            if attr_value(&item_attrs, "content").is_some() {
                continue;
            }
            let mut variants = BTreeSet::new();
            let mut field_attrs = String::new();
            for l in &body {
                // Variants sit at four spaces; their fields deeper.
                let Some(v) = l.strip_prefix("    ") else {
                    continue;
                };
                if v.starts_with(' ') {
                    continue;
                }
                if v.starts_with("#[") {
                    field_attrs.push_str(v);
                    continue;
                }
                if v.starts_with("//") {
                    continue;
                }
                let vname: String = v
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if vname.is_empty() {
                    continue;
                }
                let attrs = std::mem::take(&mut field_attrs);
                let serial =
                    attr_value(&attrs, "rename").unwrap_or_else(|| match rename_all.as_deref() {
                        Some("snake_case") => snake(&vname),
                        Some("lowercase") => vname.to_lowercase(),
                        _ => vname.clone(),
                    });
                variants.insert(serial);
            }
            out.insert(name, RustType::Tagged(tag, variants));
        }
        i += 1;
    }
    out
}

fn struct_fields(body: &[&str], rename_all: Option<&str>) -> BTreeSet<String> {
    let mut fields = BTreeSet::new();
    let mut attrs = String::new();
    for l in body {
        let Some(f) = l.strip_prefix("    ") else {
            continue;
        };
        if f.starts_with(' ') {
            continue;
        }
        if f.starts_with("#[") {
            attrs.push_str(f);
            continue;
        }
        if f.starts_with("//") {
            continue;
        }
        let f = f.strip_prefix("pub ").unwrap_or(f);
        let Some(colon) = f.find(':') else {
            attrs.clear();
            continue;
        };
        let name = f[..colon].trim().trim_start_matches("r#").to_string();
        let field_attrs = std::mem::take(&mut attrs);
        if field_attrs.contains("skip)")
            || field_attrs.contains("skip,")
            || field_attrs.contains("skip_serializing)")
            || field_attrs.contains("flatten")
        {
            continue;
        }
        let serial = attr_value(&field_attrs, "rename").unwrap_or_else(|| match rename_all {
            Some("camelCase") => {
                let mut s = String::new();
                let mut up = false;
                for c in name.chars() {
                    if c == '_' {
                        up = true;
                    } else if up {
                        s.push(c.to_ascii_uppercase());
                        up = false;
                    } else {
                        s.push(c);
                    }
                }
                s
            }
            _ => name,
        });
        fields.insert(serial);
    }
    fields
}

/// A TypeScript declaration: the text of an interface body or a type alias.
struct TsDecl {
    interface: bool,
    text: String,
}

fn ts_decls(src: &str) -> BTreeMap<String, TsDecl> {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let decl = line
            .strip_prefix("export interface ")
            .map(|r| (true, r))
            .or_else(|| line.strip_prefix("export type ").map(|r| (false, r)));
        let Some((interface, rest)) = decl else {
            i += 1;
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let mut text = String::new();
        if interface {
            i += 1;
            while i < lines.len() && lines[i] != "}" {
                text.push_str(lines[i]);
                text.push('\n');
                i += 1;
            }
        } else {
            text.push_str(line);
            text.push('\n');
            // Prettier ends an alias with `;` at its last line, which is followed by a blank
            // line or the next declaration at column 0.
            while i + 1 < lines.len()
                && !lines[i + 1].is_empty()
                && lines[i + 1].starts_with([' ', '|'])
            {
                i += 1;
                text.push_str(lines[i]);
                text.push('\n');
            }
        }
        out.insert(name, TsDecl { interface, text });
        i += 1;
    }
    out
}

/// Top-level field names of an interface body (two-space indent).
fn ts_fields(body: &str) -> BTreeSet<String> {
    body.lines()
        .filter_map(|l| l.strip_prefix("  "))
        .filter(|l| !l.starts_with(' ') && !l.starts_with("/") && !l.starts_with('*'))
        .filter_map(|l| {
            let name: String = l
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let after = &l[name.len()..];
            (!name.is_empty() && (after.starts_with(':') || after.starts_with("?:")))
                .then_some(name)
        })
        .collect()
}

/// Rust types of the UI contract that types.ts does not declare by name (the UI never reads
/// them as such, or reads them inline in another declaration). Any other Rust type without a
/// declaration fails, so a renamed interface cannot drop out of the comparison unseen.
const NOT_IN_TS: &[&str] = &[
    "AccountSeed",
    "ActivityEntry",
    "LabelDataView",
    "SavedTrace",
];

#[test]
fn types_ts_mirrors_the_rust_types() {
    let ts = ts_decls(&read(TS_FILE));
    let mut problems = Vec::new();
    let mut checked = 0;
    let mut seen = 0;
    let mut not_declared = BTreeSet::new();
    for file in RUST_FILES {
        for (name, ty) in rust_types(&read(file)) {
            seen += 1;
            let ts_name = RENAMED
                .iter()
                .find(|(f, r, _)| f == file && *r == name)
                .map_or(name.as_str(), |(_, _, t)| t);
            let Some(decl) = ts.get(ts_name) else {
                if NOT_IN_TS.contains(&name.as_str()) {
                    not_declared.insert(name);
                } else {
                    problems.push(format!(
                        "{name} ({file}): no declaration `{ts_name}` in types.ts (add one, \
                         or list it in NOT_IN_TS if the UI does not read it by name)"
                    ));
                }
                continue;
            };
            if NOT_IN_TS.contains(&name.as_str()) {
                problems.push(format!(
                    "{name} ({file}): declared in types.ts, remove it from NOT_IN_TS"
                ));
            }
            match ty {
                RustType::Struct(fields) => {
                    if !decl.interface {
                        problems.push(format!(
                            "{name} ({file}): a struct, but types.ts declares `{ts_name}` as a \
                             type alias, so its fields cannot be compared (make it an interface)"
                        ));
                        continue;
                    }
                    checked += 1;
                    let tsf = ts_fields(&decl.text);
                    let missing: Vec<_> = fields.difference(&tsf).collect();
                    let extra: Vec<_> = tsf.difference(&fields).collect();
                    if !missing.is_empty() || !extra.is_empty() {
                        problems.push(format!(
                            "{name} ({file}): not in types.ts {missing:?}; only in types.ts {extra:?}"
                        ));
                    }
                }
                RustType::Tagged(tag, variants) => {
                    checked += 1;
                    for v in variants {
                        let compact = decl.text.replace(char::is_whitespace, "");
                        if !compact.contains(&format!("{tag}:\"{v}\"")) {
                            problems.push(format!(
                                "{name} ({file}): variant {tag}: \"{v}\" not in types.ts"
                            ));
                        }
                    }
                }
            }
        }
    }
    for name in NOT_IN_TS {
        if !not_declared.contains(*name) {
            problems.push(format!(
                "{name}: listed in NOT_IN_TS but not a Rust type of the contract any more"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "types.ts has drifted from the Rust types:\n{}",
        problems.join("\n")
    );
    assert_eq!(
        checked,
        seen - NOT_IN_TS.len(),
        "every Rust type but the NOT_IN_TS ones must be compared"
    );
    assert!(
        checked >= 40,
        "only {checked} types compared: is the parser broken?"
    );
}

/// Commands only the desktop shell has: saving files through its own dialog.
const DESKTOP_ONLY: &[&str] = &["save_export", "save_case_export"];
/// Commands only the HTTP server has: the desktop shell sends trace progress as events.
const HTTP_ONLY: &[&str] = &["trace_progress"];
/// Commands `client.ts` calls itself rather than through the typed `Commands` table.
const UNTYPED: &[&str] = &["trace_progress", "trace_stop"];

#[test]
fn every_command_is_served_by_both_shells_and_typed_in_the_ui() {
    let serve = read("crates/ct-cli/src/serve.rs");
    let http: BTreeSet<String> = serve
        .lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let rest = l.strip_prefix('"')?;
            let end = rest.find('"')?;
            rest[end..]
                .starts_with("\" =>")
                .then(|| rest[..end].to_string())
        })
        .collect();

    let main = read("app/src-tauri/src/main.rs");
    let start = main.find("generate_handler![").expect("handler list");
    let list = &main[start + "generate_handler![".len()..];
    let list = &list[..list.find(']').expect("end of handler list")];
    let desktop: BTreeSet<String> = list
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !DESKTOP_ONLY.contains(&s.as_str()))
        .collect();

    let ts = ts_decls(&read(TS_FILE));
    let mut ui = ts_fields(&ts.get("Commands").expect("Commands in types.ts").text);
    ui.extend(UNTYPED.iter().map(|s| s.to_string()));
    let mut desktop = desktop;
    desktop.extend(HTTP_ONLY.iter().map(|s| s.to_string()));
    let client = read("app/ui/src/api/client.ts");
    for c in UNTYPED {
        assert!(
            client.contains(&format!("\"{c}\"")) || client.contains(&format!("api/{c}")),
            "{c} not called by client.ts"
        );
    }

    assert!(http.len() >= 30, "found {} HTTP commands", http.len());
    let mut problems = Vec::new();
    for (a, an, b, bn) in [
        (&http, "serve.rs", &desktop, "main.rs"),
        (&desktop, "main.rs", &http, "serve.rs"),
        (&http, "serve.rs", &ui, "types.ts Commands"),
        (&ui, "types.ts Commands", &http, "serve.rs"),
    ] {
        for c in a.difference(b) {
            problems.push(format!("{c}: in {an}, not in {bn}"));
        }
    }
    assert!(
        problems.is_empty(),
        "the command tables differ:\n{}",
        problems.join("\n")
    );
}

/// The HTTP server's header names (the access token, a running trace's id) are written out in
/// `client.ts`: a header renamed on one side only would leave every request of the browser
/// page refused or its trace unstoppable, which mock-mode browser checks never see.
#[test]
fn client_ts_sends_the_servers_header_names() {
    let serve = read("crates/ct-cli/src/serve.rs");
    let client = read("app/ui/src/api/client.ts");
    for constant in ["TOKEN_HEADER", "TRACE_ID_HEADER"] {
        let prefix = format!("pub const {constant}: &str = \"");
        let line = serve
            .lines()
            .find_map(|l| l.strip_prefix(prefix.as_str()))
            .unwrap_or_else(|| panic!("{constant} not found in serve.rs"));
        let name = &line[..line.find('"').expect("end of the header name")];
        assert!(
            client.contains(&format!("\"{name}\"")),
            "client.ts does not send the header {name} ({constant} in serve.rs)"
        );
    }
}

/// What a trace reads and how far it goes unless the person says otherwise is written out in
/// `route.ts` too, for the form and for telling a changed limit from a usual one: both sides hold
/// the same numbers.
#[test]
fn route_ts_has_the_engines_usual_limits() {
    use ct_trace::account::{ADDRESSES_PER_FURTHER_START, AccountTraceConfig};
    use ct_trace::{
        MAX_HOPS_BACKWARD, MAX_HOPS_FORWARD, MAX_TXS_BACKWARD, MAX_TXS_FORWARD,
        TXS_PER_FURTHER_START, btc::MAX_STARTS,
    };
    let route = read("app/ui/src/lib/route.ts");
    let written = |name: &str| -> u64 {
        let prefix = format!("export const {name} = ");
        route
            .lines()
            .find_map(|l| l.strip_prefix(prefix.as_str()))
            .and_then(|v| v.trim_end_matches(';').replace('_', "").parse().ok())
            .unwrap_or_else(|| panic!("{name} not found in route.ts"))
    };
    let account = AccountTraceConfig::default();
    for (name, value) in [
        ("DEFAULT_MAX_HOPS", u64::from(MAX_HOPS_BACKWARD)),
        ("DEFAULT_MAX_HOPS", u64::from(account.max_hops)),
        ("FORWARD_MAX_HOPS", u64::from(MAX_HOPS_FORWARD)),
        ("DEFAULT_MAX_TXS", u64::from(MAX_TXS_BACKWARD)),
        ("FORWARD_MAX_TXS", u64::from(MAX_TXS_FORWARD)),
        ("TXS_PER_FURTHER_START", u64::from(TXS_PER_FURTHER_START)),
        ("DEFAULT_MAX_ADDRESSES", u64::from(account.max_addresses)),
        (
            "ADDRESSES_PER_FURTHER_START",
            u64::from(ADDRESSES_PER_FURTHER_START),
        ),
        ("DEFAULT_MAX_HISTORY", u64::from(account.max_history)),
        ("MAX_STARTS", MAX_STARTS as u64),
    ] {
        assert_eq!(written(name), value, "{name}");
    }
}

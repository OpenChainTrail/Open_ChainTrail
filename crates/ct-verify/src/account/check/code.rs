//! Whether an address is a contract, and whose code it runs.

use crate::account::facts::FactSource;

/// What the code hash and verified name checks found for one address.
#[derive(Default)]
pub(super) struct CodeCheck {
    pub(super) wrong: Vec<String>,
    pub(super) problems: Vec<String>,
    pub(super) notes: Vec<String>,
}

/// The recorded code hash against a node's, and a name from verified source (ADR-0024)
/// against the name source's own answer and the code it was matched to.
pub(super) async fn code_checks(
    address: &str,
    a: &ct_core::AccountSummary,
    sources: &[&dyn FactSource],
) -> CodeCheck {
    let mut out = CodeCheck::default();
    let sourcify_name = a
        .contract_name
        .as_ref()
        .filter(|_| a.contract_name_source.as_deref() == Some("sourcify.dev"));
    if a.code_hash.is_none() && sourcify_name.is_none() {
        return out;
    }
    // The code now, from the first node that reads it.
    let mut node: Option<(String, Option<String>)> = None;
    let mut unreadable = Vec::new();
    for s in sources {
        match s.code_hash(address).await {
            Ok(h) => {
                node = Some((s.name().to_string(), h));
                break;
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => unreadable.push(e.to_string()),
        }
    }
    if let Some(h) = &a.code_hash {
        match &node {
            Some((_, Some(x))) if x == h => {}
            Some((n, x)) => out.problems.push(format!(
                "code: recorded hash {h}; {n} reads {} now (it may have changed since)",
                x.as_deref().unwrap_or("no contract code")
            )),
            None => out.problems.push(format!(
                "code hash not checked: {}",
                if unreadable.is_empty() {
                    "no source reads contract code".to_string()
                } else {
                    unreadable.join("; ")
                }
            )),
        }
    }
    let Some(name) = sourcify_name else {
        return out;
    };
    let mut answer = None;
    let mut failed = Vec::new();
    for s in sources {
        match s.verified_name(address).await {
            Ok(v) => {
                answer = Some(v);
                break;
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => failed.push(e.to_string()),
        }
    }
    match answer {
        Some(Some(v)) if &v.name != name => out.wrong.push(format!(
            "contract name: recorded {name}; {} names its verified source {}",
            v.source, v.name
        )),
        Some(Some(v)) => match &node {
            Some((n, Some(x))) if *x == v.code_hash => out.notes.push(format!(
                "contract name {name}: from its verified source on {} (the name has this one source); the code {} matched is the code {n} holds",
                v.source, v.source
            )),
            Some((n, _)) => out.problems.push(format!(
                "contract name {name}: the code {} matched is not the code {n} holds now",
                v.source
            )),
            None => out.problems.push(format!(
                "contract name {name}: its code could not be read to compare with {}",
                v.source
            )),
        },
        Some(None) => out.problems.push(format!(
            "contract name {name}: sourcify.dev has no verified source for it now"
        )),
        None => out.problems.push(format!(
            "contract name {name} not checked: {}",
            if failed.is_empty() {
                "no source looks names up".to_string()
            } else {
                failed.join("; ")
            }
        )),
    }
    out
}

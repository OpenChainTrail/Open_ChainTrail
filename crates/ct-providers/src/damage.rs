//! Damaged answers, for tests (ADR-0118): saved real answers with a few values cut, swapped,
//! blown up or taken out, as a failing or changed service might send them. Every reader has to
//! give an error or a result for them, never a panic. The damage follows from a seed, so a
//! failure can be run again.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use async_trait::async_trait;
use serde_json::Value;

use crate::error::{ProviderError, Result};
use crate::http::Transport;

/// A small generator of numbers that follow from their seed (SplitMix64).
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Dice(seed)
    }

    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `n` (0 where `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        (self.roll() % n.max(1) as u64) as usize
    }

    pub fn pick<'t, T>(&mut self, from: &'t [T]) -> Option<&'t T> {
        from.get(self.below(from.len()))
    }
}

/// `text` with a few of its values damaged; text that is not JSON is cut or given a stray
/// character.
pub fn damaged(text: &str, dice: &mut Dice) -> String {
    match serde_json::from_str::<Value>(text) {
        Ok(mut v) if dice.below(20) > 0 => {
            for _ in 0..=dice.below(3) {
                let nodes = count(&v);
                let mut at = dice.below(nodes);
                damage_at(&mut v, &mut at, dice);
            }
            v.to_string()
        }
        _ => damaged_text(text, dice),
    }
}

/// How many values `v` holds, itself included.
fn count(v: &Value) -> usize {
    1 + match v {
        Value::Array(a) => a.iter().map(count).sum(),
        Value::Object(o) => o.values().map(count).sum(),
        _ => 0,
    }
}

/// Damages the value `at` places on from `v` in reading order; true once done.
fn damage_at(v: &mut Value, at: &mut usize, dice: &mut Dice) -> bool {
    if *at == 0 {
        damage(v, dice);
        return true;
    }
    *at -= 1;
    match v {
        Value::Array(a) => a.iter_mut().any(|x| damage_at(x, at, dice)),
        Value::Object(o) => o.values_mut().any(|x| damage_at(x, at, dice)),
        _ => false,
    }
}

fn damage(v: &mut Value, dice: &mut Dice) {
    // A value of its own kind that is wrong goes deeper into a reader than one of another kind.
    let own_kind = dice.below(4) > 0;
    match v {
        Value::String(s) if own_kind => *s = damaged_text(s, dice),
        Value::Number(n) if own_kind => {
            let n = n.as_u64().unwrap_or(1);
            let near = [
                0,
                1,
                n.wrapping_add(1),
                n.wrapping_sub(1),
                n.wrapping_mul(1_000),
                n ^ (1 << dice.below(64)),
                u64::from(u32::MAX),
                i64::MAX as u64,
                u64::MAX,
            ];
            *v = near[dice.below(near.len())].into();
        }
        Value::Array(a) if own_kind && !a.is_empty() => {
            let i = dice.below(a.len());
            match dice.below(4) {
                0 => a.truncate(i),
                1 => {
                    a.remove(i);
                }
                2 => a.push(a[i].clone()),
                _ => a.reverse(),
            }
        }
        Value::Object(o) if own_kind && !o.is_empty() => {
            let i = dice.below(o.len());
            if let Some(key) = o.keys().nth(i).cloned() {
                o.remove(&key);
            }
        }
        _ => {
            let other = [
                Value::Null,
                Value::Bool(true),
                (-1).into(),
                1.5e300.into(),
                "".into(),
                "0x".into(),
                "é".into(),
                u64::MAX.into(),
                "99999999999999999999999999999999999999999999999999".into(),
                Value::Array(Vec::new()),
                Value::Object(serde_json::Map::new()),
            ];
            *v = other[dice.below(other.len())].clone();
        }
    }
}

fn damaged_text(s: &str, dice: &mut Dice) -> String {
    let chars: Vec<char> = s.chars().collect();
    let i = dice.below(chars.len());
    let (head, tail) = chars.split_at(i.min(chars.len()));
    let (head, tail): (String, String) = (head.iter().collect(), tail.iter().collect());
    match dice.below(9) {
        0 => String::new(),
        1 => head,
        2 => tail,
        // As many bytes as before, across a character of two.
        3 => format!("{head}é{}", tail.chars().skip(2).collect::<String>()),
        4 => format!("{head}{}", tail.chars().skip(1).collect::<String>()),
        5 => format!("{s}{s}"),
        // The largest number of as many digits (hex or not).
        6 if s.starts_with("0x") => format!("0x{}", "f".repeat(s.len().saturating_sub(2))),
        6 => "f".repeat(s.len()),
        7 => "9".repeat(s.len().max(1)),
        _ => {
            let c = *dice.pick(&['0', 'f', 'z', '-', ' ', '\0']).unwrap_or(&'0');
            let rest: String = tail.chars().skip(1).collect();
            format!("{head}{c}{rest}")
        }
    }
}

/// Saved answers by request, some of them damaged. A request the set has no answer to (one made
/// after a damaged answer) gets another answer of the set, or "not found".
pub struct Damaged {
    saved: BTreeMap<String, String>,
    dice: Mutex<Dice>,
}

impl Damaged {
    pub fn new(saved: BTreeMap<String, String>, seed: u64) -> Self {
        Damaged {
            saved,
            dice: Mutex::new(Dice::new(seed)),
        }
    }

    /// The answers a file of this crate's test sets (`<set>.index.json`) names.
    pub fn index(path: &Path) -> BTreeMap<String, String> {
        // A raw answer (`.bin`) is kept as text too, one character a byte.
        let read = |p: &Path| {
            let raw = std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            if p.extension().is_some_and(|e| e == "bin") {
                return raw.iter().map(|b| char::from(*b)).collect();
            }
            String::from_utf8(raw).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        };
        let index: BTreeMap<String, String> =
            serde_json::from_str(&read(path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let folder = path.parent().unwrap_or(Path::new("."));
        index
            .into_iter()
            .map(|(k, f)| (k, read(&folder.join(f))))
            .collect()
    }

    fn answer(&self, key: &str) -> Result<String> {
        let mut dice = self.dice.lock().unwrap_or_else(|e| e.into_inner());
        let body = match self.saved.get(key) {
            Some(b) => b,
            None => {
                let i = dice.below(self.saved.len());
                match self.saved.values().nth(i) {
                    Some(b) if dice.below(2) == 0 => b,
                    _ => return Err(ProviderError::NotFound(key.to_string())),
                }
            }
        };
        if body == "NOT FOUND" {
            return Err(ProviderError::NotFound(key.to_string()));
        }
        Ok(if dice.below(3) > 0 {
            damaged(body, &mut dice)
        } else {
            body.clone()
        })
    }
}

#[async_trait]
impl Transport for Damaged {
    async fn get_text(&self, _: &str, url: &str) -> Result<String> {
        self.answer(url)
    }

    async fn get_bytes(&self, _: &str, url: &str) -> Result<Vec<u8>> {
        let text = self.answer(url)?;
        Ok(text.chars().map(|c| c as u32 as u8).collect())
    }

    async fn post_json_text(&self, _: &str, url: &str, body: &str) -> Result<String> {
        self.answer(&format!("POST {url} {body}"))
    }

    async fn post_json_text_bearer(
        &self,
        _: &str,
        url: &str,
        body: &str,
        _: &str,
    ) -> Result<String> {
        self.answer(&format!("POST {url} {body}"))
    }
}

/// The words of a set's requests that `keep` takes (addresses, hashes): what to ask a reader
/// for, so that its requests are the set's.
pub fn words(saved: &BTreeMap<String, String>, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut found: Vec<String> = saved
        .keys()
        .flat_map(|k| k.split(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|w| keep(w))
        .map(str::to_string)
        .collect();
    found.sort();
    found.dedup();
    found
}

/// How many seeds a test of damaged answers runs: `usual`, or `CT_DAMAGE_ROUNDS` (a longer
/// search, run by hand or weekly).
pub fn rounds(usual: u64) -> u64 {
    std::env::var("CT_DAMAGE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(usual)
}

/// Runs `one` for every seed of `rounds` from `CT_DAMAGE_FROM` (or 0) on and fails with every
/// seed it panicked at, each with where and why.
pub async fn survives<F: Future<Output = ()>>(rounds: u64, one: impl Fn(u64) -> F) {
    use futures_util::FutureExt;
    let from = std::env::var("CT_DAMAGE_FROM");
    let from: u64 = from.ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut broke = Vec::new();
    for seed in from..from + rounds {
        let run = std::panic::AssertUnwindSafe(one(seed)).catch_unwind();
        if run.await.is_err() {
            broke.push(seed);
        }
    }
    assert!(
        broke.is_empty(),
        "{} of {rounds} damaged runs panicked (each said above), seeds {broke:?}",
        broke.len()
    );
}

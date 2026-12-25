//! What a label file (ADR-0130) comes to in the ChainTrail of this checkout, as JSON. The publishing
//! job (`tools/publish_labels.py`) asks before it publishes one:
//!
//! ```sh
//! cargo run -p ct-service --example check_label_file -- count labels-20261227-000000.json.gz
//! cargo run -p ct-service --example check_label_file -- signed <folder> <public key, 64 hex digits>
//! ```
//! `count`: the packs a packed file holds and the addresses they list. `signed`: whether an installed
//! copy that trusts the key would take the folder's `labels.json` and the file it names.

use std::io::Read;
use std::path::Path;

use ct_labels::{LabelIndex, UpdatePack};
use ct_service::label_update::{check_label_file, public_key};
use serde_json::{Value, json};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = match args[..] {
        ["count", file] => count(Path::new(file)),
        ["signed", folder, key] => signed(Path::new(folder), key).await,
        _ => Err("count FILE, or signed FOLDER KEY".to_string()),
    };
    match said {
        Ok(json) => println!("{json}"),
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
    }
}

fn count(file: &Path) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    struct Packs {
        packs: Vec<UpdatePack>,
    }
    let data = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut text = Vec::new();
    flate2::read::GzDecoder::new(&data[..])
        .read_to_end(&mut text)
        .map_err(|e| format!("it cannot be unpacked: {e}"))?;
    let read: Packs =
        serde_json::from_slice(&text).map_err(|e| format!("it cannot be read: {e}"))?;
    let (index, passed_over) =
        LabelIndex::with_label_file(&read.packs).map_err(|e| e.to_string())?;
    let packs: Vec<&str> = index.packs().iter().map(|p| p.meta.id.as_str()).collect();
    let passed_over: Vec<Value> = passed_over
        .iter()
        .map(|p| json!({"file": p.file, "other_sets": p.other_sets, "why": p.why}))
        .collect();
    Ok(json!({"labels": index.listed(), "packs": packs, "passed_over": passed_over}))
}

async fn signed(folder: &Path, key: &str) -> Result<Value, String> {
    let key = public_key(key).ok_or("a public key is 64 hex digits")?;
    let checked = check_label_file(folder, &[key]).await?;
    serde_json::to_value(checked).map_err(|e| e.to_string())
}

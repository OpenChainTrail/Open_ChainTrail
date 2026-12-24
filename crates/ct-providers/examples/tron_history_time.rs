//! Times a Tron address's history of one token as a trace reads it, without a cache, and says
//! when each request was answered (ADR-0118). Live, one address a run:
//!
//! `cargo run -p ct-providers --example tron_history_time -- <address> <token> [pages]`

use ct_core::{Address, Chain};
use ct_providers::{AccountProvider, RequestLog, default_tron_provider, with_request_log};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [address, token, rest @ ..] = args.as_slice() else {
        return Err("give an address and a token".into());
    };
    let pages: usize = rest.first().map_or(Ok(3), |p| p.parse())?;
    let (address, token) = (
        Address::parse(Chain::Tron, address)?,
        Address::parse(Chain::Tron, token)?,
    );
    let tron = default_tron_provider()?;
    let log = RequestLog::new();
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as u64;
    let clock = std::time::Instant::now();
    let read = with_request_log(&log, async {
        let (mut cursor, mut rows, mut digest) = (None, 0, 0u64);
        for n in 1..=pages {
            let page = tron
                .history(&address, Some(&token), cursor.as_deref())
                .await?;
            rows += page.transfers.len();
            // The same for the same rows and heights, whichever build read them.
            for t in &page.transfers {
                digest = digest.wrapping_mul(31).wrapping_add(t.block_height);
            }
            println!("page {n}: {rows} rows after {:.1?}", clock.elapsed());
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        Ok::<_, ct_providers::ProviderError>((rows, digest))
    })
    .await;
    for r in log.list().requests {
        println!(
            "{:>7} ms  {} {} {} bytes",
            r.at_ms.saturating_sub(started),
            r.host,
            r.status,
            r.bytes
        );
    }
    let (rows, digest) = read?;
    println!("{rows} rows, heights {digest:016x}");
    Ok(())
}

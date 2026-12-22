//! Temporary (removed before this work merges): when the program's file is named
//! `chaintrail-timing-test…`, it times the Bitcoin facts check of the recording beside it
//! four times, without and with Electrum servers turn about, and writes `results.txt`.
//! One program file, no script, so one signature covers the whole test.

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SERVERS: &str =
    "electrum.blockstream.info:50002,electrum.emzy.de:50002,electrum.bitaroo.net:50002";
/// A check is stopped after this long.
const AT_MOST: Duration = Duration::from_secs(100 * 60);
/// The pause between two checks.
const BETWEEN: Duration = Duration::from_secs(120);

/// Whether the program was started under the test's name.
pub fn asked() -> bool {
    std::env::args().len() == 1
        && std::env::current_exe().is_ok_and(|p| {
            p.file_stem()
                .is_some_and(|n| n.to_string_lossy().starts_with("chaintrail-timing-test"))
        })
}

pub fn run() {
    let exe = std::env::current_exe().expect("the program's own path");
    let dir = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
    let recording = dir.join("recording.json");
    let mut results = String::from("Bitcoin facts check, timed.\n");
    println!("ChainTrail timing test: four checks, 20 to 90 minutes each. Leave this window open.");
    if !recording.exists() {
        println!("recording.json is not in this folder: unpack the whole ZIP first.");
    } else {
        for (n, mode) in ["without", "with", "without", "with"].iter().enumerate() {
            let n = n + 1;
            println!("Check {n} of 4 ({mode} Electrum) is running...");
            let out = dir.join(format!("check-{n}-{mode}.txt"));
            let err = dir.join(format!("progress-{n}-{mode}.txt"));
            let mut cmd = Command::new(&exe);
            cmd.args(["btc", "verify", "recording.json", "--no-cache"])
                .current_dir(&dir)
                .env("CT_VERIFY_TRACE", "1")
                .env(
                    "CT_REQUEST_LOG",
                    dir.join(format!("requests-{n}-{mode}.tsv")),
                )
                .stdin(Stdio::null())
                .stdout(std::fs::File::create(&out).map_or(Stdio::null(), Stdio::from))
                .stderr(std::fs::File::create(&err).map_or(Stdio::null(), Stdio::from));
            if *mode == "with" {
                cmd.env("CT_ELECTRUM", SERVERS);
            } else {
                cmd.env_remove("CT_ELECTRUM");
            }
            let began = Instant::now();
            let ended = match cmd.spawn() {
                Err(e) => format!("did not start: {e}"),
                Ok(mut child) => loop {
                    match child.try_wait() {
                        Ok(Some(status)) => break format!("{status}"),
                        Ok(None) if began.elapsed() > AT_MOST => {
                            let _ = child.kill();
                            let _ = child.wait();
                            break "stopped at 100 minutes".to_string();
                        }
                        Ok(None) => std::thread::sleep(Duration::from_secs(1)),
                        Err(e) => break format!("lost: {e}"),
                    }
                },
            };
            let line = format!(
                "Check {n}, {mode} Electrum: {} seconds, {ended}",
                began.elapsed().as_secs()
            );
            println!("{line}");
            let _ = writeln!(results, "{line}");
            let said = std::fs::read_to_string(&out).unwrap_or_default();
            let lines: Vec<&str> = said.lines().collect();
            for l in &lines[lines.len().saturating_sub(12)..] {
                let _ = writeln!(results, "    {l}");
            }
            for l in std::fs::read_to_string(&err).unwrap_or_default().lines() {
                if l.contains("answers") || l.contains("left alone") {
                    let _ = writeln!(results, "    {l}");
                }
            }
            let _ = std::fs::write(dir.join("results.txt"), &results);
            if n < 4 {
                std::thread::sleep(BETWEEN);
            }
        }
        println!("Finished. The results are in results.txt in this folder.");
    }
    println!("Press Enter to close.");
    let _ = std::io::stdin().read_line(&mut String::new());
}

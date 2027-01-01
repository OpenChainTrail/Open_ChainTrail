//! `chaintrail` command-line interface.
//!
//! Every feature lands here first, so it can be tested before the desktop UI exists.

mod account_lookup;
mod account_trace_cmd;
mod connect_cmd;
mod labels_cmd;
mod lookup;
mod serve;
mod trace_cmd;
mod verify_cmd;

use std::io::Write as _;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "chaintrail",
    version,
    about = "Free, open-source crypto tracing"
)]
struct Cli {
    /// Print machine-readable JSON instead of tables.
    #[arg(long, global = true)]
    json: bool,

    /// Do not read or write the local cache.
    #[arg(long, global = true)]
    no_cache: bool,

    /// Cache file (default: your user data folder, chaintrail/cache.sqlite).
    #[arg(long, global = true, value_name = "PATH")]
    cache: Option<std::path::PathBuf>,

    /// Extra folder of label packs (*.toml) to load after the built-in and user labels.
    #[arg(long, global = true, value_name = "DIR")]
    labels: Option<std::path::PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Identify which chain an address belongs to and validate its checksum.
    Check { address: String },
    /// Bitcoin lookups and tracing.
    #[command(subcommand)]
    Btc(BtcCommand),
    /// Ethereum lookups and tracing (ETH and ERC-20 tokens).
    #[command(subcommand)]
    Eth(AccountCommand),
    /// Tron lookups and tracing (TRX and TRC-20 tokens such as USDT).
    #[command(subcommand)]
    Tron(AccountCommand),
    /// Arbitrum One lookups and tracing (ETH and ERC-20 tokens; same Alchemy key).
    #[command(subcommand)]
    Arb(AccountCommand),
    /// OP Mainnet lookups and tracing (ETH and ERC-20 tokens; same Alchemy key).
    #[command(subcommand)]
    Op(AccountCommand),
    /// Base lookups and tracing (ETH and ERC-20 tokens; same Alchemy key).
    #[command(subcommand)]
    Base(AccountCommand),
    /// Address labels: who owns an address, according to whom.
    #[command(subcommand)]
    Labels(LabelsCommand),
    /// Run the app in your browser (this computer only).
    Serve {
        #[arg(long, default_value_t = 7878)]
        port: u16,
        /// Folder with the built UI (default: app/ui/dist if it exists).
        #[arg(long)]
        ui: Option<std::path::PathBuf>,
        /// Use this access token instead of a random one (8 to 256 letters, digits, - or _).
        /// Every user of this computer can read it in the process list: on a shared computer,
        /// use --token-file or the CT_SERVE_TOKEN environment variable instead.
        #[arg(long, conflicts_with = "token_file")]
        token: Option<String>,
        /// Read the access token from the first line of this file (kept out of the process
        /// list).
        #[arg(long, value_name = "PATH")]
        token_file: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum LabelsCommand {
    /// Show every label for an address. A 0x address is looked up on Ethereum, Arbitrum One,
    /// OP Mainnet and Base (each answer names its chain) unless --chain names one.
    Lookup {
        address: String,
        /// bitcoin, ethereum, tron, arbitrum, optimism or base. Labels are kept per chain: one
        /// 0x address is often another party's on each EVM chain.
        #[arg(long)]
        chain: Option<String>,
    },
    /// How many labels are in use, and the lists you added yourself.
    Packs,
    /// Add your own label (stored in your user data folder, labels/user.toml).
    Add {
        address: String,
        /// The chain the label is for: bitcoin, ethereum, tron, arbitrum, optimism or base.
        /// Required for a 0x address (used on Ethereum and each rollup, often by different
        /// parties); a Bitcoin or Tron address names its chain itself.
        #[arg(long)]
        chain: Option<String>,
        /// Who owns it, e.g. "Example Exchange".
        #[arg(long)]
        entity: String,
        /// exchange, token_issuer, mixer, bridge, dex, defi, swap_service,
        /// payment_processor, wallet_service, mining_pool, gambling, darknet, scam,
        /// ransomware, hack, terrorist_financing, sanctioned, individual, forfeiture,
        /// unknown_service
        #[arg(long)]
        category: String,
        /// low, medium or high.
        #[arg(long, default_value = "medium")]
        confidence: String,
        #[arg(long)]
        note: Option<String>,
        /// Where this can be checked (URL or reference).
        #[arg(long)]
        source: Option<String>,
    },
    /// Remove one of your own labels (your labels/user.toml only; built-in labels never change).
    Remove {
        address: String,
        /// The chain of the label (required for a 0x address, as for `add`).
        #[arg(long)]
        chain: Option<String>,
        /// The name your label gives the address.
        #[arg(long)]
        entity: String,
    },
    /// Label an exchange's wallet from a withdrawal you made yourself: reads the transaction
    /// and shows the wallet that paid your address; with --save it becomes one of your labels.
    FromWithdrawal {
        /// bitcoin, ethereum, tron, arbitrum, optimism or base.
        chain: String,
        /// The withdrawal's transaction hash.
        hash: String,
        /// Your own address the withdrawal arrived at.
        #[arg(long)]
        to: String,
        /// The exchange you withdrew from, e.g. "Kraken".
        #[arg(long)]
        exchange: String,
        /// Write the labels (without it, only show what would be labelled).
        #[arg(long)]
        save: bool,
    },
    /// Fetch the labels published since this version was built, checked by their signature. The
    /// desktop app looks once a week by itself, this program only here.
    Update {
        /// Read them from this folder instead of the project's releases page: its labels.json and
        /// the file that names, brought to this computer by hand.
        #[arg(long, value_name = "DIR")]
        from: Option<std::path::PathBuf>,
    },
    /// Download the latest OFAC sanctions list (or read --file) and update the labels.
    UpdateOfac {
        /// Use a local SDN.XML instead of downloading.
        #[arg(long)]
        file: Option<std::path::PathBuf>,
        /// Where to write the pack (default: your user labels folder).
        #[arg(long)]
        out: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum BtcCommand {
    /// Address balance and recent transactions.
    Address {
        address: String,
        /// Number of 25-transaction pages to fetch.
        #[arg(long, default_value_t = 1)]
        pages: u32,
    },
    /// Whether 2 to 20 addresses are connected: the links, how sure each is, what was set aside.
    Connect {
        #[arg(required = true, num_args = 2..=20)]
        addresses: Vec<String>,
        /// Other wallets the search may read on the way between them (1 to 5000; usual: 60).
        #[arg(long)]
        max_wallets: Option<u32>,
        /// Steps the search may go from each of them (1 to 50; usual: 3).
        #[arg(long)]
        max_steps: Option<u32>,
        /// Compare without looking any address up in the labels.
        #[arg(long)]
        no_labels: bool,
    },
    /// Transaction inputs and outputs, where each output went next, and heuristics.
    Tx { txid: String },
    /// Follow funds from a transaction and list where they ended up (or came from).
    Trace {
        /// Transaction to start from.
        txid: String,
        /// Start from this output only.
        #[arg(long)]
        vout: Option<u32>,
        /// Start from the outputs of the transaction paying this address.
        #[arg(long)]
        to: Option<String>,
        /// One more start of the same trace, forward: `txid:vout` (an output) or
        /// `txid=address` (the payment to an address). Repeat for each; with any, the first
        /// start needs --vout or --to, and all are traced as one, with one accounting.
        #[arg(long, value_name = "START")]
        also: Vec<String>,
        /// Trace backwards: where did the funds come from?
        #[arg(long)]
        backward: bool,
        /// Maximum transactions between the start and a lead (default: 12, backward 8).
        #[arg(long)]
        max_hops: Option<u32>,
        /// Maximum transactions to fetch (default: 150, backward 100, and 50 more for each `--also`).
        #[arg(long)]
        max_txs: Option<u32>,
        /// Ignore branches smaller than this many BTC (default: 0.1% of the start amount).
        #[arg(long)]
        min_btc: Option<String>,
        /// Do not look up address activity (faster, but busy service wallets are missed).
        #[arg(long)]
        no_address_checks: bool,
        /// Save every fetched response to this JSON file, for offline replay.
        #[arg(long, value_name = "FILE")]
        record: Option<std::path::PathBuf>,
        /// Ignore all label packs (golden cases are recorded and replayed without labels).
        #[arg(long)]
        no_labels: bool,
        /// Trace as the chain stood at this block: spends in later blocks are ignored (to
        /// repeat a trace at the chain tip it recorded).
        #[arg(long, value_name = "BLOCK")]
        as_of: Option<u64>,
        /// Then check every fact the trace read against the chain, live and independently
        /// of the cache (raw transactions, Merkle proofs, both public sources). The command
        /// fails (exits non-zero) when the check does not pass.
        #[arg(long)]
        verify: bool,
    },
    /// Check every fact a recorded trace read (a --record file) against the chain.
    Verify {
        /// Recording made with `btc trace --record`.
        recording: std::path::PathBuf,
        /// The chain tip when the trace finished (an output unspent then may be spent now).
        #[arg(long, value_name = "BLOCK")]
        tip: Option<u64>,
    },
}

#[derive(Subcommand)]
enum AccountCommand {
    /// Address facts, label and recent movements of every asset, newest first.
    Address {
        address: String,
        /// Continue with older movements (the cursor printed at the end of a page).
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Whether 2 to 20 addresses dealt with each other or with the same address.
    Connect {
        #[arg(required = true, num_args = 2..=20)]
        addresses: Vec<String>,
    },
    /// Transaction status, fee and every value movement in it (native, internal, token).
    Tx { hash: String },
    /// Follow funds from a transfer and list where they ended up (or came from).
    Trace {
        /// Transaction to start from.
        hash: String,
        /// The address the transaction paid (the funds to follow).
        #[arg(long)]
        to: String,
        /// Token contract of the funds (default: the chain's own coin, ETH or TRX).
        #[arg(long)]
        token: Option<String>,
        /// One more start of the same trace, in the same coin or token: `hash=address` (what
        /// that transaction paid that address). Repeat for each; all are traced as one, with
        /// one accounting.
        #[arg(long, value_name = "START")]
        also: Vec<String>,
        /// Trace backwards: where did the funds come from?
        #[arg(long)]
        backward: bool,
        /// Maximum transfers between the start and a lead.
        #[arg(long, default_value_t = 8)]
        max_hops: u32,
        /// Maximum addresses whose history is read (default: 60, and 15 more for each further
        /// address the starts paid).
        #[arg(long)]
        max_addresses: Option<u32>,
        /// Maximum movements read per address history (busier addresses are leads).
        #[arg(long, default_value_t = 2000)]
        max_history: u32,
        /// Ignore branches smaller than this amount of the traced asset, e.g. 100 (default:
        /// 0.1% of the start amount).
        #[arg(long)]
        min: Option<String>,
        /// How an address's outgoing transfers are matched to what it received: pro-rata,
        /// fifo, lifo, libr or poison (see docs/TRACING.md).
        #[arg(long, default_value = "pro-rata")]
        rule: String,
        /// Do not look up address activity (faster, but busy service wallets are missed).
        #[arg(long)]
        no_address_checks: bool,
        /// Save every fetched response to this JSON file, for offline replay.
        #[arg(long, value_name = "FILE")]
        record: Option<std::path::PathBuf>,
        /// Ignore all label packs (golden cases are recorded and replayed without labels).
        #[arg(long)]
        no_labels: bool,
        /// Trace as the chain stood at this block: movements in later blocks are ignored (to
        /// repeat a trace at the chain tip it recorded).
        #[arg(long, value_name = "BLOCK")]
        as_of: Option<u64>,
        /// Then check every fact the trace read against second sources, live and
        /// independently of the cache. The command fails (exits non-zero) when the check
        /// does not pass.
        #[arg(long)]
        verify: bool,
    },
    /// Check every fact a recorded trace read (a --record file) against second sources.
    Verify {
        /// Recording made with `trace --record`.
        recording: std::path::PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    // Warnings (a data source falling back, a cache write failing) go to stderr.
    tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::WARN)
        .with_writer(std::io::stderr)
        .with_target(false)
        .init();
    let cli = Cli::parse();
    let opts = cli_opts(&cli);
    let output = match cli.command {
        Command::Check { address } => lookup::check(&address, cli.json)?,
        Command::Serve {
            port,
            ui,
            token,
            token_file,
        } => {
            let service = ct_service::AppService::new(ct_service::ServiceConfig {
                cache: cli.cache.clone(),
                no_cache: cli.no_cache,
                extra_labels: cli.labels.clone(),
                keychain: ct_service::keychain::system(),
                ..Default::default()
            })?;
            let ui = ui.or_else(|| {
                let d = std::path::PathBuf::from("app/ui/dist");
                d.join("index.html").exists().then_some(d)
            });
            if token.is_some() {
                // Said every time: a token on the command line is not a secret on a shared computer.
                eprintln!("{}", serve::TOKEN_FLAG_WARNING);
            }
            let token = serve::choose_token(
                token,
                token_file.as_deref(),
                std::env::var("CT_SERVE_TOKEN").ok(),
            )?;
            serve::run(service, port, ui, token).await?;
            String::new()
        }
        Command::Labels(cmd) => match cmd {
            LabelsCommand::Lookup { address, chain } => {
                let index = labels_cmd::load_index(cli.labels.as_deref())?;
                labels_cmd::lookup(&index, &address, chain.as_deref(), cli.json)?
            }
            LabelsCommand::Packs => {
                labels_cmd::packs(&labels_cmd::load_index(cli.labels.as_deref())?)?
            }
            LabelsCommand::Add {
                address,
                chain,
                entity,
                category,
                confidence,
                note,
                source,
            } => labels_cmd::add(labels_cmd::AddArgs {
                address,
                chain,
                entity,
                category,
                confidence,
                note,
                source,
            })?,
            LabelsCommand::Remove {
                address,
                chain,
                entity,
            } => labels_cmd::remove(&address, chain.as_deref(), &entity)?,
            LabelsCommand::FromWithdrawal {
                chain,
                hash,
                to,
                exchange,
                save,
            } => {
                let service = ct_service::AppService::new(ct_service::ServiceConfig {
                    cache: cli.cache.clone(),
                    no_cache: cli.no_cache,
                    extra_labels: cli.labels.clone(),
                    keychain: ct_service::keychain::system(),
                    ..Default::default()
                })?;
                labels_cmd::from_withdrawal(&service, &chain, hash, to, exchange, save, cli.json)
                    .await?
            }
            LabelsCommand::Update { from } => labels_cmd::update(from.as_deref()).await?,
            LabelsCommand::UpdateOfac { file, out } => {
                labels_cmd::update_ofac(file.as_deref(), out.as_deref()).await?
            }
        },
        Command::Eth(cmd) => run_account(&opts, ct_core::Chain::Ethereum, cmd).await?,
        Command::Tron(cmd) => run_account(&opts, ct_core::Chain::Tron, cmd).await?,
        Command::Arb(cmd) => run_account(&opts, ct_core::Chain::Arbitrum, cmd).await?,
        Command::Op(cmd) => run_account(&opts, ct_core::Chain::Optimism, cmd).await?,
        Command::Base(cmd) => run_account(&opts, ct_core::Chain::Base, cmd).await?,
        Command::Btc(cmd) => {
            let provider = bitcoin_provider(cli.no_cache, cli.cache.as_deref())?;
            let provider: &dyn ct_providers::BitcoinProvider = provider.as_ref();
            match cmd {
                BtcCommand::Address { address, pages } => {
                    let labels = labels_cmd::load_index(cli.labels.as_deref())?;
                    let page = lookup::btc_address(provider, &labels, &address, pages, cli.json);
                    ct_providers::one_round(page).await?
                }
                BtcCommand::Connect {
                    addresses,
                    max_wallets,
                    max_steps,
                    no_labels,
                } => {
                    let labels = if no_labels {
                        ct_labels::LabelIndex::new()
                    } else {
                        labels_cmd::load_index(cli.labels.as_deref())?
                    };
                    let req = ct_service::connect::ConnectRequest {
                        addresses,
                        max_wallets,
                        max_steps,
                    };
                    connect_cmd::run(provider, &labels, &req, cli.json).await?
                }
                BtcCommand::Tx { txid } => {
                    let labels = labels_cmd::load_index(cli.labels.as_deref())?;
                    ct_providers::one_round(lookup::btc_tx(provider, &labels, &txid, cli.json))
                        .await?
                }
                BtcCommand::Trace {
                    txid,
                    vout,
                    to,
                    also,
                    backward,
                    max_hops,
                    max_txs,
                    min_btc,
                    no_address_checks,
                    record,
                    no_labels,
                    as_of,
                    verify,
                } => {
                    let args = trace_cmd::TraceArgs {
                        txid,
                        vout,
                        to,
                        also,
                        backward,
                        max_hops,
                        max_txs,
                        min_btc,
                        no_address_checks,
                        record,
                        as_of,
                        verify,
                    };
                    if no_labels {
                        trace_cmd::btc_trace(provider, &ct_trace::NoLabels, args, cli.json).await?
                    } else {
                        let labels = labels_cmd::load_index(cli.labels.as_deref())?;
                        trace_cmd::btc_trace(provider, &labels, args, cli.json).await?
                    }
                    .finish(emit)?
                }
                BtcCommand::Verify { recording, tip } => {
                    let rec: ct_trace::testing::Recording = serde_json::from_str(
                        &std::fs::read_to_string(&recording)
                            .with_context(|| format!("reading {}", recording.display()))?,
                    )
                    .with_context(|| format!("{} is not a recording", recording.display()))?;
                    let v = verify_cmd::verify(&rec, tip.or(rec.tip_height)).await?;
                    let text = if cli.json {
                        serde_json::to_string_pretty(&v)? + "\n"
                    } else {
                        verify_cmd::render(&v)?
                    };
                    emit(&text)?;
                    if !v.passed() {
                        anyhow::bail!("verification failed");
                    }
                    String::new()
                }
            }
        }
    };
    emit(&output)
}

/// The global options a subcommand needs once `cli.command` has been moved out.
struct Opts {
    json: bool,
    no_cache: bool,
    cache: Option<std::path::PathBuf>,
    labels: Option<std::path::PathBuf>,
}

fn cli_opts(cli: &Cli) -> Opts {
    Opts {
        json: cli.json,
        no_cache: cli.no_cache,
        cache: cli.cache.clone(),
        labels: cli.labels.clone(),
    }
}

async fn run_account(o: &Opts, chain: ct_core::Chain, cmd: AccountCommand) -> Result<String> {
    // Verifying uses only the second sources, never the reader: no reader key needed.
    if let AccountCommand::Verify { recording } = cmd {
        let rec: ct_trace::account::testing::AccountRecording = serde_json::from_str(
            &std::fs::read_to_string(&recording)
                .with_context(|| format!("reading {}", recording.display()))?,
        )
        .with_context(|| format!("{} is not an account recording", recording.display()))?;
        if rec.chain.is_some_and(|c| c != chain) {
            anyhow::bail!("{} is a recording of another chain", recording.display());
        }
        let v = verify_cmd::verify_account(chain, &rec).await?;
        emit(&if o.json {
            serde_json::to_string_pretty(&v)? + "\n"
        } else {
            verify_cmd::render(&v)?
        })?;
        if !v.passed() {
            anyhow::bail!("verification did not pass");
        }
        return Ok(String::new());
    }
    let provider = account_provider(chain, o.no_cache, o.cache.as_deref())?;
    let p: &dyn ct_providers::AccountProvider = provider.as_ref();
    Ok(match cmd {
        AccountCommand::Address { address, cursor } => {
            let labels = labels_cmd::load_index(o.labels.as_deref())?;
            account_lookup::account_address(p, &labels, chain, &address, cursor.as_deref(), o.json)
                .await?
        }
        AccountCommand::Connect { addresses } => {
            let labels = labels_cmd::load_index(o.labels.as_deref())?;
            let req = ct_service::connect::AccountConnectRequest { chain, addresses };
            connect_cmd::run_account(p, &labels, &req, o.json).await?
        }
        AccountCommand::Tx { hash } => {
            let labels = labels_cmd::load_index(o.labels.as_deref())?;
            // Method names from Sourcify (ADR-0024), Ethereum only.
            let names = (chain == ct_core::Chain::Ethereum)
                .then(|| ct_providers::default_http_client().map(ct_providers::Sourcify::new))
                .transpose()?;
            account_lookup::account_tx(p, &labels, chain, &hash, o.json, names.as_ref()).await?
        }
        AccountCommand::Trace {
            hash,
            to,
            token,
            also,
            backward,
            max_hops,
            max_addresses,
            max_history,
            min,
            rule,
            no_address_checks,
            record,
            no_labels,
            as_of,
            verify,
        } => {
            let args = account_trace_cmd::AccountTraceArgs {
                chain,
                hash,
                to,
                token,
                also,
                backward,
                max_hops,
                max_addresses,
                max_history,
                min,
                rule,
                no_address_checks,
                record,
                as_of,
                verify,
            };
            if no_labels {
                account_trace_cmd::account_trace(p, &ct_trace::NoLabels, args, o.json)
                    .await?
                    .finish(emit)?
            } else {
                let labels = labels_cmd::load_index(o.labels.as_deref())?;
                account_trace_cmd::account_trace(p, &labels, args, o.json)
                    .await?
                    .finish(emit)?
            }
        }
        AccountCommand::Verify { .. } => unreachable!("handled above"),
    })
}

/// The free public sources for an account chain, wrapped in the local cache unless disabled.
fn account_provider(
    chain: ct_core::Chain,
    no_cache: bool,
    path: Option<&std::path::Path>,
) -> Result<Box<dyn ct_providers::AccountProvider>> {
    let live: Box<dyn ct_providers::AccountProvider> = match chain {
        // Alchemy, with the key from CT_ALCHEMY_KEY or the app's Settings (ADR-0023).
        c @ (ct_core::Chain::Ethereum
        | ct_core::Chain::Arbitrum
        | ct_core::Chain::Optimism
        | ct_core::Chain::Base) => {
            let Some(key) = crate::verify_cmd::alchemy_key() else {
                anyhow::bail!(
                    "{} data comes from Alchemy and needs your free Alchemy API key: \
                     set CT_ALCHEMY_KEY, or add it in the app's Settings (create one at \
                     alchemy.com, Apps → Create new app). Bitcoin and Tron need no key.",
                    c.display_name()
                );
            };
            let http = verify_cmd::keyed_http_client()?;
            let key: ct_providers::KeySource = std::sync::Arc::new(move || Some(key.clone()));
            match c {
                ct_core::Chain::Ethereum => {
                    Box::new(ct_providers::ethereum_with_stand_in(http, key))
                }
                _ => Box::new(ct_providers::evm_provider(c, http, key).expect("an EVM chain")),
            }
        }
        ct_core::Chain::Tron => {
            Box::new(ct_providers::tron_provider(verify_cmd::keyed_http_client()?))
        }
        ct_core::Chain::Bitcoin => anyhow::bail!("Bitcoin is not an account chain"),
    };
    if no_cache {
        return Ok(live);
    }
    let store = open_store(path)?;
    Ok(Box::new(ct_store::CachedAccount::new(
        live,
        store,
        ct_store::CachePolicy::default(),
    )))
}

fn open_store(path: Option<&std::path::Path>) -> Result<ct_store::Store> {
    let path = match path {
        Some(p) => p.to_path_buf(),
        None => ct_store::Store::default_path()
            .context("no user data folder found; pass --cache PATH or --no-cache")?,
    };
    ct_store::Store::open(&path).with_context(|| format!("opening cache {}", path.display()))
}

/// The free public provider chain, wrapped in the local cache unless disabled.
fn bitcoin_provider(
    no_cache: bool,
    path: Option<&std::path::Path>,
) -> Result<Box<dyn ct_providers::BitcoinProvider>> {
    let live = ct_providers::default_bitcoin_provider()?;
    if no_cache {
        return Ok(Box::new(live));
    }
    let store = open_store(path)?;
    Ok(Box::new(ct_store::CachedBitcoin::new(
        live,
        store,
        ct_store::CachePolicy::default(),
    )))
}

/// Write to stdout, treating a closed pipe (e.g. `| head`) as success.
fn emit(text: &str) -> Result<()> {
    let mut stdout = std::io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        other => Ok(other?),
    }
}

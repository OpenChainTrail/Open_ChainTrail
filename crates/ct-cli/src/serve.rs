//! `chaintrail serve`: the app's interface over HTTP on this computer only.
//!
//! Used for browser-based development and testing of the UI, and by anyone who prefers a
//! browser to the desktop app. It listens on 127.0.0.1 only and every request must carry
//! a random token printed at startup, so other websites cannot use it.
//!
//! API: `POST /api/<command>` with the command's request as JSON; the same commands and
//! shapes as the desktop app (`ct_service::views`).
//!
//! The token can come from `--token`, a file (`--token-file`) or `CT_SERVE_TOKEN`; the last two
//! keep it out of the process list, which every user of the computer can read.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{FromRequest, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use ct_service::cases::MAX_PICTURE_BYTES;
use ct_service::fault::{caught, caught_now};
use ct_service::{AppService, ErrorKind, ServiceError};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tower_http::services::{ServeDir, ServeFile};

pub const TOKEN_HEADER: &str = "x-chaintrail-token";
/// The shortest access token `--token` accepts (the random default has 32 hex characters).
pub const MIN_TOKEN_CHARS: usize = 8;
/// The longest one (it travels in a header and in the page's address).
const MAX_TOKEN_CHARS: usize = 256;
/// How long a connection may take to send a request's headers. One that sends part of them and
/// stops is closed; an idle connection kept open between requests is
/// closed after it too. A request whose headers have arrived may then run as long as it needs.
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a request's body may take to arrive once its headers have: from this computer the
/// largest (a case file of 256 MiB) takes seconds. A request that announces a body and never
/// sends it is refused then, instead of holding its connection for good.
const BODY_READ_TIMEOUT: Duration = Duration::from_secs(120);
/// Names a running trace so the page can ask for its progress or stop it.
pub const TRACE_ID_HEADER: &str = "x-chaintrail-trace-id";

/// Largest request body of the two commands that send a whole result: a trace saved into a
/// case, a case file imported (several large traces).
const MAX_BODY: usize = 256 * 1024 * 1024;
/// Largest request body that adds a picture to a case: the largest file a case keeps, as base64
/// (four characters for three bytes), and room for its words and record.
const MAX_PICTURE_BODY: usize = MAX_PICTURE_BYTES.div_ceil(3) * 4 + 256 * 1024;
/// The commands whose request may be larger than [`MAX_SMALL_BODY`], each with its own limit.
const LARGE_COMMANDS: [(&str, usize); 3] = [
    ("case_add_trace", MAX_BODY),
    ("case_import", MAX_BODY),
    ("case_picture_add", MAX_PICTURE_BODY),
];
/// Largest request body of every other command (a note, a finding, a remembered layout).
const MAX_SMALL_BODY: usize = 8 * 1024 * 1024;

/// A trace in progress: its latest progress, and the flag that stops it.
struct TraceRun {
    stop: AtomicBool,
    progress: Mutex<Option<ct_trace::Progress>>,
    /// Stopped before it started (the Stop request arrived first): kept briefly, so the
    /// trace stops as soon as it starts.
    early: AtomicBool,
    since: std::time::Instant,
}

impl TraceRun {
    fn new(stopped: bool) -> Self {
        TraceRun {
            stop: AtomicBool::new(stopped),
            progress: Mutex::new(None),
            early: AtomicBool::new(stopped),
            since: std::time::Instant::now(),
        }
    }
}

/// An early Stop is remembered this long for its trace to start.
const EARLY_STOP_KEEP: std::time::Duration = std::time::Duration::from_secs(60);

/// Removes a trace from the registry when its request ends, however it ends (finished,
/// failed, or the connection dropped), and only if the entry is still this trace's.
struct Registration<'a> {
    traces: &'a Mutex<HashMap<String, Arc<TraceRun>>>,
    id: Option<String>,
    run: Arc<TraceRun>,
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        if let Some(id) = &self.id {
            let mut t = self.traces.lock().unwrap_or_else(PoisonError::into_inner);
            if t.get(id).is_some_and(|r| Arc::ptr_eq(r, &self.run)) {
                t.remove(id);
            }
        }
    }
}

impl<'a> Registration<'a> {
    /// A trace (or a facts check) under the short id the page sent with it (letters, digits,
    /// dashes), so the page can ask for its progress or stop it. A Stop that arrived before
    /// this request is honoured. One place for the three commands that run long.
    fn new(state: &'a AppState, headers: &HeaderMap) -> Self {
        let id = headers
            .get(TRACE_ID_HEADER)
            .and_then(|v| v.to_str().ok())
            .filter(|v| valid_trace_id(v))
            .map(str::to_owned);
        let run = match &id {
            Some(id) => {
                let mut t = state.traces.lock().unwrap_or_else(PoisonError::into_inner);
                match t.get(id) {
                    Some(r) if r.early.swap(false, Ordering::Relaxed) => r.clone(),
                    _ => {
                        let r = Arc::new(TraceRun::new(false));
                        t.insert(id.clone(), r.clone());
                        r
                    }
                }
            }
            None => Arc::new(TraceRun::new(false)),
        };
        Registration {
            traces: &state.traces,
            id,
            run,
        }
    }

    /// Keeps the latest progress, for `trace_progress`.
    fn progress(&self) -> impl FnMut(ct_trace::Progress) + Send + 'static {
        let run = self.run.clone();
        move |p| *run.progress.lock().unwrap_or_else(PoisonError::into_inner) = Some(p)
    }

    /// Set by `trace_stop`.
    fn stop(&self) -> &AtomicBool {
        &self.run.stop
    }
}

struct AppState {
    service: AppService,
    token: String,
    body_timeout: Duration,
    traces: Mutex<HashMap<String, Arc<TraceRun>>>,
}

#[derive(serde::Deserialize)]
struct TraceIdRequest {
    id: String,
}

/// Entries kept in the trace registry at most (running traces and early stops).
const MAX_TRACES: usize = 1_000;

/// A short id from the page: letters, digits and dashes.
fn valid_trace_id(v: &str) -> bool {
    !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn new_token() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("random token: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Said when the token is given with `--token`.
pub const TOKEN_FLAG_WARNING: &str = "Warning: a token given with --token shows in this computer's process list, where its other users can read it. Use --token-file PATH or the CT_SERVE_TOKEN environment variable instead.";

/// The access token: from `--token`, else the first line of `--token-file`, else
/// `CT_SERVE_TOKEN`, else a random one. A chosen token has 8 to 256 letters, digits, `-` or `_`
/// (what the page reads from its address).
pub fn choose_token(
    flag: Option<String>,
    file: Option<&Path>,
    env: Option<String>,
) -> Result<String> {
    let (token, from) = match (flag, file) {
        (Some(t), _) => (t, "--token".to_string()),
        (None, Some(path)) => {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("reading the token file {}", path.display()))?;
            let line = text.lines().next().unwrap_or("").trim().to_string();
            (line, format!("the token file {}", path.display()))
        }
        (None, None) => match env {
            Some(t) => (t, "CT_SERVE_TOKEN".to_string()),
            None => return new_token(),
        },
    };
    let n = token.chars().count();
    if n < MIN_TOKEN_CHARS {
        anyhow::bail!("the access token ({from}) must have at least {MIN_TOKEN_CHARS} characters");
    }
    if n > MAX_TOKEN_CHARS {
        anyhow::bail!("the access token ({from}) must have at most {MAX_TOKEN_CHARS} characters");
    }
    if !token
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        anyhow::bail!(
            "the access token ({from}) may hold only letters, digits, - and _ (the page reads it from its address)"
        );
    }
    Ok(token)
}

pub fn router(service: AppService, token: String, ui_dir: Option<PathBuf>) -> Router {
    router_within(service, token, ui_dir, BODY_READ_TIMEOUT)
}

/// [`router`], whose requests' bodies must arrive within `body_timeout`.
fn router_within(
    service: AppService,
    token: String,
    ui_dir: Option<PathBuf>,
    body_timeout: Duration,
) -> Router {
    let state = Arc::new(AppState {
        service,
        token,
        body_timeout,
        traces: Mutex::new(HashMap::new()),
    });
    // Saving a large trace into a case, or importing a case, sends the whole result, and a
    // picture its file: only those may send a large body, each up to its own limit. Who is asking is checked before any body is read
    // (`guard`), so a page or program without the token cannot make the server hold one.
    let mut api = Router::new().route(
        "/api/{command}",
        post(api).layer(axum::extract::DefaultBodyLimit::max(MAX_SMALL_BODY)),
    );
    for (command, limit) in LARGE_COMMANDS {
        api = api.route(
            &format!("/api/{command}"),
            post(self::api).layer(axum::extract::DefaultBodyLimit::max(limit)),
        );
    }
    let api = api
        .layer(axum::middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state);
    let app = match ui_dir {
        Some(dir) => {
            let index = dir.join("index.html");
            api.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
        }
        None => api,
    };
    // The Host is checked first, for the page's own files too:
    // a page on another site that rebinds its name to 127.0.0.1 gets nothing, not even an
    // answer that tells a right token from a wrong one.
    app.layer(axum::middleware::from_fn(this_computer_only))
        .layer(axum::middleware::map_response(security_headers))
}

/// Refuses every request whose `Host` does not name this computer, before anything else.
async fn this_computer_only(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if !local_host(req.headers()) {
        return (
            StatusCode::FORBIDDEN,
            "only this computer may use OpenChainTrail",
        )
            .into_response();
    }
    next.run(req).await
}

/// The page may load only its own files, never be framed by another site, and its files are
/// never reinterpreted as another type. No answer may be read by a page of another site, not
/// even as an image or a script (`Cross-Origin-Resource-Policy`): without it a site could tell
/// that ChainTrail runs here from whether a `no-cors` request to the port succeeds.
async fn security_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(
        "content-security-policy",
        axum::http::HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; \
             object-src 'none'; base-uri 'none'; form-action 'none'; \
             frame-ancestors 'none'",
        ),
    );
    h.insert(
        "x-frame-options",
        axum::http::HeaderValue::from_static("DENY"),
    );
    h.insert(
        "x-content-type-options",
        axum::http::HeaderValue::from_static("nosniff"),
    );
    h.insert(
        "referrer-policy",
        axum::http::HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        "cross-origin-resource-policy",
        axum::http::HeaderValue::from_static("same-origin"),
    );
    res
}

/// Only this computer's own names: a page on another site that rebinds its domain to
/// 127.0.0.1 sends its own name as Host and is refused (the token is a second line).
fn local_host(headers: &HeaderMap) -> bool {
    headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(is_local_name)
}

/// Whether the request names no `Origin`, or one on this computer (`http://localhost:7979`,
/// the development page on another port). `null` and anything unreadable are refused.
fn local_origin(headers: &HeaderMap) -> bool {
    match headers.get(axum::http::header::ORIGIN) {
        None => true,
        Some(v) => v.to_str().ok().is_some_and(|o| {
            o.strip_prefix("http://")
                .or_else(|| o.strip_prefix("https://"))
                .is_some_and(is_local_name)
        }),
    }
}

/// "localhost", "127.0.0.1" or "[::1]", with or without a port, in any letter case.
fn is_local_name(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        // [IPv6]:port
        match rest.split_once(']') {
            Some((ip, port)) if port.is_empty() || is_port(port) => format!("[{ip}]"),
            _ => return false,
        }
    } else {
        match host.rsplit_once(':') {
            Some((name, port)) if is_port(port) => name.to_string(),
            Some(_) => return false,
            None => host.to_string(),
        }
    };
    let name = name.to_ascii_lowercase();
    matches!(
        name.trim_end_matches('.'),
        "127.0.0.1" | "localhost" | "[::1]"
    )
}

fn is_port(s: &str) -> bool {
    let p = s.strip_prefix(':').unwrap_or(s);
    !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit())
}

pub async fn run(
    service: AppService,
    port: u16,
    ui_dir: Option<PathBuf>,
    token: String,
) -> Result<()> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("listening on {addr}"))?;
    let has_ui = ui_dir.is_some();
    ct_service::fault::log_faults();
    let app = router(service, token.clone(), ui_dir);
    if has_ui {
        eprintln!("OpenChainTrail is running. Open: http://{addr}/#token={token}");
    } else {
        eprintln!(
            "OpenChainTrail API on http://{addr}/api/<command> (header {TOKEN_HEADER}: {token})"
        );
        eprintln!("No UI folder found; build it with `npm run build` in app/ui or pass --ui DIR.");
    }
    eprintln!("Only this computer can connect. Press Ctrl+C to stop.");
    eprintln!(
        "Your browser keeps the pages you open here in its history: use a private window if that matters."
    );
    serve_connections(listener, app, HEADER_READ_TIMEOUT, async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await;
    Ok(())
}

/// Serves `app` on every connection `listener` accepts until `shutdown`, then lets the requests
/// under way finish. Each connection must send a request's headers within `header_timeout`
/// (`axum::serve` sets no such limit: a connection could hold the server's attention forever
/// by sending half a request).
async fn serve_connections(
    listener: tokio::net::TcpListener,
    app: Router,
    header_timeout: Duration,
    shutdown: impl std::future::Future<Output = ()>,
) {
    use hyper_util::rt::{TokioIo, TokioTimer};
    use hyper_util::service::TowerToHyperService;
    let mut http = hyper::server::conn::http1::Builder::new();
    http.timer(TokioTimer::new())
        .header_read_timeout(header_timeout);
    let graceful = hyper_util::server::graceful::GracefulShutdown::new();
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        let stream = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                // Out of file handles and the like: wait a moment, as `axum::serve` does.
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
            () = &mut shutdown => break,
        };
        let conn =
            http.serve_connection(TokioIo::new(stream), TowerToHyperService::new(app.clone()));
        let conn = graceful.watch(conn);
        tokio::spawn(async move {
            let _ = conn.await;
        });
    }
    drop(listener);
    graceful.shutdown().await;
}

fn parse<T: DeserializeOwned>(body: &Bytes) -> Result<T, ServiceError> {
    let body: &[u8] = if body.is_empty() { b"{}" } else { body };
    // The parser's words are cut: they hold the value it could not read, whole.
    serde_json::from_slice(body).map_err(|e| {
        ServiceError::invalid(format!(
            "bad request: {}",
            ct_service::error::short_reason(e)
        ))
    })
}

fn json<T: serde::Serialize>(v: T) -> Result<Value, ServiceError> {
    serde_json::to_value(v).map_err(|e| ServiceError::internal(e.to_string()))
}

/// Parses the request and runs service work that reads and writes files (and may wait for
/// another window's lock) on the blocking thread pool, so other requests (a trace's
/// progress, its Stop) are never held up behind it. A large body is parsed there too.
async fn blocking<R, T>(
    state: &Arc<AppState>,
    body: &Bytes,
    work: impl FnOnce(&AppService, R) -> Result<T, ServiceError> + Send + 'static,
) -> Result<Value, ServiceError>
where
    R: DeserializeOwned + Send + 'static,
    T: serde::Serialize + Send + 'static,
{
    let (state, body) = (state.clone(), body.clone());
    tokio::task::spawn_blocking(move || {
        caught_now(|| {
            let req = parse::<R>(&body)?;
            json(work(&state.service, req)?)
        })
    })
    .await
    .map_err(|e| ServiceError::internal(format!("the request stopped unexpectedly: {e}")))?
}

/// Who may use the API, decided from the headers alone, before the request's body is read:
/// the token (the `Host` was checked before, [`this_computer_only`]).
async fn guard(
    State(state): State<Arc<AppState>>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let headers = req.headers();
    let authorised = headers
        .get(TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|t| constant_time_eq(t.as_bytes(), state.token.as_bytes()));
    if !authorised {
        return (StatusCode::UNAUTHORIZED, "missing or wrong token").into_response();
    }
    // A second line behind the token: a browser names the page a request comes from, and a
    // page of another site has no business here even with a token it somehow holds. A request
    // without `Origin` (the command line, a test) and one from a page on this computer pass.
    if !local_origin(headers) {
        return (
            StatusCode::FORBIDDEN,
            "only a page on this computer may use OpenChainTrail",
        )
            .into_response();
    }
    // A body announced larger than its command may send is refused before it is read (the
    // routes' own limits stop one that announces no length).
    let command = req.uri().path().rsplit('/').next().unwrap_or("");
    let limit = LARGE_COMMANDS
        .iter()
        .find(|(name, _)| *name == command)
        .map_or(MAX_SMALL_BODY, |(_, limit)| *limit);
    let announced = headers
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if announced.is_some_and(|n| n > limit as u64) {
        return (StatusCode::PAYLOAD_TOO_LARGE, "the request is too large").into_response();
    }
    next.run(req).await
}

/// Wallets compared (ADR-0115), with progress and Stop as a trace has.
async fn btc_connect(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<Value, ServiceError> {
    let run = Registration::new(state, headers);
    let service = &state.service;
    service
        .btc_connect(parse(body)?, &mut run.progress(), run.stop())
        .await
        .and_then(json)
}

/// Wallets compared (ADR-0115), with progress and Stop as a trace has.
async fn account_connect(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<Value, ServiceError> {
    let run = Registration::new(state, headers);
    let service = &state.service;
    service
        .account_connect(parse(body)?, &mut run.progress(), run.stop())
        .await
        .and_then(json)
}

async fn api(State(state): State<Arc<AppState>>, req: axum::extract::Request) -> Response {
    // The last part of the path (the large commands have routes of their own).
    let path = req.uri().path();
    let command = path.rsplit('/').next().unwrap_or("").to_owned();
    let headers = req.headers().clone();
    let body = match tokio::time::timeout(state.body_timeout, Bytes::from_request(req, &())).await {
        Ok(Ok(body)) => body,
        Ok(Err(refused)) => return refused.into_response(),
        Err(_) => {
            return (
                StatusCode::REQUEST_TIMEOUT,
                "the request did not arrive in full",
            )
                .into_response();
        }
    };
    // A fault in the program ends this request with a message, and the server goes on.
    match caught(run_command(&state, &command, &headers, &body)).await {
        Ok(v) => axum::Json(v).into_response(),
        Err(e) => {
            let status = match e.kind {
                ErrorKind::InvalidInput => StatusCode::BAD_REQUEST,
                ErrorKind::NotFound => StatusCode::NOT_FOUND,
                ErrorKind::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
                // 499: the client stopped the request (nginx's convention).
                ErrorKind::Cancelled => {
                    StatusCode::from_u16(499).unwrap_or(StatusCode::BAD_REQUEST)
                }
                ErrorKind::Conflict => StatusCode::CONFLICT,
                // The app has no key yet for this chain's source (Settings).
                ErrorKind::KeyRequired => StatusCode::PRECONDITION_REQUIRED,
                ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, axum::Json(e)).into_response()
        }
    }
}

/// The commands about watched wallets (ADR-0199).
async fn watch(s: &AppService, command: &str, body: &Bytes) -> Result<Value, ServiceError> {
    match command {
        "watch_list" => s.watch_list(),
        "watch_add" => s.watch_add(parse(body)?).await,
        "watch_remove" => s.watch_remove(parse(body)?),
        "watch_seen" => s.watch_seen(),
        "watch_check" => s.watch_check(parse(body)?).await,
        _ => Err(ServiceError::invalid("unknown command")),
    }
    .and_then(json)
}

/// The command named, answered by the service.
async fn run_command(
    state: &Arc<AppState>,
    command: &str,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<Value, ServiceError> {
    let s = &state.service;
    match command {
        #[cfg(test)]
        c if c == "test_fault" => panic!("a fault made by a test"),
        "status" => json(s.status()),
        "resolve" => match parse(body) {
            Ok(r) => s.resolve(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "btc_address" => match parse(body) {
            Ok(r) => s.btc_address(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "btc_connect" => btc_connect(state, headers, body).await,
        "account_connect" => account_connect(state, headers, body).await,
        "btc_tx" => match parse(body) {
            Ok(r) => s.btc_tx(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "btc_trace" => match parse(body) {
            Ok(r) => {
                let run = Registration::new(state, headers);
                s.btc_trace_stoppable(r, &mut run.progress(), run.stop())
                    .await
                    .and_then(json)
            }
            Err(e) => Err(e),
        },
        // Progress of a running trace (null when it is not running).
        "trace_progress" => match parse::<TraceIdRequest>(body) {
            Ok(r) => {
                let run = state
                    .traces
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(&r.id)
                    .cloned();
                match run.and_then(|run| {
                    run.progress
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone()
                }) {
                    Some(p) => json(ct_service::views::TraceProgress::new(None, &p)),
                    None => Ok(Value::Null),
                }
            }
            Err(e) => Err(e),
        },
        // Stop a running trace: it ends early with what it found.
        "trace_stop" => match parse::<TraceIdRequest>(body) {
            Ok(r) => {
                let mut t = state.traces.lock().unwrap_or_else(PoisonError::into_inner);
                // Early stops that no trace picked up are forgotten after a while.
                t.retain(|_, run| {
                    !run.early.load(Ordering::Relaxed) || run.since.elapsed() < EARLY_STOP_KEEP
                });
                match t.get(&r.id) {
                    Some(run) => run.stop.store(true, Ordering::Relaxed),
                    // Not started yet: remember the Stop for when it does.
                    None if valid_trace_id(&r.id) && t.len() < MAX_TRACES => {
                        t.insert(r.id.clone(), Arc::new(TraceRun::new(true)));
                    }
                    None => {}
                }
                Ok(serde_json::json!({}))
            }
            Err(e) => Err(e),
        },
        "btc_trace_recall" => parse(body).and_then(|r| json(s.btc_trace_recall(r))),
        "account_trace_recall" => parse(body).and_then(|r| json(s.account_trace_recall(r))),
        "verify_recall" => parse(body).and_then(|r| json(s.verify_recall(r))),
        "account_tx" => match parse(body) {
            Ok(r) => s.account_tx(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "account_address" => match parse(body) {
            Ok(r) => s.account_address(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "account_facts" => match parse(body) {
            Ok(r) => s.account_facts(r).await.and_then(json),
            Err(e) => Err(e),
        },
        c if c.starts_with("watch_") => watch(s, c, body).await,
        "account_whose" => match parse(body) {
            Ok(r) => s.account_whose(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "account_holdings" => match parse(body) {
            Ok(r) => s.account_holdings(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "coin_worth" => match parse(body) {
            Ok(r) => s.coin_worth(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "account_trace" => match parse(body) {
            Ok(r) => {
                let run = Registration::new(state, headers);
                s.account_trace_stoppable(r, &mut run.progress(), run.stop())
                    .await
                    .and_then(json)
            }
            Err(e) => Err(e),
        },
        // Check a trace's facts against independent sources; progress and Stop as a trace.
        "verify_trace" => match parse(body) {
            Ok(r) => {
                let run = Registration::new(state, headers);
                s.verify_trace(r, &mut run.progress(), run.stop())
                    .await
                    .and_then(json)
            }
            Err(e) => Err(e),
        },
        "settings_get" => json(s.settings_get()),
        "settings_set_infura_key" => match parse(body) {
            Ok(r) => s.settings_set_infura_key(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "settings_set_alchemy_key" => match parse(body) {
            Ok(r) => s.settings_set_alchemy_key(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "settings_set_trongrid_key" => match parse(body) {
            Ok(r) => s.settings_set_trongrid_key(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "settings_set_fastnear_key" => match parse(body) {
            Ok(r) => s.settings_set_fastnear_key(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "settings_set_blockscout_key" => match parse(body) {
            Ok(r) => s.settings_set_blockscout_key(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "settings_set_proxy" => match parse(body) {
            Ok(r) => s.settings_set_proxy(r).and_then(json),
            Err(e) => Err(e),
        },
        "settings_set_aside" => s.settings_set_aside().and_then(json),
        "settings_open_keychain" => {
            blocking(state, body, |s, _: Value| s.settings_open_keychain()).await
        }
        "data_forget" => blocking(state, body, |s, _: Value| s.data_forget()).await,
        "label_lookup" => match parse(body) {
            Ok(r) => s.label_lookup(r).and_then(json),
            Err(e) => Err(e),
        },
        "label_packs" => json(s.label_packs()),
        "label_add" => blocking(state, body, |s, r| s.label_add(r)).await,
        "label_remove" => blocking(state, body, |s, r| s.label_remove(r)).await,
        "label_from_withdrawal" => match parse(body) {
            Ok(r) => s.label_from_withdrawal(r).await.and_then(json),
            Err(e) => Err(e),
        },
        "update_ofac" => s.update_ofac().await.and_then(json),
        // New labels between versions (ADR-0130): from here only when asked, never by itself.
        "label_update_status" => {
            blocking(state, body, |s, _: Value| Ok(s.label_update_status())).await
        }
        "label_update_now" => s.label_update_now().await.and_then(json),
        "settings_label_updates" => blocking(state, body, |s, r| s.settings_label_updates(r)).await,
        "update_check" => s.update_check().await.and_then(json),
        // The evidence bundle's choices (ADR-0072): the answers as received, the timestamp.
        "trace_answers" => blocking(state, body, |s, r| s.trace_answers(r)).await,
        "timestamp_digest" => match parse(body) {
            Ok(r) => s.timestamp_digest(r).await.and_then(json),
            Err(e) => Err(e),
        },
        // Case files (ADR-0013).
        "case_list" => blocking(state, body, |s, _: Value| s.case_list()).await,
        "case_create" => blocking(state, body, |s, r| s.case_create(r)).await,
        "case_get" => blocking(state, body, |s, r| s.case_get(r)).await,
        "case_update" => blocking(state, body, |s, r| s.case_update(r)).await,
        "case_delete" => blocking(state, body, |s, r| s.case_delete(r)).await,
        "case_add_trace" => blocking(state, body, |s, r| s.case_add_trace(r)).await,
        "case_trace" => blocking(state, body, |s, r| s.case_trace(r)).await,
        "trace_evidence" => blocking(state, body, |s, r| s.trace_evidence(r)).await,
        "verify_plan" => blocking(state, body, |s, r| s.verify_plan(r)).await,
        "case_update_trace" => blocking(state, body, |s, r| s.case_update_trace(r)).await,
        "case_workspace" => blocking(state, body, |s, r| s.case_workspace(r)).await,
        "case_set_workspace" => blocking(state, body, |s, r| s.case_set_workspace(r)).await,
        "case_save_finding" => blocking(state, body, |s, r| s.case_save_finding(r)).await,
        "case_remove_finding" => blocking(state, body, |s, r| s.case_remove_finding(r)).await,
        "case_add_bookmark" => blocking(state, body, |s, r| s.case_add_bookmark(r)).await,
        "case_remove_bookmark" => blocking(state, body, |s, r| s.case_remove_bookmark(r)).await,
        "case_picture_add" => blocking(state, body, |s, r| s.case_picture_add(r)).await,
        "case_picture_update" => blocking(state, body, |s, r| s.case_picture_update(r)).await,
        "case_pictures_order" => blocking(state, body, |s, r| s.case_pictures_order(r)).await,
        "case_picture_remove" => blocking(state, body, |s, r| s.case_picture_remove(r)).await,
        "case_picture_image" => blocking(state, body, |s, r| s.case_picture_image(r)).await,
        "case_activity" => blocking(state, body, |s, r| s.case_activity(r)).await,
        "case_search" => blocking(state, body, |s, r| s.case_search(r)).await,
        "case_log" => blocking(state, body, |s, r| s.case_log(r)).await,
        "case_remove_trace" => blocking(state, body, |s, r| s.case_remove_trace(r)).await,
        "case_annotate" => blocking(state, body, |s, r| s.case_annotate(r)).await,
        "case_export" => blocking(state, body, |s, r| s.case_export(r)).await,
        "case_import" => blocking(state, body, |s, r| s.case_import(r)).await,
        other => Err(ServiceError::new(
            ErrorKind::NotFound,
            format!("unknown command: {other}"),
        )),
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_service::ServiceConfig;
    use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};

    async fn start() -> (String, String) {
        let t1 = tx(
            &txid(1),
            100,
            &[(&txid(900), 0, &addr(1), 100_010_000)],
            &[(&addr(2), 100_000_000)],
        );
        // Kept for the process: the server outlives this function.
        let dir = std::env::temp_dir().join(format!(
            "ct-serve-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let service = AppService::with_provider(
            Box::new(MemoryBitcoin::new([t1])),
            ServiceConfig::in_folder(&dir),
            None,
        )
        .unwrap();
        let token = new_token().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router(service, token.clone(), None);
        tokio::spawn(serve_connections(
            listener,
            app,
            HEADER_READ_TIMEOUT,
            std::future::pending(),
        ));
        (format!("http://{addr}"), token)
    }

    async fn post(base: &str, cmd: &str, token: Option<&str>, body: &str) -> (u16, String) {
        post_with(base, cmd, token, body, "").await
    }

    async fn post_with(
        base: &str,
        cmd: &str,
        token: Option<&str>,
        body: &str,
        extra: &str,
    ) -> (u16, String) {
        // Minimal HTTP/1.1 client over a raw socket, to avoid a test-only HTTP dependency.
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let host = base.trim_start_matches("http://");
        let mut s = tokio::net::TcpStream::connect(host).await.unwrap();
        let auth = token
            .map(|t| format!("{TOKEN_HEADER}: {t}\r\n"))
            .unwrap_or_default();
        let req = format!(
            "POST /api/{cmd} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n{auth}{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        s.write_all(req.as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        let status: u16 = out[9..12].parse().unwrap();
        let body = out.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        (status, body)
    }

    #[tokio::test]
    async fn requires_token() {
        let (base, _) = start().await;
        assert_eq!(post(&base, "status", None, "").await.0, 401);
        assert_eq!(post(&base, "status", Some("wrong"), "").await.0, 401);
    }

    /// A server on an empty profile with a page folder, and a limit on how long a request's
    /// headers, and then its body, may take.
    async fn start_with_page(read_timeout: Duration) -> (String, String) {
        let dir = std::env::temp_dir().join(format!(
            "ct-serve-page-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let page = dir.join("ui");
        std::fs::create_dir_all(&page).unwrap();
        std::fs::write(
            page.join("index.html"),
            "<!doctype html><title>OpenChainTrail</title>",
        )
        .unwrap();
        let service = AppService::with_provider(
            Box::new(MemoryBitcoin::new([])),
            ServiceConfig::in_folder(&dir),
            None,
        )
        .unwrap();
        let token = new_token().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router_within(service, token.clone(), Some(page), read_timeout);
        tokio::spawn(serve_connections(
            listener,
            app,
            read_timeout,
            std::future::pending(),
        ));
        (format!("{addr}"), token)
    }

    /// The status line's code of a raw request.
    async fn status_of(addr: &str, request: String) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
        s.write_all(request.as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out[9..12].parse().unwrap()
    }

    /// The Host is checked before the token and for the page's own files:
    /// a page that rebinds its name to 127.0.0.1 cannot tell a right token from a
    /// wrong one, nor fetch the page.
    #[tokio::test]
    async fn a_foreign_host_is_refused_before_the_token_and_for_the_page() {
        let (addr, token) = start_with_page(HEADER_READ_TIMEOUT).await;
        let api = |host: &str, token: &str| {
            format!(
                "POST /api/status HTTP/1.1\r\nHost: {host}\r\n{TOKEN_HEADER}: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
        };
        let page =
            |host: &str| format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        assert_eq!(status_of(&addr, api("evil.example", &token)).await, 403);
        assert_eq!(
            status_of(&addr, api("evil.example", "wrong-token")).await,
            403
        );
        assert_eq!(status_of(&addr, page("evil.example")).await, 403);
        assert_eq!(status_of(&addr, page(&addr)).await, 200);
        assert_eq!(status_of(&addr, api(&addr, "wrong-token")).await, 401);
        assert_eq!(status_of(&addr, api(&addr, &token)).await, 200);
    }

    /// Behind the token, a request a browser sends for a page of another site is refused; a
    /// page on this computer (this server's, the development page's) and no `Origin` pass.
    #[tokio::test]
    async fn a_foreign_origin_is_refused_even_with_the_token() {
        let (addr, token) = start_with_page(HEADER_READ_TIMEOUT).await;
        let api = |origin: &str| {
            format!(
                "POST /api/status HTTP/1.1\r\nHost: {addr}\r\nOrigin: {origin}\r\n{TOKEN_HEADER}: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
        };
        for bad in [
            "https://evil.example",
            "http://127.0.0.1.evil.example",
            "null",
            "file://",
        ] {
            assert_eq!(status_of(&addr, api(bad)).await, 403, "{bad}");
        }
        for ok in [
            format!("http://{addr}"),
            "http://localhost:5173".to_string(),
            "http://[::1]:7979".to_string(),
        ] {
            assert_eq!(status_of(&addr, api(&ok)).await, 200, "{ok}");
        }
    }

    /// Every answer, the page's files, the API's and every refusal, carries the same headers:
    /// a page of another site may not read or embed any of them (`same-origin`), nor frame the
    /// page, nor have a file taken for another type.
    #[tokio::test]
    async fn every_answer_carries_the_security_headers() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (addr, token) = start_with_page(HEADER_READ_TIMEOUT).await;
        let raw = async |request: String| {
            let mut s = tokio::net::TcpStream::connect(&addr).await.unwrap();
            s.write_all(request.as_bytes()).await.unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).await.unwrap();
            let head = out
                .split("\r\n\r\n")
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            (out[9..12].parse::<u16>().unwrap(), head)
        };
        let api = |host: &str, token: &str| {
            format!(
                "POST /api/status HTTP/1.1\r\nHost: {host}\r\n{TOKEN_HEADER}: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
        };
        let page =
            |host: &str| format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        for (request, status) in [
            (page(&addr), 200),
            (api(&addr, &token), 200),
            (api(&addr, "wrong-token"), 401),
            (page("evil.example"), 403),
        ] {
            let (got, head) = raw(request).await;
            assert_eq!(got, status, "{head}");
            for line in [
                "cross-origin-resource-policy: same-origin",
                "x-frame-options: deny",
                "x-content-type-options: nosniff",
                "referrer-policy: no-referrer",
                "content-security-policy: default-src 'self';",
            ] {
                assert!(head.contains(line), "{status}: no {line:?} in\n{head}");
            }
        }
    }

    /// The parser's message names the value it could not read, whole: what is sent back is
    /// cut to a few hundred characters (a 1 MiB value made a 1 MiB error before).
    #[test]
    fn a_bad_request_s_error_is_short() {
        #[derive(Debug, serde::Deserialize)]
        struct Numbered {
            #[allow(dead_code)]
            n: u32,
        }
        let body = format!(r#"{{"n":"{}"}}"#, "A".repeat(1 << 20));
        let e = parse::<Numbered>(&Bytes::from(body)).unwrap_err();
        assert!(
            e.message.starts_with("bad request: invalid type: string"),
            "{}",
            e.message
        );
        assert!(
            e.message.ends_with("expected u32 at line 1 column 1048583"),
            "{}",
            e.message
        );
        assert!(e.message.len() < 260, "{} bytes", e.message.len());
    }

    /// A connection that sends half a request's headers and stops is closed
    /// (before: it was held open with no limit); one that sends its request is answered.
    #[tokio::test]
    async fn half_sent_headers_are_not_waited_for() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let limit = Duration::from_millis(500);
        let (addr, token) = start_with_page(limit).await;
        let mut s = tokio::net::TcpStream::connect(&addr).await.unwrap();
        s.write_all(format!("POST /api/status HTTP/1.1\r\nHost: {addr}\r\n").as_bytes())
            .await
            .unwrap();
        let mut out = Vec::new();
        let closed = tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut out)).await;
        assert!(
            closed.is_ok(),
            "the half-sent request was still open after 10 s"
        );
        let request = format!(
            "POST /api/status HTTP/1.1\r\nHost: {addr}\r\n{TOKEN_HEADER}: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        assert_eq!(status_of(&addr, request).await, 200);
    }

    /// A request that announces a body and never sends all of it is refused after the limit
    /// (before: it was waited for without end).
    #[tokio::test]
    async fn a_body_that_never_arrives_is_not_waited_for() {
        let (addr, token) = start_with_page(Duration::from_millis(500)).await;
        let request = format!(
            "POST /api/resolve HTTP/1.1\r\nHost: {addr}\r\n{TOKEN_HEADER}: {token}\r\nContent-Length: 100\r\nConnection: close\r\n\r\n{{\"input\":"
        );
        let status = tokio::time::timeout(Duration::from_secs(10), status_of(&addr, request)).await;
        assert_eq!(status.expect("still open after 10 s"), 408);
    }

    /// A fault in the program ends the request it happened in with a message, and the server
    /// answers the next one.
    #[tokio::test]
    async fn a_fault_is_answered_and_the_server_goes_on() {
        let (url, token) = start().await;
        let (status, body) = post(&url, "test_fault", Some(&token), "{}").await;
        assert_eq!(status, 500);
        let e: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(e["kind"], "internal");
        assert!(e["message"].as_str().unwrap().contains("try again"));
        assert_eq!(post(&url, "status", Some(&token), "{}").await.0, 200);
    }

    #[test]
    fn the_token_comes_from_the_flag_a_file_or_the_environment() {
        let dir = tempfile_dir("ct-serve-token");
        let file = dir.join("token");
        std::fs::write(&file, "from-the-file_1\nsecond line\n").unwrap();
        let env = || Some("from-the-environment".to_string());
        assert_eq!(
            choose_token(Some("from-the-flag".into()), None, env()).unwrap(),
            "from-the-flag"
        );
        assert_eq!(
            choose_token(None, Some(&file), env()).unwrap(),
            "from-the-file_1"
        );
        assert_eq!(
            choose_token(None, None, env()).unwrap(),
            "from-the-environment"
        );
        // None given: a random one, 32 hex characters.
        let random = choose_token(None, None, None).unwrap();
        assert_eq!(random.len(), 32);
        assert!(random.bytes().all(|b| b.is_ascii_hexdigit()));
        // Too short, too long, characters the page cannot read from its address, no file.
        for bad in [
            "short",
            &"x".repeat(257),
            "with space",
            "dollar$sign1",
            "naïve-token",
        ] {
            let e = choose_token(Some(bad.into()), None, None).unwrap_err();
            assert!(e.to_string().contains("--token"), "{bad}: {e}");
        }
        std::fs::write(&file, "\n").unwrap();
        assert!(choose_token(None, Some(&file), None).is_err());
        let e = choose_token(None, Some(&dir.join("missing")), None).unwrap_err();
        assert!(e.to_string().contains("token file"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn tempfile_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The answer to a request whose headers announce `length` bytes of body of which none
    /// is sent: what the server decides before it reads a body.
    async fn answer_before_the_body(
        base: &str,
        cmd: &str,
        token: Option<&str>,
        length: usize,
    ) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let host = base.trim_start_matches("http://");
        let mut s = tokio::net::TcpStream::connect(host).await.unwrap();
        let auth = token
            .map(|t| format!("{TOKEN_HEADER}: {t}\r\n"))
            .unwrap_or_default();
        let req = format!(
            "POST /api/{cmd} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n{auth}Content-Length: {length}\r\n\r\n"
        );
        s.write_all(req.as_bytes()).await.unwrap();
        let mut head = [0u8; 12];
        tokio::time::timeout(std::time::Duration::from_secs(10), s.read_exact(&mut head))
            .await
            .unwrap_or_else(|_| {
                panic!("{cmd} ({length} bytes announced) was not answered before its body")
            })
            .unwrap();
        std::str::from_utf8(&head[9..12]).unwrap().parse().unwrap()
    }

    /// Without the token no body is read: the refusal comes before a single byte of a large
    /// body is sent, for every command (before: unauthenticated 200 MB posts
    /// were read whole). With it, only the commands listed as large may send a large one, each
    /// up to its own limit.
    #[tokio::test]
    async fn the_token_is_checked_before_the_body_is_read() {
        let (base, token) = start().await;
        for cmd in ["status", "case_import", "case_add_trace"] {
            assert_eq!(
                answer_before_the_body(&base, cmd, None, 200_000_000).await,
                401
            );
            assert_eq!(
                answer_before_the_body(&base, cmd, Some("wrong-token"), 200_000_000).await,
                401
            );
        }
        // Too large for an ordinary command: refused from its announced length.
        assert_eq!(
            answer_before_the_body(&base, "case_create", Some(&token), MAX_SMALL_BODY + 1).await,
            413
        );
        assert_eq!(
            answer_before_the_body(&base, "case_import", Some(&token), MAX_BODY + 1).await,
            413
        );
        assert_eq!(
            answer_before_the_body(
                &base,
                "case_picture_add",
                Some(&token),
                MAX_PICTURE_BODY + 1
            )
            .await,
            413
        );
        // The large commands still answer under their own routes.
        let (status, body) = post(&base, "case_import", Some(&token), "{}").await;
        assert_eq!(status, 400, "{body}");
        assert!(body.contains("invalid_input"), "{body}");
    }

    #[tokio::test]
    async fn commands_and_errors() {
        let (base, token) = start().await;
        let (code, body) = post(&base, "status", Some(&token), "").await;
        assert_eq!(code, 200, "{body}");
        assert!(body.contains("labelled_addresses"));

        let (code, body) = post(
            &base,
            "btc_tx",
            Some(&token),
            &format!(r#"{{"txid":"{}"}}"#, txid(1)),
        )
        .await;
        assert_eq!(code, 200, "{body}");
        assert!(body.contains("\"outputs\""));

        let (code, body) = post(&base, "resolve", Some(&token), r#"{"query":"nonsense"}"#).await;
        assert_eq!(code, 400);
        assert!(body.contains("invalid_input"));

        let (code, _) = post(&base, "nope", Some(&token), "").await;
        assert_eq!(code, 404);
    }

    #[tokio::test]
    async fn a_stop_sent_before_the_trace_starts_is_honoured() {
        let (base, token) = start().await;
        let (code, _) = post(&base, "trace_stop", Some(&token), r#"{"id":"early-1"}"#).await;
        assert_eq!(code, 200);
        let (_, body) = post_with(
            &base,
            "btc_trace",
            Some(&token),
            &format!(r#"{{"txid":"{}","vout":0,"direction":"forward"}}"#, txid(1)),
            &format!("{TRACE_ID_HEADER}: early-1\r\n"),
        )
        .await;
        // Stopped before anything was fetched: the request ends as cancelled.
        assert!(body.contains(r#""kind":"cancelled""#), "{body}");
        // The registry is cleaned up when the request ends.
        let (_, body) = post(&base, "trace_progress", Some(&token), r#"{"id":"early-1"}"#).await;
        assert_eq!(body, "null");
        // A later trace with another id is not affected.
        let (code, body) = post_with(
            &base,
            "btc_trace",
            Some(&token),
            &format!(r#"{{"txid":"{}","vout":0,"direction":"forward"}}"#, txid(1)),
            &format!("{TRACE_ID_HEADER}: other-2\r\n"),
        )
        .await;
        assert_eq!(code, 200, "{body}");
        assert!(!body.contains("stopped"), "{body}");
    }

    #[test]
    fn local_host_names() {
        for ok in [
            "localhost",
            "LOCALHOST:7979",
            "127.0.0.1:7979",
            "127.0.0.1",
            "[::1]",
            "[::1]:7979",
            "localhost.:80",
        ] {
            assert!(is_local_name(ok), "{ok}");
        }
        for bad in [
            "evil.example:7979",
            "127.0.0.1.evil.example",
            "localhost:abc",
            "[::2]:7979",
            "[::1]x",
            "",
        ] {
            assert!(!is_local_name(bad), "{bad}");
        }
    }

    fn base64(bytes: &[u8]) -> String {
        const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for part in bytes.chunks(3) {
            let n = part.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - part.len()));
            for i in 0..4 {
                let sextet = (n >> (18 - 6 * i)) as usize & 63;
                out.push(if i > part.len() {
                    '='
                } else {
                    ABC[sextet] as char
                });
            }
        }
        out
    }

    /// A PNG file of exactly `size` bytes: 100 × 100 pixels, its picture data filled up.
    fn png_of(size: usize) -> Vec<u8> {
        let chunk = |kind: &[u8; 4], data: &[u8]| {
            let mut c = (data.len() as u32).to_be_bytes().to_vec();
            c.extend_from_slice(kind);
            c.extend_from_slice(data);
            c.extend_from_slice(&[0; 4]);
            c
        };
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(chunk(b"IHDR", &[0, 0, 0, 100, 0, 0, 0, 100, 8, 2, 0, 0, 0]));
        let rest = size - png.len() - 24;
        png.extend(chunk(b"IDAT", &vec![7; rest]));
        png.extend(chunk(b"IEND", &[]));
        assert_eq!(png.len(), size);
        png
    }

    /// Cases go through the same API: a large trace fits in a request, and a note changed in
    /// another window is a 409 Conflict, not a silent overwrite.
    #[tokio::test]
    async fn cases_over_the_api() {
        let cases = std::env::temp_dir().join(format!(
            "ct-serve-cases-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let t1 = tx(
            &txid(1),
            100,
            &[(&txid(900), 0, &addr(1), 100_010_000)],
            &[(&addr(2), 100_000_000)],
        );
        let service = AppService::with_provider(
            Box::new(MemoryBitcoin::new([t1])),
            ServiceConfig {
                cases: Some(cases.clone()),
                ..ServiceConfig::in_folder(&cases.with_extension("app"))
            },
            None,
        )
        .unwrap();
        let token = new_token().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = router(service, token.clone(), None);
        tokio::spawn(serve_connections(
            listener,
            app,
            HEADER_READ_TIMEOUT,
            std::future::pending(),
        ));
        let t = Some(token.as_str());

        let (status, body) = post(&base, "case_create", t, r#"{"title":"Case"}"#).await;
        assert_eq!(status, 200, "{body}");
        let id = serde_json::from_str::<Value>(&body).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let request = serde_json::json!({ "txid": txid(1), "direction": "forward", "min_sats": 1, "check_addresses": false });
        let (status, trace) = post(&base, "btc_trace", t, &request.to_string()).await;
        assert_eq!(status, 200, "{trace}");
        // Padded past axum's default 2 MiB limit (unknown fields are kept as they are).
        let mut view: Value = serde_json::from_str(&trace).unwrap();
        view["padding"] = Value::String("x".repeat(3 * 1024 * 1024));
        let add =
            serde_json::json!({ "id": id, "kind": "bitcoin", "request": request, "view": view });
        let (status, body) = post(&base, "case_add_trace", t, &add.to_string()).await;
        assert_eq!(status, 200, "{}", &body[..body.len().min(300)]);
        let (status, body) = post(
            &base,
            "case_trace",
            t,
            &serde_json::json!({ "id": id, "trace": "t1" }).to_string(),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["view"], view);

        // The largest picture a case keeps goes through; one byte more is refused by the
        // case, in words, not by the server's limit on requests.
        for (size, expected) in [(MAX_PICTURE_BYTES, 200), (MAX_PICTURE_BYTES + 1, 400)] {
            let picture = serde_json::json!({
                "id": id, "kind": "supplied", "words": "Mine", "data": base64(&png_of(size)),
            });
            let (status, body) = post(&base, "case_picture_add", t, &picture.to_string()).await;
            assert_eq!(status, expected, "{}", &body[..body.len().min(300)]);
            assert!(
                expected == 200 || body.contains("too large (at most 10 MB)"),
                "{body}"
            );
        }

        let notes = |text: &str, previous: &str| {
            serde_json::json!({ "id": id, "notes": text, "previous_notes": previous }).to_string()
        };
        assert_eq!(post(&base, "case_update", t, &notes("a", "")).await.0, 200);
        let (status, body) = post(&base, "case_update", t, &notes("b", "")).await;
        assert_eq!(status, 409, "{body}");
        assert!(body.contains("\"conflict\""), "{body}");
        // The token is needed here too.
        assert_eq!(post(&base, "case_list", None, "{}").await.0, 401);
        let (status, body) = post(&base, "case_list", t, "{}").await;
        assert_eq!(status, 200);
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap()["cases"][0]["traces"],
            1
        );
        let _ = std::fs::remove_dir_all(&cases);
    }
}

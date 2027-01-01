//! Shared HTTP client: per-host rate limiting, retries with backoff, JSON decoding.
//!
//! Free APIs rarely publish limits, so the defaults are conservative. Being polite keeps
//! them free for everyone.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use async_trait::async_trait;
use reqwest::StatusCode;
use reqwest::header::RETRY_AFTER;
use serde::de::DeserializeOwned;
use tokio::sync::Mutex;
use tokio::time::{Instant, sleep, sleep_until};

use crate::error::{ProviderError, Result};

#[derive(Debug, Clone)]
pub struct HttpConfig {
    /// Minimum gap between requests to the same host.
    pub min_interval: Duration,
    /// Per-host overrides of `min_interval`.
    pub host_intervals: HashMap<String, Duration>,
    pub timeout: Duration,
    /// How long connecting may take, the encrypted greeting included; `None`: as long as the
    /// whole request. A host can take the connection and then never greet. Not kept to through a
    /// proxy from Settings, where it also holds the proxy's own way to the host (Tor: many seconds).
    pub connect_timeout: Option<Duration>,
    /// Another source answers the same questions ([`crate::bitcoin::FallbackBitcoin`]): a request
    /// that cannot connect or gets no answer in time fails at once, any other failure after one
    /// retry, and a host that refuses for too many requests is then sent nothing for
    /// [`REFUSED_PAUSE`] (or as long as it says), so that the caller goes on to the other.
    pub stand_in: bool,
    /// Per-host overrides of `timeout` (a source that computes some answers on demand).
    pub host_timeouts: HashMap<String, Duration>,
    /// Retries after the first attempt for retryable failures (5xx, network).
    pub max_retries: u32,
    /// Retries after "too many requests" (429): more than for other failures, because free
    /// sources limit over windows longer than a few seconds and waiting beats failing.
    pub max_rate_limit_retries: u32,
    pub initial_backoff: Duration,
    pub user_agent: String,
    /// API keys sent in a header to some hosts (the user's own, from Settings).
    pub keys: HostKeys,
    /// Per-host `min_interval` while a key is set for the host (a key raises its limits).
    pub keyed_intervals: HashMap<String, Duration>,
    /// How long a host rests after a request to it got no answer on any try (timed out, or
    /// the connection refused or dropped): while it rests, a request to it fails at once
    /// without being sent, and one still trying it stops. `None`: hosts never rest (the app).
    /// The accuracy gate sets it, so that a host that has stopped answering is asked again
    /// after a rest, not with every remaining lookup's tries (ADR-0035 A.9).
    pub unreachable_rest: Option<Duration>,
    /// Hosts that answer a client without a key only a few times and then refuse it for minutes,
    /// each with how long it is left alone after a refusal: that refusal ends the request at
    /// once, since trying again within seconds only prolongs it. A key set for the host lifts
    /// this.
    pub refused_rests: HashMap<String, Duration>,
    /// Least time between two requests of one kind, beside the host's own gap: a host can hold
    /// one of its questions to a limit of its own.
    pub kind_gaps: &'static [KindGap],
    /// The proxy every request goes through (`http://`, `https://` or `socks5h://`, the last
    /// for Tor; as [`parse_proxy`] gives it), from Settings; `None` connects directly (the system's
    /// proxy variables still apply). Defaults to the one set with [`set_proxy`].
    pub proxy: Option<String>,
    /// Why the proxy saved in Settings cannot be used (it cannot be read, or is not a proxy
    /// address): while set, no request is sent at all, each fails saying so. A proxy the
    /// user asked for is never replaced by direct connections. Defaults to the one set with
    /// [`set_proxy_error`].
    pub proxy_error: Option<String>,
    /// The most bytes of a response body (decoded) that are read: past it the request fails.
    pub max_body: usize,
    /// Ignore the system's proxy variables (`HTTP_PROXY` and the like) and connect directly
    /// unless `proxy` is set. Off in the app, which follows the system's proxy; tests that talk
    /// to a server on 127.0.0.1 set it, so a proxy on the runner cannot fail them.
    pub direct: bool,
}

static PROXY_ERROR: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// States that the saved proxy cannot be used (`None`: it can, or there is none): the
/// clients made from now on send nothing and fail every request with this reason.
pub fn set_proxy_error(reason: Option<String>) {
    *PROXY_ERROR
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = reason;
}

/// The reason set with [`set_proxy_error`], if any.
pub fn configured_proxy_error() -> Option<String> {
    PROXY_ERROR
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

static PROXY_PENDING: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// States that a proxy was saved in Settings that the clients already made do not use (they
/// keep the connection settings of the start): from now until the app starts again, every
/// client that follows the app's settings sends nothing and fails each request with this
/// reason. Read at every request, so it holds for the clients made before it was set. `None`:
/// the saved proxy is the one in use again.
pub fn set_proxy_pending(reason: Option<String>) {
    *PROXY_PENDING
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = reason;
}

/// The reason set with [`set_proxy_pending`], if any.
pub fn proxy_pending() -> Option<String> {
    PROXY_PENDING
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// The refusal of a request while a saved proxy waits for the restart (`pending`), for a
/// client that follows the app's settings (`direct` clients do not).
fn pending_refusal(direct: bool, pending: Option<String>, source_name: &str) -> Result<()> {
    match pending {
        Some(reason) if !direct => Err(ProviderError::Unavailable {
            source_name: source_name.to_string(),
            detail: format!("nothing was sent: {reason}"),
        }),
        _ => Ok(()),
    }
}

/// The default of [`HttpConfig::max_body`]: far above any real answer (the largest are the
/// sanctions files of about 30 MB and full history pages of a few MB), so that only a broken
/// or hostile answer reaches it.
pub const MAX_BODY_BYTES: usize = 256 * 1024 * 1024;

/// Redirects followed for one request (reqwest's own default).
const MAX_REDIRECTS: usize = 10;

/// Whether a redirect from a request first sent to `first` may be followed to `next`: never
/// from https to another scheme, and never to another host when `first`'s host is sent a key
/// in a header (the client would carry the header along; only `Authorization` is removed).
/// Other redirects are followed as before (the OFAC download address redirects).
fn redirect_allowed(keys: &HostKeys, first: &reqwest::Url, next: &reqwest::Url) -> bool {
    if first.scheme() == "https" && next.scheme() != "https" {
        return false;
    }
    let keyed = first.host_str().is_some_and(|h| keys.has(h));
    !keyed || first.host_str() == next.host_str()
}

static PROXY: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Sets the proxy the clients made from now on use (Settings, read when the app starts).
pub fn set_proxy(proxy: Option<String>) {
    *PROXY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = proxy;
}

/// The proxy set with [`set_proxy`], if any.
pub fn configured_proxy() -> Option<String> {
    PROXY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Checks a proxy address typed in Settings and returns it in the form the client uses:
/// `scheme://[user:password@]host:port` with scheme http, https or socks5h, and a port.
/// `socks5://` is taken as `socks5h://`: the two name the same proxies, but with the first the
/// client looks each host name up itself, around the proxy, which tells the network which
/// services are asked.
pub fn parse_proxy(text: &str) -> std::result::Result<String, String> {
    let text = text.trim();
    let url = reqwest::Url::parse(text).map_err(|_| {
        "not a proxy address: write it like socks5h://127.0.0.1:9150 or http://proxy.example:8080"
            .to_string()
    })?;
    if !matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h") {
        return Err(format!(
            "a proxy address starts with http://, https://, socks5:// or socks5h://, not {}://",
            url.scheme()
        ));
    }
    let Some(host) = url.host_str().filter(|h| !h.is_empty()) else {
        return Err("the proxy address has no host".into());
    };
    let Some(port) = url.port().or_else(|| usual_port_written(text, &url)) else {
        return Err(format!("the proxy address needs a port, like {host}:9150"));
    };
    if url.path() != "/" && !url.path().is_empty() || url.query().is_some() {
        return Err("a proxy address has no path or query: only scheme, host and port".into());
    }
    let auth = match (url.username(), url.password()) {
        ("", None) => String::new(),
        (u, None) => format!("{u}@"),
        (u, Some(p)) => format!("{u}:{p}@"),
    };
    let scheme = match url.scheme() {
        "socks5" => "socks5h",
        other => other,
    };
    Ok(format!("{scheme}://{auth}{host}:{port}"))
}

/// The port of `text` where it is written out and is the usual one of its scheme (80 for http,
/// 443 for https): the parsed address then says it has none.
fn usual_port_written(text: &str, url: &reqwest::Url) -> Option<u16> {
    let rest = text.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let written = host.rsplit_once(':')?.1.parse().ok()?;
    (url.port_or_known_default() == Some(written)).then_some(written)
}

/// The proxy address with any password replaced, for showing in Settings.
pub fn proxy_for_display(proxy: &str) -> String {
    match reqwest::Url::parse(proxy) {
        Ok(url) if url.password().is_some() => format!(
            "{}://{}:(password hidden)@{}:{}",
            url.scheme(),
            url.username(),
            url.host_str().unwrap_or_default(),
            url.port_or_known_default()
                .map(|p| p.to_string())
                .unwrap_or_default()
        ),
        _ => proxy.to_string(),
    }
}

/// API keys sent to some hosts in a request header, changeable while the app runs (a key
/// saved in Settings applies at once). Clones share the keys. A key goes only to its own
/// host, only in its header; it is never part of a URL, an error or a log.
#[derive(Clone, Default)]
pub struct HostKeys(Arc<RwLock<HashMap<String, (&'static str, String)>>>);

impl std::fmt::Debug for HostKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let hosts: Vec<String> = self.read().keys().cloned().collect();
        f.debug_struct("HostKeys").field("hosts", &hosts).finish()
    }
}

impl HostKeys {
    fn read(&self) -> std::sync::RwLockReadGuard<'_, HashMap<String, (&'static str, String)>> {
        self.0.read().unwrap_or_else(|e| e.into_inner())
    }

    /// Send `key` in `header` to `host` from now on; `None` (or empty) stops sending one.
    pub fn set(&self, host: &str, header: &'static str, key: Option<String>) {
        let mut map = self.0.write().unwrap_or_else(|e| e.into_inner());
        match key.filter(|k| !k.trim().is_empty()) {
            Some(k) => {
                map.insert(host.to_string(), (header, k.trim().to_string()));
            }
            None => {
                map.remove(host);
            }
        }
    }

    /// Whether a key is set for `host`.
    pub fn has(&self, host: &str) -> bool {
        self.read().contains_key(host)
    }

    fn get(&self, host: &str) -> Option<(&'static str, String)> {
        self.read().get(host).cloned()
    }
}

impl Default for HttpConfig {
    fn default() -> Self {
        HttpConfig {
            min_interval: Duration::from_millis(250),
            host_intervals: HashMap::new(),
            timeout: Duration::from_secs(30),
            connect_timeout: None,
            stand_in: false,
            host_timeouts: HashMap::new(),
            max_retries: 4,
            max_rate_limit_retries: 6,
            initial_backoff: Duration::from_millis(750),
            user_agent: format!("chaintrail/{}", env!("CARGO_PKG_VERSION")),
            keys: HostKeys::default(),
            keyed_intervals: HashMap::new(),
            unreachable_rest: None,
            refused_rests: HashMap::new(),
            kind_gaps: &[],
            proxy: configured_proxy(),
            proxy_error: configured_proxy_error(),
            max_body: MAX_BODY_BYTES,
            direct: false,
        }
    }
}

/// Something that can GET a URL and return its body: the shared [`HttpClient`], or recorded
/// responses in tests. Adapters that page through several endpoints take this, so their
/// request logic can be tested offline against saved real responses.
#[async_trait]
pub trait Transport: Send + Sync {
    /// GET `url` and return the body. `source_name` names the data source in errors.
    async fn get_text(&self, source_name: &str, url: &str) -> Result<String>;

    /// GET `url` and return the body as received: an answer that is no text (a raw block).
    async fn get_bytes(&self, source_name: &str, url: &str) -> Result<Vec<u8>> {
        let _ = url;
        Err(ProviderError::Unsupported(format!("{source_name}: bytes")))
    }

    /// POST a JSON `body` to `url` (JSON-RPC) and return the response body.
    async fn post_json_text(&self, source_name: &str, url: &str, body: &str) -> Result<String> {
        let _ = (url, body);
        Err(ProviderError::Unsupported(format!("{source_name}: POST")))
    }

    /// POST a JSON `body` to `url` with `Authorization: Bearer <key>` (Alchemy, ADR-0023): the
    /// key never goes into the URL, and is removed from every error.
    async fn post_json_text_bearer(
        &self,
        source_name: &str,
        url: &str,
        body: &str,
        key: &str,
    ) -> Result<String> {
        let _ = (url, body, key);
        Err(ProviderError::Unsupported(format!("{source_name}: POST")))
    }
}

/// GET a URL through `transport` and decode JSON.
pub async fn get_json<T: DeserializeOwned>(
    transport: &dyn Transport,
    source_name: &str,
    url: &str,
) -> Result<T> {
    let body = transport.get_text(source_name, url).await?;
    decode_json(source_name, url, &body)
}

/// Decode a JSON body, reporting failures as a bad response from `source_name`.
pub fn decode_json<T: DeserializeOwned>(source_name: &str, url: &str, body: &str) -> Result<T> {
    serde_json::from_str(body).map_err(|e| ProviderError::BadResponse {
        source_name: source_name.to_string(),
        detail: format!("{e} (url: {url})"),
    })
}

#[async_trait]
impl Transport for HttpClient {
    async fn get_text(&self, source_name: &str, url: &str) -> Result<String> {
        HttpClient::get_text(self, source_name, url).await
    }

    async fn get_bytes(&self, source_name: &str, url: &str) -> Result<Vec<u8>> {
        self.send_bytes(source_name, url, None, None).await
    }

    async fn post_json_text(&self, source_name: &str, url: &str, body: &str) -> Result<String> {
        self.send(source_name, url, Some(body), None).await
    }

    async fn post_json_text_bearer(
        &self,
        source_name: &str,
        url: &str,
        body: &str,
        key: &str,
    ) -> Result<String> {
        self.send(source_name, url, Some(body), Some(key)).await
    }
}

tokio::task_local! {
    static PATIENT: ();
}

/// Runs `work` as if no other source stood in ([`HttpConfig::stand_in`]): many requests of one
/// source that belong together, where going on to another source would begin them all again.
pub(crate) async fn patient<F: Future>(work: F) -> F::Output {
    PATIENT.scope((), work).await
}

/// Cheap to clone; clones share connection pool and rate-limit state.
#[derive(Clone)]
pub struct HttpClient {
    inner: reqwest::Client,
    config: Arc<HttpConfig>,
    hosts: Arc<Mutex<HashMap<String, HostPace>>>,
    /// When the next request of each of `HttpConfig::kind_gaps` may start.
    kinds: Arc<Vec<Mutex<Option<Instant>>>>,
}

/// One kind of request with a gap of its own: every path of `host` that begins with `path`, or
/// with `last_part` only those with one more part after it. A request of two kinds keeps both.
#[derive(Debug, Clone, Copy)]
pub struct KindGap {
    pub host: &'static str,
    pub path: &'static str,
    pub last_part: bool,
    pub gap: Duration,
    /// The gap while no key is set for the host.
    pub without_key: Duration,
    /// Whether the gap holds back every request to the host after one of this kind, not only the
    /// next of its kind: a host can count one of its questions for several.
    pub holds_host: bool,
}

impl KindGap {
    fn now(&self, keys: &HostKeys) -> Duration {
        if keys.has(self.host) {
            self.gap
        } else {
            self.without_key
        }
    }

    fn is(&self, url: &reqwest::Url) -> bool {
        url.host_str() == Some(self.host)
            && url
                .path()
                .strip_prefix(self.path)
                .is_some_and(|rest| !self.last_part || !(rest.is_empty() || rest.contains('/')))
    }
}

/// Longest extra gap a refusing host gets between requests.
const MAX_EXTRA_GAP: Duration = Duration::from_secs(5);
/// A suspended host's kept gap is widened by one part in this many (a fifth) on each suspension.
const PACE_MARGIN: u32 = 5;
/// The kept gap is never more than this many times the host's own interval: about what the
/// suspensions cost before the gap was kept, so a host that suspends whatever the pace is no
/// slower for it.
const MAX_KEPT_GAP_TIMES: u32 = 5;
/// The kept gap gives way by one part in this many on each answer: after about ninety answers
/// the pace is back at the gap last refused, and tries it once more.
const FLOOR_EASES_BY: u32 = 400;
/// How long a host that refused is sent nothing where another source stands in
/// ([`HttpConfig::stand_in`]) and it did not say how long.
pub const REFUSED_PAUSE: Duration = Duration::from_secs(10);
/// Longest wait before a retry after "too many requests".
const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// Request pacing for one host: when the next request may start, the extra gap added after
/// the host said "too many requests" (doubled on each refusal, shrunk by a quarter on each
/// success), so a long trace slows down instead of being refused again and again, and until
/// when the host rests after it stopped answering (`HttpConfig::unreachable_rest`).
///
/// `floor` is the extra gap a host that suspends its callers has shown it needs (TronGrid:
/// a refusal there costs a stated suspension of seconds): the extra gap shrinks
/// back to it, not to nothing. Without it a long run sped up after every answer until it was
/// suspended again, every few requests (a Tron facts check without a key spent two thirds of
/// its twenty minutes in those waits, measured 2026-12-22). The floor gives way slowly, so a
/// limit that is lifted is found again. A host that only says "too many requests" keeps none.
#[derive(Debug, Clone, Copy)]
struct HostPace {
    next: Instant,
    extra: Duration,
    floor: Duration,
    resting_until: Option<Instant>,
    refused_until: Option<Instant>,
    /// Until when the host is left alone because the day's allowance is used up, and the
    /// fingerprint of the key whose allowance that is.
    used_up: Option<(Instant, u64)>,
}

impl HostPace {
    fn new(now: Instant) -> Self {
        HostPace {
            next: now,
            extra: Duration::ZERO,
            floor: Duration::ZERO,
            resting_until: None,
            refused_until: None,
            used_up: None,
        }
    }

    fn refused(&mut self, interval: Duration) {
        let step = interval.max(Duration::from_millis(100));
        self.extra = (self.extra * 2)
            .max(step)
            .max(self.floor)
            .min(MAX_EXTRA_GAP);
    }

    /// The host suspended this caller: the gap kept from now on is a fifth more than the one
    /// kept so far. Counted from the kept gap, never from the wider one in force just after
    /// an earlier refusal, or two suspensions in a row would slow the host for good.
    fn suspended(&mut self, interval: Duration) {
        let step = interval.max(Duration::from_millis(100));
        let gap = interval + self.floor;
        let most = (step * MAX_KEPT_GAP_TIMES).saturating_sub(interval);
        self.floor = (gap + gap / PACE_MARGIN)
            .saturating_sub(interval)
            .min(most)
            .min(MAX_EXTRA_GAP);
        self.extra = self.extra.max(self.floor);
    }

    fn succeeded(&mut self) {
        self.extra = (self.extra * 3 / 4).max(self.floor);
        if self.extra < Duration::from_millis(10) {
            self.extra = Duration::ZERO;
        }
        self.floor -= self.floor / FLOOR_EASES_BY;
        if self.floor < Duration::from_millis(10) {
            self.floor = Duration::ZERO;
        }
        self.resting_until = None;
    }

    /// No answer on any try: rest `rest` from `now` (a later end kept).
    fn unanswered(&mut self, now: Instant, rest: Duration) {
        let until = now + rest;
        self.resting_until = Some(self.resting_until.map_or(until, |u| u.max(until)));
    }

    /// The rest left at `now`, if the host still rests.
    fn rest_left(&self, now: Instant) -> Option<Duration> {
        self.resting_until
            .filter(|u| *u > now)
            .map(|u| u.duration_since(now))
    }
}

impl HttpClient {
    pub fn new(config: HttpConfig) -> Result<Self> {
        let keys = config.keys.clone();
        let redirects = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS {
                return attempt.error("too many redirects");
            }
            match attempt.previous().first() {
                // Not followed: the redirect itself is the answer (an error by its status).
                Some(first) if !redirect_allowed(&keys, first, attempt.url()) => attempt.stop(),
                _ => attempt.follow(),
            }
        });
        let mut builder = reqwest::Client::builder()
            .user_agent(&config.user_agent)
            .timeout(config.timeout)
            .redirect(redirects)
            // A URL can hold a key (Infura's path): never passed on as the referrer.
            .referer(false);
        if let Some(t) = config.connect_timeout.filter(|_| config.proxy.is_none()) {
            builder = builder.connect_timeout(t);
        }
        if config.direct {
            builder = builder.no_proxy();
        }
        if let Some(proxy) = &config.proxy {
            let proxy = reqwest::Proxy::all(proxy).map_err(|_| ProviderError::Unavailable {
                source_name: "http client".into(),
                detail: "the proxy address in Settings cannot be used".into(),
            })?;
            builder = builder.proxy(proxy);
        }
        let inner = builder.build().map_err(|e| ProviderError::Unavailable {
            source_name: "http client".into(),
            detail: e.to_string(),
        })?;
        let kinds = config.kind_gaps.iter().map(|_| Mutex::default()).collect();
        Ok(HttpClient {
            inner,
            config: Arc::new(config),
            hosts: Arc::new(Mutex::new(HashMap::new())),
            kinds: Arc::new(kinds),
        })
    }

    /// Refuses every request while the saved proxy cannot be used: nothing is sent directly
    /// in its place.
    fn proxy_usable(&self, source_name: &str) -> Result<()> {
        // A proxy saved since the start that this client does not use: nothing goes out
        // around it (a client told to connect directly, as a test's to 127.0.0.1, is not the
        // app's and follows no setting).
        pending_refusal(self.config.direct, proxy_pending(), source_name)?;
        match &self.config.proxy_error {
            Some(reason) => Err(ProviderError::Unavailable {
                source_name: source_name.to_string(),
                detail: format!(
                    "nothing was sent: the proxy in Settings cannot be used ({reason}). Put that right in Settings, then start OpenChainTrail again"
                ),
            }),
            None => Ok(()),
        }
    }

    /// GET a URL and decode JSON.
    pub async fn get_json<T: DeserializeOwned>(&self, source_name: &str, url: &str) -> Result<T> {
        let body = self.get_text(source_name, url).await?;
        decode_json(source_name, url, &body)
    }

    /// GET a URL and return the body, retrying transient failures.
    pub async fn get_text(&self, source_name: &str, url: &str) -> Result<String> {
        self.send(source_name, url, None, None).await
    }

    /// GET a URL with `Authorization: Bearer <token>` (removed from errors), with the host's
    /// pacing and retries.
    pub async fn get_text_bearer(
        &self,
        source_name: &str,
        url: &str,
        token: &str,
    ) -> Result<String> {
        self.send(source_name, url, None, Some(token)).await
    }

    /// The same for an answer that is no text.
    pub async fn get_bytes_bearer(
        &self,
        source_name: &str,
        url: &str,
        token: &str,
    ) -> Result<Vec<u8>> {
        self.send_bytes(source_name, url, None, Some(token)).await
    }

    /// POST an `application/x-www-form-urlencoded` form once (an OAuth token request, which is
    /// rare). The values are never part of an error: only the status is reported.
    pub async fn post_form_text(
        &self,
        source_name: &str,
        url: &str,
        form: &[(&str, &str)],
    ) -> Result<String> {
        self.proxy_usable(source_name)?;
        let body = form
            .iter()
            .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        let resp = self
            .inner
            .post(url)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body)
            .send()
            .await
            .map_err(|e| ProviderError::Unavailable {
                source_name: source_name.to_string(),
                detail: with_causes(&e),
            })?;
        let status = resp.status();
        if !status.is_success() {
            return Err(status_error(
                source_name,
                url,
                status,
                "the token request was refused (check the client id and secret)".into(),
            ));
        }
        let host = reqwest::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        // A token request's answer holds a token: never kept as received (ADR-0072).
        let answer = read_body(resp, self.config.max_body, source_name, &host, true, None).await?;
        Ok(as_text(&answer))
    }

    /// POST `body` once as bytes and read the answer's bytes, at most `max` of them: a
    /// timestamp calendar's request (ADR-0072), sent only on the user's press. No retry and
    /// no pacing (one request per press); an error says the status and the answer's start.
    pub async fn post_bytes(
        &self,
        source_name: &str,
        url: &str,
        body: Vec<u8>,
        accept: &str,
        max: usize,
    ) -> Result<Vec<u8>> {
        let request = self
            .inner
            .post(url)
            .header(reqwest::header::ACCEPT, accept)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body);
        self.bytes_of(source_name, url, request, max).await
    }

    /// GET a file once and read its bytes, at most `max` of them: the label file (ADR-0130). No
    /// retry and no pacing: whoever asked asks again hours later.
    pub async fn get_bytes(&self, source_name: &str, url: &str, max: usize) -> Result<Vec<u8>> {
        self.bytes_of(source_name, url, self.inner.get(url), max)
            .await
    }

    /// Sends `request` once and reads the answer's bytes, at most `max` of them.
    async fn bytes_of(
        &self,
        source_name: &str,
        url: &str,
        request: reqwest::RequestBuilder,
        max: usize,
    ) -> Result<Vec<u8>> {
        self.proxy_usable(source_name)?;
        let unavailable = |e: reqwest::Error| ProviderError::Unavailable {
            source_name: source_name.to_string(),
            detail: with_causes(&e),
        };
        let mut resp = request.send().await.map_err(unavailable)?;
        let status = resp.status();
        if !status.is_success() {
            let text = read_start(resp, ERROR_BODY_BYTES).await;
            return Err(status_error(source_name, url, status, text));
        }
        let mut bytes: Vec<u8> = Vec::new();
        while let Some(part) = resp.chunk().await.map_err(unavailable)? {
            if bytes.len().saturating_add(part.len()) > max {
                return Err(ProviderError::BadResponse {
                    source_name: source_name.to_string(),
                    detail: format!("an answer of more than {max} bytes: not read"),
                });
            }
            bytes.extend_from_slice(&part);
        }
        Ok(bytes)
    }

    /// GET (no body) or POST a JSON body, with the host's pacing and retries; `bearer`: a key
    /// sent as `Authorization: Bearer <key>` (and removed from errors).
    async fn send(
        &self,
        source_name: &str,
        url: &str,
        body: Option<&str>,
        bearer: Option<&str>,
    ) -> Result<String> {
        let answer = self.send_bytes(source_name, url, body, bearer).await?;
        Ok(as_text(&answer))
    }

    async fn send_bytes(
        &self,
        source_name: &str,
        url: &str,
        body: Option<&str>,
        bearer: Option<&str>,
    ) -> Result<Vec<u8>> {
        // Boxed: its future is large, and it is held inside every caller's.
        crate::requests::unless_stopped(Box::pin(self.send_tries(source_name, url, body, bearer)))
            .await
    }

    async fn send_tries(
        &self,
        source_name: &str,
        url: &str,
        body: Option<&str>,
        bearer: Option<&str>,
    ) -> Result<Vec<u8>> {
        self.proxy_usable(source_name)?;
        let parsed = reqwest::Url::parse(url).ok();
        let host = (parsed.as_ref())
            .and_then(|u| u.host_str().map(str::to_string))
            .ok_or_else(|| ProviderError::InvalidInput(format!("bad url: {url}")))?;
        let kinds: Vec<usize> = (self.config.kind_gaps.iter().enumerate())
            .filter(|(_, k)| parsed.as_ref().is_some_and(|u| k.is(u)))
            .map(|(i, _)| i)
            .collect();
        // Under way until this returns, its retries included: what a check says it waits for.
        let _under_way = crate::requests::asking(source_name);

        let stand_in = self.config.stand_in && PATIENT.try_with(|()| ()).is_err();
        // Retries where another source stands in: one at most.
        let most = |n: u32| if stand_in { n.min(1) } else { n };
        let mut backoff = self.config.initial_backoff;
        // Retries so far, each kind against its own limit: after "too many requests", and
        // after a server or network error.
        let (mut limited_tries, mut other_tries) = (0u32, 0u32);
        // Whether any try got an answer (any status): a host that answered is not resting.
        let mut answered = false;
        loop {
            let key = self.config.keys.get(&host);
            // A resting host is not asked, and takes no slot (checked again after the wait,
            // in case another request put it to rest meanwhile).
            let mut may = self.may_ask(source_name, &host, key.as_ref()).await;
            if may.is_ok() {
                self.wait_for_turn(&host, &kinds).await;
                may = self.may_ask(source_name, &host, key.as_ref()).await;
            }
            if let Err(e) = may {
                // A read that is not to be given up waits for the host's pause to end.
                if self.config.stand_in && !stand_in && matches!(e, ProviderError::RateLimited(_)) {
                    self.wait_out_refusal(&host).await;
                    continue;
                }
                return Err(e);
            }
            let mut request = match body {
                Some(b) => self
                    .inner
                    .post(url)
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(b.to_string()),
                None => self.inner.get(url),
            };
            if let Some(t) = self.config.host_timeouts.get(&host) {
                request = request.timeout(*t);
            }
            if let Some((header, value)) = &key {
                request = request.header(*header, value.as_str());
            }
            if let Some(b) = bearer {
                request = request.bearer_auth(b);
            }
            // Our own tools count what they use of a free key; in the app this does nothing.
            crate::allowance::spend(url, body);
            let mut wire = crate::requests::OnTheWire::new(&host, body.is_some());
            let outcome = request.send().await;
            let retry_after = match outcome {
                Ok(resp) => {
                    answered = true;
                    let status = resp.status();
                    if status.is_success() {
                        wire.status(status.as_u16());
                        self.pace(&host, |p, _| p.succeeded()).await;
                        // An answer holding a key this request sent is never kept as received
                        // (ADR-0072); its hash is still listed.
                        let sent: Vec<&str> = key
                            .as_ref()
                            .map(|(_, k)| bare(k))
                            .into_iter()
                            .chain(bearer)
                            .collect();
                        let read = read_body(
                            resp,
                            self.config.max_body,
                            source_name,
                            &host,
                            body.is_some(),
                            Some(&sent),
                        )
                        .await;
                        // Noted there, read whole or not.
                        wire.answered();
                        return read;
                    }
                    wire.answered();
                    // An answer that is not used: noted with its status, without a hash.
                    crate::requests::note(&host, body.is_some(), status.as_u16(), None);
                    let retry_after = parse_retry_after(&resp);
                    let limited = status == StatusCode::TOO_MANY_REQUESTS;
                    // Its first words: which limit it is, or what went wrong.
                    let said = read_start(resp, ERROR_BODY_BYTES).await;
                    if limited {
                        self.pace(&host, |p, interval| p.refused(interval)).await;
                        if day_used_up(&said) {
                            let rest = until_the_day_ends(unix_now());
                            let used = (Instant::now() + rest, fingerprint(key.as_ref()));
                            self.pace(&host, |p, _| p.used_up = Some(used)).await;
                            return Err(ProviderError::DayUsedUp(source_name.to_string()));
                        }
                        let rest = self.config.refused_rests.get(&host);
                        if let Some(rest) = rest.filter(|_| key.is_none()) {
                            let until = Instant::now() + *rest;
                            self.pace(&host, |p, _| p.refused_until = Some(until)).await;
                            return Err(ProviderError::RateLimited(source_name.to_string()));
                        }
                    }
                    let (tries, retries) = if limited {
                        (limited_tries, self.config.max_rate_limit_retries)
                    } else {
                        (other_tries, self.config.max_retries)
                    };
                    let retries = most(retries);
                    // Told to wait longer than one pause: another source is quicker.
                    let long = stand_in && retry_after.is_some_and(|d| d > backoff);
                    if limited && (tries >= retries || long) {
                        if stand_in {
                            let until = Instant::now() + retry_after.unwrap_or(REFUSED_PAUSE);
                            // Never sooner than an earlier refusal said.
                            self.pace(&host, |p, _| {
                                p.refused_until = p.refused_until.max(Some(until));
                            })
                            .await;
                        }
                        return Err(ProviderError::RateLimited(source_name.to_string()));
                    }
                    if !limited && (!status.is_server_error() || tries >= retries) {
                        let mut body = said;
                        let sent = key.as_ref().map(|(_, k)| bare(k)).or(bearer);
                        if let Some(k) = sent.filter(|k| !k.is_empty()) {
                            body = body.replace(k, "<key>");
                            if status == StatusCode::UNAUTHORIZED {
                                body = format!("the saved API key was refused: {body}");
                            }
                        }
                        return Err(status_error(source_name, url, status, body));
                    }
                    // The host only: a URL can hold a key (Infura puts it in the path).
                    tracing::debug!(%status, host, limited_tries, other_tries, "retrying");
                    // TronGrid says how long it refuses ("… suspended for 30 s"):
                    // wait that long once, and hold every request to the host until then,
                    // instead of trying again and again into the suspension.
                    let stated = if limited { suspended_for(&said) } else { None };
                    if limited {
                        limited_tries += 1;
                    } else {
                        other_tries += 1;
                    }
                    if let Some(d) = stated {
                        let until = Instant::now() + d;
                        self.pace(&host, |p, interval| {
                            p.suspended(interval);
                            p.next = p.next.max(until);
                        })
                        .await;
                        sleep(d).await;
                        continue;
                    }
                    retry_after
                }
                Err(e) => {
                    wire.answered();
                    crate::requests::note(&host, body.is_some(), 0, None);
                    let silent = stand_in && (e.is_connect() || e.is_timeout());
                    if silent || other_tries >= most(self.config.max_retries) {
                        if let Some(rest) = self.config.unreachable_rest.filter(|_| !answered) {
                            self.pace(&host, |p, _| p.unanswered(Instant::now(), rest))
                                .await;
                        }
                        return Err(ProviderError::Unavailable {
                            source_name: source_name.to_string(),
                            detail: self.why_not_sent(&e),
                        });
                    }
                    // Without the URL, as above.
                    let error = e.without_url();
                    tracing::debug!(%error, host, other_tries, "retrying after network error");
                    other_tries += 1;
                    None
                }
            };
            sleep(retry_after.unwrap_or(backoff).min(MAX_BACKOFF)).await;
            backoff = backoff.saturating_mul(2).min(MAX_BACKOFF);
        }
    }

    /// Why nothing came back, in plain words first; the library's own ("tunnel error: failed to
    /// create underlying connection …") follows in brackets for whoever can use it.
    fn why_not_sent(&self, e: &reqwest::Error) -> String {
        let plain = match (e.is_connect(), e.is_timeout(), &self.config.proxy) {
            (true, _, Some(_)) => {
                "the proxy in Settings did not answer, or could not reach the source. Check that it is running, or remove it in Settings"
            }
            (_, true, _) => "no answer in time. Try again in a minute",
            (true, _, None) => {
                "it could not be reached. Try again in a minute; if other websites do not open either, check your internet connection"
            }
            _ => "the connection broke off. Try again in a minute",
        };
        format!("{plain}. (Detail: {})", with_causes(e))
    }

    fn interval(&self, host: &str) -> Duration {
        if self.config.keys.has(host)
            && let Some(d) = self.config.keyed_intervals.get(host)
        {
            return *d;
        }
        self.config
            .host_intervals
            .get(host)
            .copied()
            .unwrap_or(self.config.min_interval)
    }

    /// The keys this client sends (shared with its clones and its config's other clients).
    pub fn keys(&self) -> &HostKeys {
        &self.config.keys
    }

    async fn pace(&self, host: &str, f: impl FnOnce(&mut HostPace, Duration)) {
        let interval = self.interval(host);
        let mut map = self.hosts.lock().await;
        let p = map
            .entry(host.to_string())
            .or_insert_with(|| HostPace::new(Instant::now()));
        f(p, interval);
    }

    /// Waits until the host's pause after a refusal is over ([`HttpConfig::stand_in`]).
    async fn wait_out_refusal(&self, host: &str) {
        let until = (self.hosts.lock().await.get(host)).and_then(|p| p.refused_until);
        if let Some(until) = until {
            sleep_until(until).await;
        }
    }

    /// Whether a request may be sent to the host now: not while it rests, nor, without a key,
    /// while it refuses this client.
    async fn may_ask(
        &self,
        source_name: &str,
        host: &str,
        key: Option<&(&'static str, String)>,
    ) -> Result<()> {
        let now = Instant::now();
        let map = self.hosts.lock().await;
        let Some(p) = map.get(host) else {
            return Ok(());
        };
        if let Some(left) = p.rest_left(now) {
            return Err(resting(source_name, host, left));
        }
        // Another key has its own day.
        if p.used_up
            .is_some_and(|(until, by)| until > now && by == fingerprint(key))
        {
            return Err(ProviderError::DayUsedUp(source_name.to_string()));
        }
        if key.is_none() && p.refused_until.is_some_and(|until| until > now) {
            return Err(ProviderError::RateLimited(source_name.to_string()));
        }
        Ok(())
    }

    /// The longest rest any host of this client (and its clones) still has, zero when none
    /// rests: wait at least this long before asking again what a resting host left unanswered.
    pub async fn longest_rest(&self) -> Duration {
        let now = Instant::now();
        let map = self.hosts.lock().await;
        map.values()
            .filter_map(|p| p.rest_left(now))
            .max()
            .unwrap_or(Duration::ZERO)
    }

    /// Waits for the host's slot, and first for the gap of each kind the request is of
    /// (ascending, so that two requests never wait for each other). They are held through every
    /// wait, so a gap is counted from when the last such request really went out.
    async fn wait_for_turn(&self, host: &str, kinds: &[usize]) {
        let mut held = Vec::with_capacity(kinds.len());
        for &k in kinds {
            let next = self.kinds[k].lock().await;
            if let Some(at) = *next {
                sleep_until(at).await;
            }
            held.push((next, self.config.kind_gaps[k].now(&self.config.keys)));
        }
        let holds = kinds.iter().map(|&k| &self.config.kind_gaps[k]);
        let holds = holds.filter(|k| k.holds_host);
        let holds = holds.map(|k| k.now(&self.config.keys)).max();
        self.wait_for_slot(host, holds.unwrap_or_default()).await;
        for (mut next, gap) in held {
            *next = Some(Instant::now() + gap);
        }
    }

    /// `holds`: the least time to the next request to the host, where this one asks for it.
    async fn wait_for_slot(&self, host: &str, holds: Duration) {
        let interval = self.interval(host).max(holds);
        let slot = {
            let mut map = self.hosts.lock().await;
            let now = Instant::now();
            let p = map
                .entry(host.to_string())
                .or_insert_with(|| HostPace::new(now));
            let slot = p.next.max(now);
            p.next = slot + interval + p.extra;
            slot
        };
        sleep_until(slot).await;
    }
}

/// The most of an error answer's body that is read (300 characters of it are reported, and
/// a stated suspension is in its first line).
const ERROR_BODY_BYTES: usize = 64 * 1024;

/// An answer as text: UTF-8, a byte order mark dropped (every source here answers JSON or UTF-8
/// XML).
fn as_text(answer: &[u8]) -> String {
    let text = String::from_utf8_lossy(answer);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

/// A response's body, read piece by piece and refused past `max` bytes (decoded), so that an
/// endless or inflated answer cannot fill the memory.
/// Reads an answer's body whole and notes the request in the work's request log (ADR-0060):
/// with the body's hash when it was read whole, without one when reading failed.
async fn read_body(
    mut resp: reqwest::Response,
    max: usize,
    source_name: &str,
    host: &str,
    post: bool,
    secrets: crate::requests::Secrets<'_>,
) -> Result<Vec<u8>> {
    let status = resp.status().as_u16();
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        match resp.chunk().await {
            Ok(Some(part)) => {
                if bytes.len().saturating_add(part.len()) > max {
                    crate::requests::note(host, post, status, None);
                    return Err(ProviderError::BadResponse {
                        source_name: source_name.to_string(),
                        detail: format!("an answer of more than {max} bytes: not read"),
                    });
                }
                bytes.extend_from_slice(&part);
            }
            Ok(None) => break,
            Err(e) => {
                crate::requests::note(host, post, status, None);
                return Err(ProviderError::Unavailable {
                    source_name: source_name.to_string(),
                    detail: with_causes(&e),
                });
            }
        }
    }
    crate::requests::note_answer(host, post, status, Some(&bytes), secrets);
    Ok(bytes)
}

/// The start of an error answer's body, at most about `max` bytes of it (what could be read:
/// an error while reading ends it).
async fn read_start(mut resp: reqwest::Response, max: usize) -> String {
    let mut bytes: Vec<u8> = Vec::new();
    while bytes.len() < max
        && let Ok(Some(part)) = resp.chunk().await
    {
        bytes.extend_from_slice(&part[..part.len().min(max - bytes.len())]);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The key in a header's value: what must never be shown or kept.
fn bare(value: &str) -> &str {
    value.strip_prefix("Bearer ").unwrap_or(value)
}

/// Why a request to a resting host was not sent (`HttpConfig::unreachable_rest`).
fn resting(source_name: &str, host: &str, left: Duration) -> ProviderError {
    ProviderError::Unavailable {
        source_name: source_name.to_string(),
        detail: format!(
            "not asked: {host} gave no answer to an earlier request on any try, so it rests \
             {} s more before it is asked again",
            left.as_secs().max(1)
        ),
    }
}

/// A transport error with its causes ("error sending request for url (…): … operation timed
/// out"): reqwest's own text says only that sending failed, not why.
fn with_causes(e: &reqwest::Error) -> String {
    let mut text = e.to_string();
    let mut cause = std::error::Error::source(e);
    while let Some(c) = cause {
        let more = c.to_string();
        if !text.contains(&more) {
            text.push_str(": ");
            text.push_str(&more);
        }
        cause = c.source();
    }
    text
}

fn parse_retry_after(resp: &reqwest::Response) -> Option<Duration> {
    let secs: u64 = resp
        .headers()
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    // Cap so one bad header cannot stall a trace: with a second source to fall back on,
    // waiting minutes on this one helps no one.
    Some(Duration::from_secs(secs.min(15)))
}

/// The longest a stated suspension is waited for; past it the request fails (with a second
/// source to fall back on, waiting minutes on this one helps no one).
const MAX_SUSPENSION: Duration = Duration::from_secs(60);

/// How long a refusal says the host suspends this client: TronGrid's 429
/// bodies read "… and the query server is suspended for 30 s" (measured 2026-12-13), and
/// the count goes down on each refused try. A second more, so the wait outlasts it.
fn suspended_for(body: &str) -> Option<Duration> {
    let rest = &body[body.find("suspended for ")? + "suspended for ".len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let secs: u64 = digits.parse().ok()?;
    rest[digits.len()..]
        .trim_start()
        .starts_with('s')
        .then(|| Duration::from_secs(secs.saturating_add(1)).min(MAX_SUSPENSION))
}

/// Whether a refusal is of the day's allowance: TronGrid's reads "Exceed the user daily usage
/// (3000000)" (measured 2026-12-26). It names no time to wait, and trying again cannot help.
fn day_used_up(body: &str) -> bool {
    body.to_ascii_lowercase().contains("daily usage")
}

/// The longest a used-up day is taken at its word before one request asks again: when a source
/// starts a new day is not written down anywhere.
const DAY_ASKED_AGAIN: Duration = Duration::from_secs(15 * 60);

/// How long a host whose day is used up is left alone: to midnight in UTC, at most
/// [`DAY_ASKED_AGAIN`].
fn until_the_day_ends(unix_now: u64) -> Duration {
    const DAY: u64 = 24 * 60 * 60;
    Duration::from_secs(DAY - unix_now % DAY).min(DAY_ASKED_AGAIN)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Tells one key from another without keeping either (0: no key).
fn fingerprint(key: Option<&(&'static str, String)>) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some((_, key)) = key else { return 0 };
    let mut h = std::hash::DefaultHasher::new();
    key.hash(&mut h);
    h.finish().max(1)
}

fn status_error(source_name: &str, url: &str, status: StatusCode, body: String) -> ProviderError {
    let body: String = body.chars().take(300).collect();
    match status {
        StatusCode::NOT_FOUND => ProviderError::NotFound(url.to_string()),
        StatusCode::TOO_MANY_REQUESTS => ProviderError::RateLimited(source_name.to_string()),
        s if s.is_server_error() => ProviderError::Unavailable {
            source_name: source_name.to_string(),
            detail: format!("HTTP {s}: {body}"),
        },
        s => ProviderError::Rejected {
            source_name: source_name.to_string(),
            status: s.as_u16(),
            body,
        },
    }
}

/// Percent-encoding for a form value: unreserved characters as they are, every other byte as
/// `%XX` (RFC 3986), which `application/x-www-form-urlencoded` accepts.
fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything one thread logs at any level, as text. Set for the whole test program, never for one
    /// thread: a log line first met by another test's thread, which has no reader, can be switched off for
    /// all of them.
    struct Logged(std::thread::ThreadId, Arc<std::sync::Mutex<String>>);

    impl tracing::Subscriber for Logged {
        fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }
        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
        fn event(&self, event: &tracing::Event<'_>) {
            struct Text<'a>(&'a mut String);
            impl tracing::field::Visit for Text<'_> {
                fn record_debug(&mut self, f: &tracing::field::Field, v: &dyn std::fmt::Debug) {
                    self.0.push_str(&format!("{f}={v:?} "));
                }
            }
            if std::thread::current().id() == self.0
                && event.metadata().target().starts_with("ct_providers")
            {
                event.record(&mut Text(&mut self.1.lock().unwrap()));
            }
        }
        fn enter(&self, _: &tracing::span::Id) {}
        fn exit(&self, _: &tracing::span::Id) {}
    }

    /// A URL can hold a key (Infura's path): no log line of a request that is tried again names
    /// it, at any level, whether the host refused it or was not there.
    #[tokio::test]
    async fn a_retry_is_logged_without_the_url() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let logged = Arc::new(std::sync::Mutex::new(String::new()));
        tracing::subscriber::set_global_default(Logged(
            std::thread::current().id(),
            logged.clone(),
        ))
        .expect("the only test that reads the log");
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v3/not-a-real-key", l.local_addr().unwrap());
        let http = HttpClient::new(HttpConfig {
            direct: true,
            max_retries: 2,
            min_interval: Duration::ZERO,
            initial_backoff: Duration::from_millis(1),
            ..HttpConfig::default()
        })
        .unwrap();
        // One answer "unavailable", then nobody there.
        let server = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf).await.unwrap();
            s.write_all(
                b"HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        });
        http.get_text("test", &url).await.unwrap_err();
        server.await.unwrap();
        let text = logged.lock().unwrap().clone();
        assert!(
            text.contains("retrying") && text.contains("network error"),
            "{text}"
        );
        assert!(!text.contains("not-a-real-key"), "{text}");
    }

    #[test]
    fn proxy_addresses_are_checked() {
        assert_eq!(
            parse_proxy(" socks5h://127.0.0.1:9150 ").unwrap(),
            "socks5h://127.0.0.1:9150"
        );
        assert_eq!(
            parse_proxy("http://u:p@proxy.example:8080/").unwrap(),
            "http://u:p@proxy.example:8080"
        );
        // Never a scheme that looks host names up around the proxy.
        assert_eq!(
            parse_proxy("socks5://me:secret@127.0.0.1:9050").unwrap(),
            "socks5h://me:secret@127.0.0.1:9050"
        );
        assert!(parse_proxy("127.0.0.1:9150").is_err());
        assert!(parse_proxy("ftp://proxy.example:21").is_err());
        assert!(
            parse_proxy("socks5h://127.0.0.1")
                .unwrap_err()
                .contains("port")
        );
        assert!(parse_proxy("http://proxy.example:8080/path").is_err());
        // The usual port of a scheme is a port as well, where it is written; it is never assumed.
        for usual in [
            "http://proxy.example:80",
            "https://proxy.example:443",
            "http://u:p@proxy.example:80",
            "http://[::1]:80",
        ] {
            assert_eq!(parse_proxy(usual).unwrap(), usual);
            assert_eq!(parse_proxy(&format!("{usual}/")).unwrap(), usual);
        }
        assert_eq!(
            parse_proxy("http://proxy.example:443").unwrap(),
            "http://proxy.example:443"
        );
        for none in [
            "http://proxy.example",
            "https://proxy.example/",
            "http://proxy.example:",
            "http://u:80@proxy.example",
            "http://[::80]",
        ] {
            assert!(parse_proxy(none).unwrap_err().contains("port"), "{none}");
        }
        assert_eq!(
            proxy_for_display("http://u:secret@proxy.example:80"),
            "http://u:(password hidden)@proxy.example:80"
        );
        assert_eq!(
            proxy_for_display("http://u:secret@proxy.example:8080"),
            "http://u:(password hidden)@proxy.example:8080"
        );
        let client = HttpClient::new(HttpConfig {
            proxy: Some("socks5h://127.0.0.1:9150".into()),
            ..HttpConfig::default()
        });
        assert!(client.is_ok());
    }

    /// A proxy that cannot be used stops every request: the host is never contacted.
    /// A proxy saved while the app runs stops the clients made before it: every request is
    /// refused before anything is sent (`proxy_usable` asks at each request), until the
    /// restart that applies it. A client told to connect directly (a test's) follows no
    /// setting. The app-wide state itself is set by the service (its own test).
    #[test]
    fn a_proxy_saved_since_the_start_refuses_every_request() {
        let reason =
            "the proxy in Settings was changed; it applies when OpenChainTrail starts again";
        let e = pending_refusal(false, Some(reason.into()), "test")
            .unwrap_err()
            .to_string();
        assert!(e.contains("nothing was sent"), "{e}");
        assert!(e.contains(reason), "{e}");
        assert!(pending_refusal(false, None, "test").is_ok());
        assert!(pending_refusal(true, Some(reason.into()), "test").is_ok());
    }

    #[tokio::test]
    async fn a_proxy_that_cannot_be_used_sends_nothing() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let client = HttpClient::new(HttpConfig {
            proxy_error: Some("it has no port".into()),
            ..HttpConfig::default()
        })
        .unwrap();
        for answer in [
            client.get_text("test", &url).await,
            client.post_json_text("test", &url, "{}").await,
            client.post_form_text("test", &url, &[("a", "b")]).await,
        ] {
            let e = answer.unwrap_err().to_string();
            assert!(e.contains("proxy in Settings cannot be used"), "{e}");
            assert!(e.contains("it has no port"), "{e}");
        }
        // Nothing reached the host.
        let waited = tokio::time::timeout(Duration::from_millis(100), listener.accept()).await;
        assert!(waited.is_err());
    }

    #[test]
    fn a_stated_suspension_is_read() {
        let trongrid = r#"{"Error":"The user exceeds the frequency limit(500), and the query server is suspended for 30 s"}"#;
        assert_eq!(suspended_for(trongrid), Some(Duration::from_secs(31)));
        let shorter = "frequency limit(5), and the query server is suspended for 17 s";
        assert_eq!(suspended_for(shorter), Some(Duration::from_secs(18)));
        assert_eq!(suspended_for("suspended for 3600 s"), Some(MAX_SUSPENSION));
        assert_eq!(suspended_for("Too Many Requests"), None);
        assert_eq!(suspended_for("suspended for a while"), None);
        assert_eq!(suspended_for("suspended for 30 minutes"), None);
    }

    /// A 429 that states its suspension is waited out once, not tried again and again: two
    /// connections, the second after the stated time.
    #[tokio::test]
    async fn a_stated_suspension_is_waited_out_once() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let h = tokio::spawn(async move {
            let mut at = Vec::new();
            for (status, body) in [
                (
                    "429 Too Many Requests",
                    "the query server is suspended for 0 s",
                ),
                ("200 OK", "fine"),
            ] {
                let (mut s, _) = l.accept().await.unwrap();
                at.push(Instant::now());
                let mut buf = vec![0u8; 8192];
                let _ = s.read(&mut buf).await.unwrap();
                let resp = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(resp.as_bytes()).await.unwrap();
            }
            at
        });
        let http = HttpClient::new(HttpConfig {
            min_interval: Duration::ZERO,
            initial_backoff: Duration::from_millis(10),
            direct: true,
            ..HttpConfig::default()
        })
        .unwrap();
        // The work's request log (ADR-0060) notes both answers: the refusal by its status
        // alone, the answer that was read with its size and hash; the host, never the path.
        let log = crate::RequestLog::new();
        let body =
            crate::with_request_log(&log, http.get_text("t", &format!("http://{addr}/x?key=k")))
                .await
                .unwrap();
        assert_eq!(body, "fine");
        let noted = log.list().requests;
        assert_eq!(noted.len(), 2, "{noted:?}");
        assert_eq!(
            (noted[0].status, noted[0].bytes, &noted[0].sha256),
            (429, 0, &None)
        );
        assert_eq!((noted[1].status, noted[1].bytes), (200, 4));
        assert_eq!(noted[1].sha256, Some(crate::sha256_hex(b"fine")));
        assert!(
            noted
                .iter()
                .all(|r| r.host == "127.0.0.1" && r.method == "GET")
        );
        assert!(!serde_json::to_string(&noted).unwrap().contains("key"));
        let at = h.await.unwrap();
        // "0 s" is waited as one second (the count is whole seconds), not the 10 ms backoff.
        assert!(
            at[1] - at[0] >= Duration::from_millis(990),
            "{:?}",
            at[1] - at[0]
        );
    }

    #[test]
    fn a_used_up_day_is_known_by_its_words_and_left_alone_no_longer_than_needed() {
        assert!(day_used_up(
            r#"{"Success":false,"Error":"Exceed the user daily usage (3000000)","StatusCode":429}"#
        ));
        assert!(!day_used_up(
            "The key exceeds the frequency limit(15), and the query server is suspended for 30 s"
        ));
        assert_eq!(until_the_day_ends(0), DAY_ASKED_AGAIN);
        assert_eq!(until_the_day_ends(86_400 * 20_000 - 60).as_secs(), 60);
        assert_eq!(fingerprint(None), 0);
        let key = |k: &str| fingerprint(Some(&("h", k.to_string())));
        assert_ne!(key("a"), key("b"));
    }

    /// The day's allowance used up: one request finds out, the next ones are not sent, and a
    /// new key is tried at once.
    #[tokio::test]
    async fn a_used_up_day_is_not_asked_again_and_a_new_key_is() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let h = tokio::spawn(async move {
            for (status, body) in [
                (
                    "429 Too Many Requests",
                    r#"{"Error":"Exceed the user daily usage (3000000)"}"#,
                ),
                ("200 OK", "fine"),
            ] {
                let (mut s, _) = l.accept().await.unwrap();
                let mut buf = vec![0u8; 8192];
                let _ = s.read(&mut buf).await.unwrap();
                let resp = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(resp.as_bytes()).await.unwrap();
            }
        });
        let keys = HostKeys::default();
        keys.set("127.0.0.1", "x-key", Some("first".into()));
        let http = HttpClient::new(HttpConfig {
            min_interval: Duration::ZERO,
            keys: keys.clone(),
            direct: true,
            ..HttpConfig::default()
        })
        .unwrap();
        let url = format!("http://{addr}/x");
        let start = Instant::now();
        for _ in 0..3 {
            let e = http.get_text("t", &url).await.unwrap_err();
            assert!(matches!(e, ProviderError::DayUsedUp(_)), "{e}");
            assert!(e.should_fall_back() && !e.is_transient());
        }
        assert!(start.elapsed() < Duration::from_secs(1));
        keys.set("127.0.0.1", "x-key", Some("second".into()));
        assert_eq!(http.get_text("t", &url).await.unwrap(), "fine");
        h.await.unwrap();
    }

    /// A server on localhost that gives each connection the next of `answers` (status line,
    /// extra header lines, body) and reports the requests it got.
    async fn serve(
        answers: Vec<(&'static str, String, String)>,
    ) -> (std::net::SocketAddr, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let h = tokio::spawn(async move {
            let mut got = Vec::new();
            for (status, headers, body) in answers {
                let (mut s, _) = l.accept().await.unwrap();
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap();
                got.push(String::from_utf8_lossy(&buf[..n]).to_string());
                if status.is_empty() {
                    continue; // the connection dropped without an answer
                }
                let resp = format!(
                    "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(resp.as_bytes()).await.unwrap();
            }
            got
        });
        (addr, h)
    }

    fn quick() -> HttpConfig {
        HttpConfig {
            min_interval: Duration::ZERO,
            initial_backoff: Duration::from_millis(1),
            direct: true,
            ..HttpConfig::default()
        }
    }

    #[test]
    fn redirects_never_take_a_key_to_another_host_or_leave_https() {
        let url = |s: &str| reqwest::Url::parse(s).unwrap();
        let keys = HostKeys::default();
        keys.set("api.trongrid.io", "TRON-PRO-API-KEY", Some("k".into()));
        let tron = url("https://api.trongrid.io/wallet/x");
        assert!(redirect_allowed(
            &keys,
            &tron,
            &url("https://api.trongrid.io/y")
        ));
        assert!(!redirect_allowed(
            &keys,
            &tron,
            &url("https://other.example/y")
        ));
        assert!(!redirect_allowed(
            &keys,
            &tron,
            &url("http://api.trongrid.io/y")
        ));
        // A host that is sent no key: followed as before, to another host too.
        let open = url("https://unkeyed.example/sdn.xml");
        assert!(redirect_allowed(
            &keys,
            &open,
            &url("https://files.example/sdn.xml")
        ));
        assert!(!redirect_allowed(
            &keys,
            &open,
            &url("http://files.example/sdn.xml")
        ));
    }

    /// A keyed host that redirects to another host: the redirect is not followed, so the key's
    /// header reaches no one else. Without a key the same redirect is followed.
    #[tokio::test]
    async fn a_redirect_from_a_keyed_host_to_another_is_not_followed() {
        for keyed in [true, false] {
            let (b, to) = serve(vec![("200 OK", String::new(), "fine".into())]).await;
            // The same machine under another host name.
            let location = format!("location: http://localhost:{}/x\r\n", b.port());
            let (a, from) = serve(vec![("302 Found", location, String::new())]).await;
            let config = quick();
            if keyed {
                config
                    .keys
                    .set("127.0.0.1", "TRON-PRO-API-KEY", Some("secret-key".into()));
            }
            let http = HttpClient::new(config).unwrap();
            let got = http.get_text("t", &format!("http://{a}/x")).await;
            assert_eq!(from.await.unwrap().len(), 1);
            if keyed {
                assert!(
                    matches!(got, Err(ProviderError::Rejected { status: 302, .. })),
                    "{got:?}"
                );
                // No request reached the other host.
                tokio::time::sleep(Duration::from_millis(200)).await;
                assert!(!to.is_finished());
                to.abort();
            } else {
                assert_eq!(got.unwrap(), "fine");
                let seen = to.await.unwrap();
                assert!(
                    !seen[0].to_ascii_lowercase().contains("referer"),
                    "{seen:?}"
                );
            }
        }
    }

    #[tokio::test]
    async fn a_body_past_the_cap_is_an_error_not_a_body() {
        let big = "x".repeat(5_000);
        let (addr, h) = serve(vec![
            ("200 OK", String::new(), big.clone()),
            ("200 OK", String::new(), big.clone()),
        ])
        .await;
        let http = HttpClient::new(HttpConfig {
            max_body: 4_999,
            ..quick()
        })
        .unwrap();
        let got = http.get_text("t", &format!("http://{addr}/x")).await;
        assert!(
            matches!(&got, Err(ProviderError::BadResponse { detail, .. }) if detail.contains("4999")),
            "{got:?}"
        );
        // At the cap it is read whole.
        let http = HttpClient::new(HttpConfig {
            max_body: 5_000,
            ..quick()
        })
        .unwrap();
        assert_eq!(
            http.get_text("t", &format!("http://{addr}/x"))
                .await
                .unwrap(),
            big
        );
        h.await.unwrap();
    }

    /// Refusals and other failures are retried against their own limits: four refusals do not
    /// use up the retries of a dropped connection.
    #[tokio::test]
    async fn refusals_do_not_spend_the_retries_of_other_failures() {
        let refused = || {
            (
                "429 Too Many Requests",
                String::new(),
                "slow down".to_string(),
            )
        };
        let (addr, h) = serve(vec![
            refused(),
            refused(),
            refused(),
            refused(),
            ("", String::new(), String::new()),
            ("200 OK", String::new(), "fine".into()),
        ])
        .await;
        let http = HttpClient::new(quick()).unwrap();
        assert_eq!(
            http.get_text("t", &format!("http://{addr}/x"))
                .await
                .unwrap(),
            "fine"
        );
        assert_eq!(h.await.unwrap().len(), 6);
    }

    /// A one-request HTTP server on localhost that answers with the request it got.
    async fn echo_once(status: &'static str) -> (String, tokio::task::JoinHandle<()>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let resp = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{req}",
                req.len()
            );
            s.write_all(resp.as_bytes()).await.unwrap();
        });
        (format!("http://{addr}/x"), h)
    }

    /// The label file's download (ADR-0130): asked for once, whatever comes; one of the largest
    /// size allowed is read whole, one byte more is an error, and so is a page that is not there.
    #[tokio::test]
    async fn a_file_is_asked_for_once_and_read_up_to_its_limit() {
        for (status, body, max, want) in [
            ("200 OK", "labels", 6, Some("labels")),
            ("200 OK", "labels!", 6, None),
            ("404 Not Found", "none", 6, None),
            ("503 Service Unavailable", "busy", 6, None),
        ] {
            // The second answer is there for a second request, which must not come.
            let answers = vec![(status, String::new(), body.to_string()); 2];
            let (addr, server) = serve(answers).await;
            let http = HttpClient::new(quick()).unwrap();
            let got = http.get_bytes("t", &format!("http://{addr}/x"), max).await;
            assert_eq!(
                got.ok().as_deref(),
                want.map(str::as_bytes),
                "{status} {body}"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
            assert!(!server.is_finished(), "{status}: asked twice");
            server.abort();
        }
    }

    /// A timestamp calendar's request: the bytes sent as they are, the answer's bytes back,
    /// never past the limit; a failure is an error, not an answer (ADR-0072).
    #[tokio::test]
    async fn bytes_are_posted_once_and_read_within_the_limit() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let http = HttpClient::new(quick()).unwrap();
        // A server that reads the whole request (headers, then the body by its length) and
        // answers with its body.
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/digest", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).await.unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_ascii_lowercase();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len: usize = text
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .and_then(|v| v.trim().parse().ok())
                        .unwrap_or(0);
                    if got.len() >= end + 4 + len || n == 0 {
                        let body = got[end + 4..].to_vec();
                        let head = format!(
                            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                            body.len()
                        );
                        s.write_all(head.as_bytes()).await.unwrap();
                        s.write_all(&body).await.unwrap();
                        return text[..end].to_string();
                    }
                }
            }
        });
        let got = http
            .post_bytes("t", &url, vec![1, 2, 0xfe], "application/x-test", 4096)
            .await
            .unwrap();
        let head = h.await.unwrap();
        assert_eq!(got, [1, 2, 0xfe]);
        assert!(head.starts_with("post /digest"), "{head}");
        assert!(head.contains("accept: application/x-test"), "{head}");
        let (url, h) = echo_once("200 OK").await;
        let big = http.post_bytes("t", &url, vec![0; 64], "a/b", 16).await;
        let _ = h.await;
        assert!(
            matches!(big, Err(ProviderError::BadResponse { .. })),
            "{big:?}"
        );
        let (url, h) = echo_once("503 Service Unavailable").await;
        assert!(
            http.post_bytes("t", &url, vec![0], "a/b", 4096)
                .await
                .is_err()
        );
        h.await.unwrap();
    }

    /// An answer that holds the key the request was sent with is listed by its hash and never
    /// kept as received; one without is kept (ADR-0072).
    #[tokio::test]
    async fn an_answer_holding_the_key_sent_is_not_kept() {
        let config = quick();
        config.keys.set(
            "127.0.0.1",
            "TRON-PRO-API-KEY",
            Some("secret-key-42".into()),
        );
        let http = HttpClient::new(config).unwrap();
        let log = crate::requests::RequestLog::keeping_answers();
        let (url, h) = echo_once("200 OK").await;
        let echoed = crate::requests::with_request_log(&log, http.get_text("t", &url))
            .await
            .unwrap();
        h.await.unwrap();
        assert!(echoed.contains("secret-key-42"));
        let (b, from) = serve(vec![("200 OK", String::new(), "plain".into())]).await;
        crate::requests::with_request_log(&log, http.get_text("t", &format!("http://{b}/y")))
            .await
            .unwrap();
        from.await.unwrap();
        assert_eq!(log.list().requests.len(), 2);
        let kept = log.take_answers().unwrap();
        assert_eq!(kept.withheld, 1);
        assert_eq!(kept.answers.len(), 1);
        assert_eq!(kept.answers[0].body, b"plain");
    }

    /// A host that accepts the connection and never answers: the error says it timed out, not
    /// only that sending failed (the accuracy gate could not tell why, 2026-12-11).
    #[tokio::test]
    async fn a_failed_request_says_why() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let h = tokio::spawn(async move {
            let (s, _) = l.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
            drop(s);
        });
        let http = HttpClient::new(HttpConfig {
            max_retries: 0,
            timeout: Duration::from_millis(300),
            direct: true,
            ..HttpConfig::default()
        })
        .unwrap();
        let err = http
            .get_text("t", &format!("http://{addr}/x"))
            .await
            .unwrap_err()
            .to_string();
        h.abort();
        assert!(err.contains("error sending request"), "{err}");
        assert!(err.to_ascii_lowercase().contains("timed out"), "{err}");
        assert!(err.contains("no answer in time. Try again"), "{err}");
    }

    #[tokio::test]
    async fn a_connection_that_fails_says_so_in_plain_words_and_names_the_proxy() {
        // A port nothing listens on: taken, then let go.
        let closed = {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            l.local_addr().unwrap()
        };
        let ask = |proxy: Option<String>, direct: bool| async move {
            let http = HttpClient::new(HttpConfig {
                max_retries: 0,
                direct,
                proxy,
                proxy_error: None,
                ..HttpConfig::default()
            })
            .unwrap();
            http.get_text("t", &format!("http://{closed}/x"))
                .await
                .unwrap_err()
                .to_string()
        };
        let plain = ask(None, true).await;
        assert!(
            plain.contains("it could not be reached. Try again in a minute"),
            "{plain}"
        );
        assert!(!plain.contains("proxy"), "{plain}");
        let through = ask(Some(format!("http://{closed}")), true).await;
        assert!(
            through.contains("the proxy in Settings did not answer"),
            "{through}"
        );
    }

    /// A host that accepts every connection and never answers; counts the connections.
    async fn silent_host() -> (
        String,
        std::sync::Arc<std::sync::atomic::AtomicUsize>,
        tokio::task::JoinHandle<()>,
    ) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = seen.clone();
        let h = tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((s, _)) = l.accept().await {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                held.push(s);
            }
        });
        (format!("http://{addr}/x"), seen, h)
    }

    fn silent_host_client(rest: Option<Duration>) -> HttpClient {
        HttpClient::new(HttpConfig {
            max_retries: 1,
            initial_backoff: Duration::from_millis(10),
            min_interval: Duration::from_millis(1),
            timeout: Duration::from_millis(200),
            unreachable_rest: rest,
            direct: true,
            ..HttpConfig::default()
        })
        .unwrap()
    }

    /// The gate's client (ADR-0035 A.9): after a request got no answer on any try, the host
    /// is not asked again until its rest is over, and the error says why nothing was asked.
    #[tokio::test]
    async fn a_host_that_stops_answering_rests() {
        let (url, seen, h) = silent_host().await;
        // A rest long enough to outlast the next two calls on a stalled runner.
        let http = silent_host_client(Some(Duration::from_secs(3)));
        let first = http.get_text("t", &url).await.unwrap_err().to_string();
        assert!(first.to_ascii_lowercase().contains("timed out"), "{first}");
        assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(http.longest_rest().await > Duration::ZERO);

        let started = Instant::now();
        let second = http.get_text("t", &url).await.unwrap_err().to_string();
        assert!(started.elapsed() < Duration::from_secs(1), "not at once");
        assert!(second.contains("not asked"), "{second}");
        assert!(second.contains("127.0.0.1"), "{second}");
        // A clone shares the rest.
        let third = http.clone().get_text("t", &url).await.unwrap_err();
        assert!(third.to_string().contains("not asked"), "{third}");
        assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 2);

        // Once the rest is over, the host is asked again.
        tokio::time::sleep(http.longest_rest().await + Duration::from_millis(50)).await;
        assert_eq!(http.longest_rest().await, Duration::ZERO);
        let again = http.get_text("t", &url).await.unwrap_err().to_string();
        assert!(again.to_ascii_lowercase().contains("timed out"), "{again}");
        assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 4);
        h.abort();
    }

    /// Where another source stands in, a host that takes the connection and never greets costs one
    /// short wait, not five long ones.
    #[tokio::test]
    async fn a_host_that_never_greets_is_given_up_soon_where_another_stands_in() {
        let (url, seen, h) = silent_host().await;
        let client = |stand_in| {
            HttpClient::new(HttpConfig {
                max_retries: 2,
                initial_backoff: Duration::from_millis(10),
                min_interval: Duration::from_millis(1),
                connect_timeout: Some(Duration::from_millis(200)),
                stand_in,
                direct: true,
                ..HttpConfig::default()
            })
            .unwrap()
        };
        let asked = || seen.load(std::sync::atomic::Ordering::SeqCst);
        let greeted = url.replace("http://", "https://");
        let e = client(true).get_text("t", &greeted).await.unwrap_err();
        assert!(e.to_string().contains("no answer in time"), "{e}");
        assert_eq!(asked(), 1);
        client(false).get_text("t", &greeted).await.unwrap_err();
        assert_eq!(asked(), 4);
        h.abort();
    }

    /// Where another source stands in, a host that refuses is asked twice, and then left alone.
    #[tokio::test]
    async fn a_host_that_refuses_is_left_alone_where_another_stands_in() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for (says, tries) in [("", 2), ("retry-after: 9\r\n", 1)] {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/x", l.local_addr().unwrap());
            let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let counter = seen.clone();
            let h = tokio::spawn(async move {
                while let Ok((mut s, _)) = l.accept().await {
                    counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let _ = s.read(&mut [0u8; 1024]).await;
                    let answer = format!(
                        "HTTP/1.1 429 Too Many Requests\r\n{says}content-length: 0\r\nconnection: close\r\n\r\n"
                    );
                    let _ = s.write_all(answer.as_bytes()).await;
                }
            });
            let http = HttpClient::new(HttpConfig {
                initial_backoff: Duration::from_millis(10),
                min_interval: Duration::from_millis(1),
                stand_in: true,
                direct: true,
                ..HttpConfig::default()
            })
            .unwrap();
            for _ in 0..3 {
                let e = http.get_text("t", &url).await.unwrap_err();
                assert!(matches!(e, ProviderError::RateLimited(_)), "{e}");
            }
            assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), tries);
            // Requests that belong together wait the pause out instead.
            let wait = tokio::time::timeout(
                Duration::from_millis(200),
                patient(http.get_text("t", &url)),
            );
            assert!(wait.await.is_err());
            assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), tries);
            h.abort();
        }
    }

    /// The person pressed Stop: a request waiting for an answer ends at once, and no other is
    /// sent for that work; other work goes on.
    #[tokio::test]
    async fn stopped_work_waits_for_no_answer() {
        let (url, seen, h) = silent_host().await;
        let http = silent_host_client(None);
        let log = crate::RequestLog::new();
        let stop = log.clone();
        let count = seen.clone();
        tokio::spawn(async move {
            while count.load(std::sync::atomic::Ordering::SeqCst) == 0 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            stop.stop();
        });
        let (first, second) = crate::with_request_log(&log, async {
            (
                http.get_text("t", &url).await,
                http.get_text("t", &url).await,
            )
        })
        .await;
        assert!(matches!(first, Err(ProviderError::Cancelled)), "{first:?}");
        assert!(matches!(second, Err(ProviderError::Cancelled)));
        assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 1);
        // The one that was sent is listed, as one without an answer.
        let list = log.list().requests;
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].status, &list[0].sha256), (0, &None));
        assert_eq!(log.waiting(), None);
        let other = http.get_text("t", &url).await.unwrap_err();
        assert!(!matches!(other, ProviderError::Cancelled));
        h.abort();
    }

    /// A request stopped while its answer was still coming in is listed too: the host was asked.
    #[tokio::test]
    async fn a_request_stopped_halfway_through_its_answer_is_listed() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/x", l.local_addr().unwrap());
        let log = crate::RequestLog::new();
        let stop = log.clone();
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let _ = s.read(&mut buf).await.unwrap();
            let head = b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\nhalf";
            s.write_all(head).await.unwrap();
            // The client waits for the rest by now.
            tokio::time::sleep(Duration::from_millis(100)).await;
            stop.stop();
            std::future::pending::<()>().await;
        });
        let http = HttpClient::new(HttpConfig {
            direct: true,
            ..HttpConfig::default()
        })
        .unwrap();
        let r = crate::with_request_log(&log, http.get_text("t", &url)).await;
        assert!(matches!(r, Err(ProviderError::Cancelled)), "{r:?}");
        let list = log.list().requests;
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].status, &list[0].sha256), (200, &None));
        h.abort();
        // One that could not be sent is listed once a try.
        let log = crate::RequestLog::new();
        let http = HttpClient::new(HttpConfig {
            max_retries: 0,
            direct: true,
            ..HttpConfig::default()
        })
        .unwrap();
        let closed = http.get_text("t", "http://127.0.0.1:1/x");
        crate::with_request_log(&log, closed).await.unwrap_err();
        assert_eq!(log.list().requests.len(), 1);
    }

    /// A host that answered one try (here 503, then silence) has not stopped answering: it
    /// does not rest.
    #[tokio::test]
    async fn a_host_that_answered_a_try_does_not_rest() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = seen.clone();
        let h = tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((mut s, _)) = l.accept().await {
                if counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                    let mut buf = vec![0u8; 8192];
                    let _ = s.read(&mut buf).await;
                    let _ = s
                        .write_all(b"HTTP/1.1 503 Service Unavailable\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                        .await;
                } else {
                    held.push(s);
                }
            }
        });
        let url = format!("http://{addr}/x");
        let http = silent_host_client(Some(Duration::from_secs(60)));
        let err = http.get_text("t", &url).await.unwrap_err().to_string();
        assert!(err.to_ascii_lowercase().contains("timed out"), "{err}");
        assert_eq!(http.longest_rest().await, Duration::ZERO);
        let again = http.get_text("t", &url).await.unwrap_err().to_string();
        assert!(!again.contains("not asked"), "{again}");
        assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 4);
        h.abort();
    }

    /// The app's client: hosts never rest, every request is sent with all its tries.
    #[tokio::test]
    async fn without_a_rest_every_request_is_sent() {
        let (url, seen, h) = silent_host().await;
        let http = silent_host_client(None);
        for _ in 0..2 {
            let err = http.get_text("t", &url).await.unwrap_err().to_string();
            assert!(err.to_ascii_lowercase().contains("timed out"), "{err}");
        }
        assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 4);
        assert_eq!(http.longest_rest().await, Duration::ZERO);
        h.abort();
    }

    #[test]
    fn a_rest_ends_keeps_the_later_end_and_an_answer_ends_it() {
        let now = Instant::now();
        let mut p = HostPace::new(now);
        assert_eq!(p.rest_left(now), None);
        p.unanswered(now, Duration::from_secs(600));
        p.unanswered(now, Duration::from_secs(60));
        assert_eq!(p.rest_left(now), Some(Duration::from_secs(600)));
        assert_eq!(p.rest_left(now + Duration::from_secs(600)), None);
        p.succeeded();
        assert_eq!(p.rest_left(now), None);
    }

    #[tokio::test]
    async fn a_key_goes_only_to_its_host_in_its_header() {
        let config = HttpConfig {
            max_retries: 0,
            direct: true,
            ..HttpConfig::default()
        };
        let keys = config.keys.clone();
        let http = HttpClient::new(config).unwrap();
        let (url, h) = echo_once("200 OK").await;
        let seen = http.get_text("t", &url).await.unwrap();
        h.await.unwrap();
        assert!(
            !seen.to_ascii_lowercase().contains("tron-pro-api-key"),
            "{seen}"
        );

        keys.set("127.0.0.1", "TRON-PRO-API-KEY", Some("k-123".into()));
        keys.set("example.invalid", "TRON-PRO-API-KEY", Some("other".into()));
        let (url, h) = echo_once("200 OK").await;
        let seen = http.get_text("t", &url).await.unwrap();
        h.await.unwrap();
        assert!(
            seen.to_ascii_lowercase()
                .contains("tron-pro-api-key: k-123"),
            "{seen}"
        );
        assert!(!seen.contains("other"));
        assert!(!url.contains("k-123"));

        // Refused: the error says so and never holds the key.
        let (url, h) = echo_once("401 Unauthorized").await;
        let err = http.get_text("t", &url).await.unwrap_err().to_string();
        h.await.unwrap();
        assert!(err.contains("the saved API key was refused"), "{err}");
        assert!(!err.contains("k-123"), "{err}");

        keys.set("127.0.0.1", "TRON-PRO-API-KEY", None);
        let (url, h) = echo_once("200 OK").await;
        let seen = http.get_text("t", &url).await.unwrap();
        h.await.unwrap();
        assert!(!seen.contains("k-123"));
    }

    /// TronGrid suspends a caller sooner for its account requests than for its node's: those keep
    /// a gap of their own, and hold up nothing else (the node's requests, other hosts).
    #[tokio::test]
    async fn one_kind_of_request_keeps_its_own_gap() {
        let config = crate::public_http_config();
        // How long after the last such request each may go out.
        let gap = |rest: &str| {
            let u = reqwest::Url::parse(&format!("https://{rest}")).unwrap();
            let kinds = config.kind_gaps.iter().filter(|k| k.is(&u));
            kinds.map(|k| k.gap.as_millis()).max().unwrap_or(0)
        };
        assert_eq!(gap("api.trongrid.io/v1/accounts/TAddr"), 1100);
        let list = "api.trongrid.io/v1/accounts/TAddr/transactions/trc20?limit=200";
        assert_eq!(gap(list), 650);
        assert_eq!(gap("api.trongrid.io/wallet/getblock"), 500);
        assert_eq!(gap("api.trongrid.io/wallet/gettransactionbyid"), 0);
        assert_eq!(gap("localhost/v1/accounts/TAddr"), 0);

        const GAP: Duration = Duration::from_millis(300);
        let http = HttpClient::new(HttpConfig {
            min_interval: Duration::ZERO,
            kind_gaps: &[KindGap {
                host: "h",
                path: "/a/",
                last_part: false,
                gap: GAP,
                without_key: GAP,
                holds_host: false,
            }],
            ..HttpConfig::default()
        })
        .unwrap();
        let start = Instant::now();
        let clone = http.clone();
        let ((), (), after) = tokio::join!(
            http.wait_for_turn("h", &[0]),
            clone.wait_for_turn("h", &[0]),
            async {
                http.wait_for_turn("h", &[]).await;
                start.elapsed()
            }
        );
        assert!(after < GAP, "{after:?}");
        assert!(start.elapsed() >= GAP);

        // One that counts for several holds back whatever comes next.
        let http = HttpClient::new(HttpConfig {
            min_interval: Duration::ZERO,
            kind_gaps: &[KindGap {
                host: "h",
                path: "/a/",
                last_part: false,
                gap: GAP,
                without_key: GAP,
                holds_host: true,
            }],
            ..HttpConfig::default()
        })
        .unwrap();
        let start = Instant::now();
        http.wait_for_turn("h", &[0]).await;
        http.wait_for_turn("other", &[]).await;
        assert!(start.elapsed() < GAP);
        http.wait_for_turn("h", &[]).await;
        assert!(start.elapsed() >= GAP);
    }

    /// A host that refuses for minutes (`HttpConfig::refused_rests`): one refusal ends the
    /// request, nothing more is sent until the rest is over, and a key lifts it. The key's
    /// refusal never shows it, sent as a bearer or not.
    #[tokio::test]
    async fn a_host_that_refuses_for_long_is_left_alone_without_a_key() {
        let refused = (
            "429 Too Many Requests",
            "retry-after: 0\r\n".into(),
            "no".into(),
        );
        let fine = ("200 OK", String::new(), "fine".to_string());
        let wrong = ("403 Forbidden", String::new(), "not k-123".to_string());
        let (addr, h) = serve(vec![refused, fine, wrong]).await;
        let mut config = HttpConfig {
            min_interval: Duration::ZERO,
            direct: true,
            ..HttpConfig::default()
        };
        let rest = Duration::from_secs(600);
        config.refused_rests.insert("127.0.0.1".into(), rest);
        let keys = config.keys.clone();
        let http = HttpClient::new(config).unwrap();
        let url = format!("http://{addr}/x");
        for _ in 0..3 {
            let e = http.get_text("t", &url).await.unwrap_err();
            assert!(matches!(e, ProviderError::RateLimited(_)), "{e}");
        }
        keys.set("127.0.0.1", "Authorization", Some("Bearer k-123".into()));
        assert_eq!(http.get_text("t", &url).await.unwrap(), "fine");
        let e = http.get_text("t", &url).await.unwrap_err().to_string();
        assert!(e.contains("<key>") && !e.contains("k-123"), "{e}");
        assert_eq!(h.await.unwrap().len(), 3);
    }

    #[test]
    fn a_keyed_host_has_its_own_pace() {
        let mut config = HttpConfig::default();
        config
            .host_intervals
            .insert("h".into(), Duration::from_millis(500));
        config
            .keyed_intervals
            .insert("h".into(), Duration::from_millis(100));
        let keys = config.keys.clone();
        let http = HttpClient::new(config).unwrap();
        assert_eq!(http.interval("h"), Duration::from_millis(500));
        keys.set("h", "X-Key", Some("k".into()));
        assert_eq!(http.interval("h"), Duration::from_millis(100));
        assert!(!format!("{keys:?}").contains("\"k\""));
    }

    #[test]
    fn a_refusing_host_is_slowed_down_then_recovers() {
        let mut p = HostPace::new(Instant::now());
        let interval = Duration::from_millis(200);
        p.refused(interval);
        assert_eq!(p.extra, interval);
        p.refused(interval);
        assert_eq!(p.extra, interval * 2);
        for _ in 0..10 {
            p.refused(interval);
        }
        assert_eq!(p.extra, MAX_EXTRA_GAP);
        for _ in 0..40 {
            p.succeeded();
        }
        assert_eq!(p.extra, Duration::ZERO);
    }

    /// A host that suspends whatever comes faster than its limit: the pace settles just above
    /// the limit and stays there, where it used to speed up into a suspension every few answers.
    #[test]
    fn the_pace_settles_above_a_suspending_hosts_limit() {
        let interval = Duration::from_millis(500);
        let limit = Duration::from_millis(900);
        let mut p = HostPace::new(Instant::now());
        let (mut refusals, mut late_refusals, mut gaps) = (0, 0, Vec::new());
        for n in 0..500 {
            let gap = interval + p.extra;
            if gap < limit {
                p.refused(interval);
                p.suspended(interval);
                refusals += 1;
                if n >= 100 {
                    late_refusals += 1;
                }
            } else {
                p.succeeded();
                if n >= 100 {
                    gaps.push(gap);
                }
            }
        }
        // A handful while it learns, then one try at the limit about every ninety answers.
        assert!(refusals <= 12, "{refusals} refusals");
        assert!(
            late_refusals <= 5,
            "{late_refusals} refusals after the first hundred"
        );
        // And no slower than a quarter above the limit once it has settled.
        let usual = gaps[gaps.len() / 2];
        assert!(usual >= limit && usual <= limit + limit / 4, "{usual:?}");
    }

    /// Suspended again and again, whatever the pace (a quota counted over a longer time): the
    /// kept gap stops at five times the host's interval, and gives way when the host answers.
    #[test]
    fn the_kept_gap_has_an_end_and_gives_way() {
        let interval = Duration::from_millis(500);
        let mut p = HostPace::new(Instant::now());
        for _ in 0..40 {
            p.refused(interval);
            p.suspended(interval);
            for _ in 0..3 {
                p.succeeded();
            }
        }
        let most = interval * MAX_KEPT_GAP_TIMES;
        assert!(interval + p.floor <= most && interval + p.floor > most * 9 / 10);
        for _ in 0..4000 {
            p.succeeded();
        }
        assert_eq!((p.floor, p.extra), (Duration::ZERO, Duration::ZERO));
        // A host that only refuses keeps no gap.
        for _ in 0..5 {
            p.refused(interval);
        }
        assert_eq!(p.floor, Duration::ZERO);
    }
}

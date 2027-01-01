//! Test transport: answers requests from real responses saved under `tests/fixtures`.
//!
//! Each test has its own set: `tests/fixtures/<source>/<set>.index.json` maps every URL the
//! adapter requested to the file holding the saved response, so a test fails loudly (naming
//! the URL) when the adapter asks for anything it did not ask for when the set was recorded.
//! A response that was an HTTP 404 is saved as a file holding `NOT FOUND`. A POST (JSON-RPC)
//! is indexed as `POST <url> <body>`; a key sent in a header is never part of it.
//!
//! With `CT_RECORD_FIXTURES=1`, a URL missing from the set is fetched live once and added to
//! it (used only when writing a test; normal runs never touch the network).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::error::{ProviderError, Result};
use crate::http::{HttpClient, HttpConfig, Transport};

const NOT_FOUND: &str = "NOT FOUND";

pub(crate) struct Fixtures {
    dir: PathBuf,
    set: String,
    index: Mutex<BTreeMap<String, String>>,
    /// Every URL requested, in order.
    requests: Mutex<Vec<String>>,
    live: tokio::sync::OnceCell<HttpClient>,
}

impl Fixtures {
    /// The saved set `set` of `tests/fixtures/<source>`.
    pub(crate) fn new(source: &str, set: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(source);
        let index_path = dir.join(format!("{set}.index.json"));
        let index = match std::fs::read_to_string(&index_path) {
            Ok(s) => {
                serde_json::from_str(&s).unwrap_or_else(|e| panic!("{}: {e}", index_path.display()))
            }
            Err(_) => BTreeMap::new(),
        };
        Fixtures {
            dir,
            set: set.to_string(),
            index: Mutex::new(index),
            requests: Mutex::new(Vec::new()),
            live: tokio::sync::OnceCell::new(),
        }
    }

    /// The index entry for a request (keys travel in headers, never in a stored URL).
    fn stored(&self, url: &str) -> String {
        url.to_string()
    }

    pub(crate) fn path(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }

    /// Number of requests made so far whose URL contains `part`.
    pub(crate) fn requested(&self, part: &str) -> usize {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|u| u.contains(part))
            .count()
    }

    fn recording() -> bool {
        std::env::var("CT_RECORD_FIXTURES").is_ok_and(|v| v == "1")
    }

    fn file_name(&self, n: usize) -> String {
        format!("{}-{n:03}.json", self.set)
    }

    async fn record(
        &self,
        source_name: &str,
        url: &str,
        post: Option<(&str, &str)>,
        stored: &str,
    ) -> Result<String> {
        let http = self
            .live
            .get_or_try_init(|| async {
                let keys = crate::HostKeys::default();
                // Sent in a header, so it is in nothing that is saved.
                crate::set_alchemy_tron_key(&keys, std::env::var("CT_ALCHEMY_KEY").ok());
                crate::set_blockscout_key(&keys, std::env::var("CT_BLOCKSCOUT_KEY").ok());
                HttpClient::new(HttpConfig {
                    min_interval: std::time::Duration::from_millis(1_000),
                    keys,
                    ..HttpConfig::default()
                })
            })
            .await?;
        let mut body = None;
        for _ in 0..6 {
            let answer = match post {
                // An empty key: a plain JSON POST (a Tron node's `/wallet/…` calls).
                Some((body, "")) => http.post_json_text(source_name, url, body).await,
                Some((body, key)) => {
                    http.post_json_text_bearer(source_name, url, body, key)
                        .await
                }
                None => http.get_text(source_name, url).await,
            };
            match answer {
                Ok(b) if b.contains("Too many requests") || b.contains("rate limit") => {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                }
                Ok(b) => {
                    body = Some(b);
                    break;
                }
                Err(ProviderError::NotFound(_)) => {
                    body = Some(NOT_FOUND.to_string());
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        let body = body.expect("still rate limited while recording a fixture");
        let mut index = self.index.lock().unwrap();
        let file = self.file_name(index.len());
        std::fs::create_dir_all(&self.dir).expect("fixture dir");
        std::fs::write(self.dir.join(&file), &body).expect("write fixture");
        index.insert(stored.to_string(), file);
        let index_path = self.dir.join(format!("{}.index.json", self.set));
        let json = serde_json::to_string_pretty(&*index).expect("index json");
        std::fs::write(index_path, json + "\n").expect("write index");
        Ok(body)
    }
}

impl Fixtures {
    async fn answer(
        &self,
        source_name: &str,
        url: &str,
        post: Option<(&str, &str)>,
    ) -> Result<String> {
        let stored = match post {
            Some((body, _)) => self.stored(&format!("POST {url} {body}")),
            None => self.stored(url),
        };
        self.requests.lock().unwrap().push(stored.clone());
        let file = self.index.lock().unwrap().get(&stored).cloned();
        let body = match file {
            Some(file) => {
                let path = self.dir.join(&file);
                std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            }
            None if Self::recording() => self.record(source_name, url, post, &stored).await?,
            None => panic!(
                "no fixture for {stored} in set {} (record with CT_RECORD_FIXTURES=1)",
                self.set
            ),
        };
        if body == NOT_FOUND {
            return Err(ProviderError::NotFound(url.to_string()));
        }
        Ok(body)
    }
}

/// A saved set whose answers to URLs containing `part` are changed by `alter` before the
/// adapter reads them: for the cases no real response shows.
pub(crate) struct Altered<F> {
    pub(crate) inner: Fixtures,
    pub(crate) part: &'static str,
    pub(crate) alter: F,
}

impl<F: Fn(&mut serde_json::Value) + Send + Sync> Altered<F> {
    fn altered(&self, url: &str, body: String) -> String {
        if !url.contains(self.part) {
            return body;
        }
        let mut v: serde_json::Value = serde_json::from_str(&body).expect("a JSON fixture");
        (self.alter)(&mut v);
        v.to_string()
    }
}

#[async_trait]
impl<F: Fn(&mut serde_json::Value) + Send + Sync> Transport for Altered<F> {
    async fn get_text(&self, source_name: &str, url: &str) -> Result<String> {
        let body = self.inner.get_text(source_name, url).await?;
        Ok(self.altered(url, body))
    }

    async fn post_json_text(&self, source_name: &str, url: &str, body: &str) -> Result<String> {
        let answer = self.inner.post_json_text(source_name, url, body).await?;
        Ok(self.altered(url, answer))
    }
}

#[async_trait]
impl Transport for Fixtures {
    async fn get_text(&self, source_name: &str, url: &str) -> Result<String> {
        self.answer(source_name, url, None).await
    }

    /// Saved by hand (cut to a few transactions): never recorded.
    async fn get_bytes(&self, _: &str, url: &str) -> Result<Vec<u8>> {
        self.requests.lock().unwrap().push(url.to_string());
        let index = self.index.lock().unwrap();
        let name = index
            .get(url)
            .unwrap_or_else(|| panic!("no saved bytes for {url}"));
        Ok(std::fs::read(self.dir.join(name)).unwrap())
    }

    async fn post_json_text_bearer(
        &self,
        source_name: &str,
        url: &str,
        body: &str,
        key: &str,
    ) -> Result<String> {
        self.answer(source_name, url, Some((body, key))).await
    }

    async fn post_json_text(&self, source_name: &str, url: &str, body: &str) -> Result<String> {
        self.answer(source_name, url, Some((body, ""))).await
    }
}

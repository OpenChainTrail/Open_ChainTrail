//! A public Electrum server as a reader of what the verifier proves by hash: a transaction's
//! bytes, its Merkle proof and a block's header. Nothing else is asked of it: where an output
//! went and an address's counts are facts two independent sources must agree on, and those stay
//! with the Esplora hosts.
//!
//! The server need not be trusted: every answer is checked against a hash the verifier already
//! holds (the txid, the block's hash, the header's Merkle root), so a wrong answer is the same
//! as no answer and the next reader is asked. That is also why the server's certificate is not
//! checked against a certificate authority: public Electrum servers sign their own, as wallets
//! expect, and the connection is encrypted only so that nobody on the way reads what is asked.
//!
//! One connection per server, kept open; requests go one after another, or a few at once on
//! that connection when several transactions are wanted together (`raw_many`), as a wallet
//! does when it opens.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ct_providers::{ProviderError, Result};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio_rustls::rustls;

use super::source::{Counts, MerkleProof, ProofSource, Spend};

/// The longest wait for a connection or for one answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
/// Transactions asked for at once on one connection.
pub const AT_ONCE: usize = 10;
/// The rest between two groups of requests.
const REST: Duration = Duration::from_millis(40);
/// After this many failures in a row the server is left alone for the rest of the check.
const GIVE_UP_AFTER: u32 = 3;
/// An answer slower than this is slower than the sources the server is asked in place of.
const SLOW: Duration = Duration::from_millis(1500);
/// After this many slow groups in a row the server is left alone for the rest of the check: a
/// server that slows a caller down is saying it has had enough.
const SLOW_GROUPS: u32 = 3;
/// The longest line an answer may be (a transaction of four million weight units in hex, and
/// room for the envelope).
const MAX_LINE: usize = 9 << 20;

trait Wire: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Wire for T {}

struct Conn {
    io: BufReader<Box<dyn Wire>>,
    next_id: u64,
}

struct State {
    conn: Option<Conn>,
    failures: u32,
    /// Groups of requests in a row whose answers took longer than [`SLOW`] each.
    slow: u32,
}

/// What a server was asked in a check, for whoever times it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Asked {
    /// Requests answered.
    pub answered: u64,
    /// The time those answers took, in milliseconds.
    pub millis: u64,
    /// Connections or groups of requests that failed.
    pub failed: u64,
    /// Whether the server was left alone (it kept failing, or kept answering slowly).
    pub left_alone: bool,
}

/// One Electrum server.
pub struct ElectrumProofs {
    name: String,
    host: String,
    port: u16,
    tls: bool,
    state: Mutex<State>,
    asked: std::sync::Mutex<Asked>,
}

impl ElectrumProofs {
    /// A server reached over TLS (the usual port is 50002).
    pub fn tls(host: &str, port: u16) -> Self {
        Self::new(host, port, true)
    }

    /// A server reached without encryption: for tests against a server on this computer.
    pub fn plain(host: &str, port: u16) -> Self {
        Self::new(host, port, false)
    }

    fn new(host: &str, port: u16, tls: bool) -> Self {
        ElectrumProofs {
            name: format!("{host} (Electrum)"),
            host: host.to_string(),
            port,
            tls,
            state: Mutex::new(State {
                conn: None,
                failures: 0,
                slow: 0,
            }),
            asked: std::sync::Mutex::new(Asked::default()),
        }
    }

    /// What this server was asked so far.
    pub fn asked(&self) -> Asked {
        *self.asked.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn count(&self, f: impl FnOnce(&mut Asked)) {
        f(&mut self.asked.lock().unwrap_or_else(|e| e.into_inner()));
    }

    fn down(&self, detail: impl Into<String>) -> ProviderError {
        ProviderError::Unavailable {
            source_name: self.name.clone(),
            detail: detail.into(),
        }
    }

    fn bad(&self, detail: impl Into<String>) -> ProviderError {
        ProviderError::BadResponse {
            source_name: self.name.clone(),
            detail: detail.into(),
        }
    }

    fn unsupported<T>(&self, what: &str) -> Result<T> {
        Err(ProviderError::Unsupported(format!("{}: {what}", self.name)))
    }

    async fn connect(&self) -> Result<Conn> {
        let tcp = tokio::time::timeout(
            ANSWER_TIMEOUT,
            TcpStream::connect((self.host.as_str(), self.port)),
        )
        .await
        .map_err(|_| self.down("no connection in time"))?
        .map_err(|e| self.down(format!("no connection: {e}")))?;
        let _ = tcp.set_nodelay(true);
        let io: Box<dyn Wire> = if self.tls {
            let name = rustls::pki_types::ServerName::try_from(self.host.clone())
                .map_err(|e| self.down(format!("not a server name: {e}")))?;
            let tls = tokio::time::timeout(
                ANSWER_TIMEOUT,
                tokio_rustls::TlsConnector::from(any_certificate()).connect(name, tcp),
            )
            .await
            .map_err(|_| self.down("no encrypted connection in time"))?
            .map_err(|e| self.down(format!("no encrypted connection: {e}")))?;
            Box::new(tls)
        } else {
            Box::new(tcp)
        };
        let mut conn = Conn {
            io: BufReader::new(io),
            next_id: 0,
        };
        // The protocol's first message: who asks, and the version spoken.
        self.exchange(
            &mut conn,
            &[("server.version", json!(["ChainTrail", "1.4"]))],
        )
        .await?
        .pop()
        .unwrap_or(Ok(Value::Null))?;
        Ok(conn)
    }

    /// Send the requests together and read their answers, in the order asked. An `Err` outside
    /// is the connection's (it is closed then); one inside is the server's answer to that request.
    async fn exchange(
        &self,
        conn: &mut Conn,
        calls: &[(&str, Value)],
    ) -> Result<Vec<Result<Value>>> {
        let first = conn.next_id;
        let mut out = Vec::new();
        for (i, (method, params)) in calls.iter().enumerate() {
            let line = json!({"jsonrpc": "2.0", "id": first + i as u64, "method": method, "params": params});
            out.extend_from_slice(line.to_string().as_bytes());
            out.push(b'\n');
        }
        conn.next_id += calls.len() as u64;
        let io = async {
            conn.io.get_mut().write_all(&out).await?;
            conn.io.get_mut().flush().await?;
            let mut got: HashMap<u64, Result<Value>> = HashMap::new();
            let mut line = Vec::new();
            while got.len() < calls.len() {
                line.clear();
                let n = (&mut conn.io)
                    .take(MAX_LINE as u64)
                    .read_until(b'\n', &mut line)
                    .await?;
                if n == 0 || line.last() != Some(&b'\n') {
                    return Err(std::io::Error::other("the server closed the connection"));
                }
                let Ok(msg) = serde_json::from_slice::<Value>(&line) else {
                    return Err(std::io::Error::other("an answer that is not JSON"));
                };
                // A notice the server sends by itself has no id: not an answer.
                let Some(id) = msg.get("id").and_then(Value::as_u64) else {
                    continue;
                };
                if id < first || id >= first + calls.len() as u64 {
                    continue;
                }
                let answer = match msg.get("error") {
                    Some(e) if !e.is_null() => Err(self.refused(e)),
                    _ => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                };
                got.insert(id, answer);
            }
            Ok((0..calls.len() as u64)
                .map(|i| got.remove(&(first + i)).expect("every id was read"))
                .collect())
        };
        match tokio::time::timeout(ANSWER_TIMEOUT, io).await {
            Ok(Ok(answers)) => Ok(answers),
            Ok(Err(e)) => Err(self.down(e.to_string())),
            Err(_) => Err(self.down("no answer in time")),
        }
    }

    /// The server's own refusal of one request, in its words (shortened).
    fn refused(&self, e: &Value) -> ProviderError {
        let words = e
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| e.to_string());
        let words: String = words.chars().take(160).collect();
        ProviderError::NotHeld {
            source_name: self.name.clone(),
            detail: words,
        }
    }

    /// Ask on the kept connection; a connection that fails is closed and counted, and a server
    /// that failed [`GIVE_UP_AFTER`] times in a row is not asked again.
    async fn ask(&self, calls: &[(&str, Value)]) -> Result<Vec<Result<Value>>> {
        let mut st = self.state.lock().await;
        if st.failures >= GIVE_UP_AFTER {
            return Err(self.down("left alone after repeated failures"));
        }
        if st.slow >= SLOW_GROUPS {
            return Err(self.down("left alone: it answers slowly"));
        }
        let mut conn = match st.conn.take() {
            Some(c) => c,
            None => match self.connect().await {
                Ok(c) => c,
                Err(e) => {
                    st.failures += 1;
                    let gone = st.failures >= GIVE_UP_AFTER;
                    self.count(|a| {
                        a.failed += 1;
                        a.left_alone |= gone;
                    });
                    return Err(e);
                }
            },
        };
        let began = std::time::Instant::now();
        match self.exchange(&mut conn, calls).await {
            Ok(answers) => {
                let took = began.elapsed();
                st.failures = 0;
                st.slow = if took > SLOW * calls.len() as u32 {
                    st.slow + 1
                } else {
                    0
                };
                let gone = st.slow >= SLOW_GROUPS;
                st.conn = Some(conn);
                drop(st);
                self.count(|a| {
                    a.answered += calls.len() as u64;
                    a.millis += took.as_millis() as u64;
                    a.left_alone |= gone;
                });
                tokio::time::sleep(REST).await;
                Ok(answers)
            }
            Err(e) => {
                st.failures += 1;
                let gone = st.failures >= GIVE_UP_AFTER;
                self.count(|a| {
                    a.failed += 1;
                    a.left_alone |= gone;
                });
                Err(e)
            }
        }
    }

    async fn one(&self, method: &str, params: Value) -> Result<Value> {
        self.ask(&[(method, params)])
            .await?
            .pop()
            .unwrap_or_else(|| Err(self.bad("no answer")))
    }

    fn bytes_of(&self, what: &str, v: &Value) -> Result<Vec<u8>> {
        let s = v
            .as_str()
            .ok_or_else(|| self.bad(format!("{what}: not text")))?;
        hex::decode(s).map_err(|e| self.bad(format!("{what}: not hex: {e}")))
    }
}

#[async_trait]
impl ProofSource for ElectrumProofs {
    fn name(&self) -> &str {
        &self.name
    }

    async fn tip_height(&self) -> Result<u64> {
        self.unsupported("the tip")
    }

    async fn raw_tx(&self, txid: &str) -> Result<Vec<u8>> {
        let v = self
            .one("blockchain.transaction.get", json!([txid]))
            .await?;
        self.bytes_of("transaction", &v)
    }

    async fn raw_many(&self, txids: &[&str]) -> Vec<Result<Vec<u8>>> {
        let mut out = Vec::with_capacity(txids.len());
        for group in txids.chunks(AT_ONCE) {
            let calls: Vec<(&str, Value)> = group
                .iter()
                .map(|t| ("blockchain.transaction.get", json!([t])))
                .collect();
            match self.ask(&calls).await {
                Ok(answers) => out.extend(
                    answers
                        .into_iter()
                        .map(|a| a.and_then(|v| self.bytes_of("transaction", &v))),
                ),
                Err(e) => out.extend(group.iter().map(|_| Err(self.down(e.to_string())))),
            }
        }
        out
    }

    async fn merkle_proof(&self, _txid: &str) -> Result<MerkleProof> {
        self.unsupported("a Merkle proof without the block's height")
    }

    async fn merkle_proof_at(&self, txid: &str, height: u64) -> Result<MerkleProof> {
        let v = self
            .one("blockchain.transaction.get_merkle", json!([txid, height]))
            .await?;
        serde_json::from_value(v).map_err(|e| self.bad(format!("Merkle proof: {e}")))
    }

    async fn block_hash_at(&self, _height: u64) -> Result<String> {
        self.unsupported("the block at a height")
    }

    async fn block_header(&self, _hash: &str) -> Result<Vec<u8>> {
        self.unsupported("a header by its hash")
    }

    async fn block_header_at(&self, _hash: &str, height: u64) -> Result<Vec<u8>> {
        let v = self.one("blockchain.block.header", json!([height])).await?;
        // Asked with a checkpoint some servers answer with an object; asked without, with text.
        let text = v.get("header").unwrap_or(&v);
        self.bytes_of("header", text)
    }

    async fn tx_block(&self, _txid: &str) -> Result<Option<(u64, String)>> {
        self.unsupported("where a transaction is now")
    }

    async fn outspends(&self, _txid: &str) -> Result<Vec<Spend>> {
        self.unsupported("where outputs went")
    }

    async fn address_counts(&self, _address: &str) -> Result<Counts> {
        self.unsupported("address counts")
    }
}

/// A TLS setup that takes any certificate the server shows (see the module's first lines for
/// why that is sound here) and still checks the handshake's signatures with it.
fn any_certificate() -> Arc<rustls::ClientConfig> {
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{DigitallySignedStruct, SignatureScheme};

    #[derive(Debug)]
    struct Any(Arc<CryptoProvider>);

    impl ServerCertVerifier for Any {
        fn verify_server_cert(
            &self,
            _end_entity: &CertificateDer<'_>,
            _intermediates: &[CertificateDer<'_>],
            _server_name: &ServerName<'_>,
            _ocsp: &[u8],
            _now: UnixTime,
        ) -> std::result::Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
            verify_tls12_signature(
                message,
                cert,
                dss,
                &self.0.signature_verification_algorithms,
            )
        }

        fn verify_tls13_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
            verify_tls13_signature(
                message,
                cert,
                dss,
                &self.0.signature_verification_algorithms,
            )
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            self.0.signature_verification_algorithms.supported_schemes()
        }
    }

    let provider = CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(rustls::crypto::aws_lc_rs::default_provider()));
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .expect("the provider's own protocol versions")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Any(provider)))
        .with_no_client_auth();
    Arc::new(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// A server on this computer that answers each request with what `answer` gives for its
    /// method and parameters; `None` closes the connection.
    async fn server(
        answer: impl Fn(&str, &Value) -> Option<Value> + Send + Sync + 'static,
    ) -> (u16, Arc<std::sync::atomic::AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = connections.clone();
        let answer = Arc::new(answer);
        tokio::spawn(async move {
            loop {
                let Ok((sock, _)) = listener.accept().await else {
                    return;
                };
                seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let answer = answer.clone();
                tokio::spawn(async move {
                    let mut io = BufReader::new(sock);
                    let mut line = String::new();
                    loop {
                        line.clear();
                        if io.read_line(&mut line).await.unwrap_or(0) == 0 {
                            return;
                        }
                        let msg: Value = serde_json::from_str(&line).unwrap();
                        let method = msg["method"].as_str().unwrap();
                        let reply = if method == "server.version" {
                            json!({"id": msg["id"], "result": ["test", "1.4"]})
                        } else {
                            match answer(method, &msg["params"]) {
                                Some(v) if v.get("error").is_some() => {
                                    json!({"id": msg["id"], "error": v["error"]})
                                }
                                Some(v) => json!({"id": msg["id"], "result": v}),
                                None => return,
                            }
                        };
                        // A notice in between, as a server may send: it is passed over.
                        let notice =
                            json!({"method": "blockchain.headers.subscribe", "params": []});
                        let text = format!("{notice}\n{reply}\n");
                        if io.get_mut().write_all(text.as_bytes()).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        (port, connections)
    }

    #[tokio::test]
    async fn a_transaction_a_proof_and_a_header_are_read_on_one_connection() {
        let (port, connections) = server(|method, params| match method {
            "blockchain.transaction.get" => {
                Some(json!(format!("ab{}", params[0].as_str().unwrap())))
            }
            "blockchain.transaction.get_merkle" => Some(json!({
                "block_height": params[1], "merkle": ["11", "22"], "pos": 5
            })),
            "blockchain.block.header" => Some(json!("00ff")),
            _ => None,
        })
        .await;
        let s = ElectrumProofs::plain("127.0.0.1", port);
        assert_eq!(s.raw_tx("cd").await.unwrap(), vec![0xab, 0xcd]);
        let p = s.merkle_proof_at("cd", 170).await.unwrap();
        assert_eq!((p.block_height, p.pos, p.merkle.len()), (170, 5, 2));
        assert_eq!(
            s.block_header_at("any", 170).await.unwrap(),
            vec![0x00, 0xff]
        );
        assert_eq!(connections.load(std::sync::atomic::Ordering::SeqCst), 1);
        // What two sources must agree on is never asked of it.
        assert!(matches!(
            s.outspends("cd").await,
            Err(ProviderError::Unsupported(_))
        ));
        assert!(matches!(
            s.address_counts("a").await,
            Err(ProviderError::Unsupported(_))
        ));
    }

    #[tokio::test]
    async fn many_transactions_come_back_in_the_order_asked_each_with_its_own_answer() {
        let (port, _) = server(|_, params| {
            let id = params[0].as_str().unwrap();
            Some(if id == "03" {
                json!({"error": {"code": 2, "message": "no such transaction"}})
            } else {
                json!(id)
            })
        })
        .await;
        let s = ElectrumProofs::plain("127.0.0.1", port);
        let ids: Vec<String> = (0..25).map(|i| format!("{i:02x}")).collect();
        let asked: Vec<&str> = ids.iter().map(String::as_str).collect();
        let got = s.raw_many(&asked).await;
        assert_eq!(got.len(), 25);
        for (i, g) in got.iter().enumerate() {
            if i == 3 {
                assert!(matches!(g, Err(ProviderError::NotHeld { .. })), "{g:?}");
            } else {
                assert_eq!(g.as_ref().unwrap(), &vec![i as u8]);
            }
        }
    }

    #[tokio::test]
    async fn a_server_that_keeps_failing_is_left_alone() {
        let (port, connections) = server(|_, _| None).await;
        let s = ElectrumProofs::plain("127.0.0.1", port);
        for _ in 0..GIVE_UP_AFTER + 2 {
            assert!(s.raw_tx("ab").await.is_err());
        }
        // Each failure closed its connection; after the last one counted, none is opened.
        assert_eq!(
            connections.load(std::sync::atomic::Ordering::SeqCst),
            GIVE_UP_AFTER as usize
        );
    }

    #[tokio::test]
    async fn an_answer_that_is_not_hex_is_a_bad_answer_not_a_transaction() {
        let (port, _) = server(|_, _| Some(json!("not hex"))).await;
        let s = ElectrumProofs::plain("127.0.0.1", port);
        assert!(matches!(
            s.raw_tx("ab").await,
            Err(ProviderError::BadResponse { .. })
        ));
    }
}

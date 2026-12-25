//! Blockstream's Explorer API with the user's own free key (docs/LEGAL_REVIEW.md, finding 7):
//! keyless blockstream.info is "rate-limited for prototyping and light use", so the long
//! accuracy gate can read through the keyed endpoint instead. The key is an OAuth client (id and
//! secret, from Blockstream's "Manage Keys" page); each request carries a short-lived access
//! token fetched with it (`client_credentials`, help.blockstream.com, "Make a REST API request
//! with your API keys"). Optional: without the two variables, the keyless host is used as before.

use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::http::{HttpClient, Transport};
use crate::{ProviderError, Result};

/// The keyed REST endpoint (Esplora paths after it, as on blockstream.info/api).
pub const BLOCKSTREAM_ENTERPRISE_BASE: &str = "https://enterprise.blockstream.info/api";
/// Where an access token is asked for.
pub const BLOCKSTREAM_TOKEN_URL: &str =
    "https://login.blockstream.com/realms/blockstream-public/protocol/openid-connect/token";
/// The environment variables that hold the key; both or neither.
pub const BLOCKSTREAM_ID_VAR: &str = "CT_BLOCKSTREAM_CLIENT_ID";
pub const BLOCKSTREAM_SECRET_VAR: &str = "CT_BLOCKSTREAM_CLIENT_SECRET";
/// A token is renewed this long before it expires.
const RENEW_BEFORE: Duration = Duration::from_secs(30);

/// The key, read from the environment; `None` when either variable is unset or empty.
pub fn blockstream_key_from_env() -> Option<(String, String)> {
    let get = |v| {
        std::env::var(v)
            .ok()
            .filter(|s: &String| !s.trim().is_empty())
    };
    Some((
        get(BLOCKSTREAM_ID_VAR)?.trim().to_string(),
        get(BLOCKSTREAM_SECRET_VAR)?.trim().to_string(),
    ))
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    expires_in: u64,
}

/// A [`Transport`] that sends every GET with a current access token. The secret and the token
/// are never part of a URL, an error or a log.
pub struct BlockstreamKeyed {
    http: HttpClient,
    client_id: String,
    client_secret: String,
    token: Mutex<Option<(String, Instant)>>,
}

impl BlockstreamKeyed {
    pub fn new(http: HttpClient, client_id: String, client_secret: String) -> Self {
        BlockstreamKeyed {
            http,
            client_id,
            client_secret,
            token: Mutex::new(None),
        }
    }

    async fn token(&self, source_name: &str) -> Result<String> {
        let mut held = self.token.lock().await;
        if let Some((t, until)) = held.as_ref()
            && Instant::now() < *until
        {
            return Ok(t.clone());
        }
        let body = self
            .http
            .post_form_text(
                source_name,
                BLOCKSTREAM_TOKEN_URL,
                &[
                    ("client_id", &self.client_id),
                    ("client_secret", &self.client_secret),
                    ("grant_type", "client_credentials"),
                    ("scope", "openid"),
                ],
            )
            .await?;
        let a: TokenAnswer =
            serde_json::from_str(&body).map_err(|_| ProviderError::Unavailable {
                source_name: source_name.to_string(),
                detail: "the token answer has no access_token".into(),
            })?;
        let life = Duration::from_secs(a.expires_in).saturating_sub(RENEW_BEFORE);
        *held = Some((a.access_token.clone(), Instant::now() + life));
        Ok(a.access_token)
    }
}

#[async_trait]
impl Transport for BlockstreamKeyed {
    async fn get_text(&self, source_name: &str, url: &str) -> Result<String> {
        let token = self.token(source_name).await?;
        self.http.get_text_bearer(source_name, url, &token).await
    }

    async fn get_bytes(&self, source_name: &str, url: &str) -> Result<Vec<u8>> {
        let token = self.token(source_name).await?;
        self.http.get_bytes_bearer(source_name, url, &token).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_answer_is_read() {
        let a: TokenAnswer = serde_json::from_str(
            r#"{"access_token":"t","expires_in":300,"refresh_expires_in":0,"token_type":"Bearer","scope":"openid"}"#,
        )
        .unwrap();
        assert_eq!((a.access_token.as_str(), a.expires_in), ("t", 300));
    }
}

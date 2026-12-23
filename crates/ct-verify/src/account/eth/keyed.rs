//! A node whose request address ends with the user's key (Infura takes it no other way): the one
//! place that knows the key. The rest of the checker can neither read it nor be told it.

use std::sync::Arc;

use ct_providers::{Result, Transport};

/// What stands where the key was.
const HIDDEN: &str = "<key>";

/// A JSON-RPC node at `base` + key. Whatever comes back, an answer or any error, has the key
/// taken out before it is returned, so no message made from it can carry the key.
pub(super) struct KeyedNode {
    base: String,
    key: String,
}

impl KeyedNode {
    pub(super) fn new(base: impl Into<String>, key: impl Into<String>) -> Self {
        KeyedNode {
            base: base.into(),
            key: key.into(),
        }
    }

    /// POSTs `body` to the node.
    pub(super) async fn post(
        &self,
        transport: &Arc<dyn Transport>,
        source_name: &str,
        body: &str,
    ) -> Result<String> {
        let url = format!("{}{}", self.base, self.key);
        match transport.post_json_text(source_name, &url, body).await {
            Ok(text) => Ok(self.hide(text)),
            Err(e) => Err(e.map_text(|text| self.hide(text))),
        }
    }

    fn hide(&self, text: String) -> String {
        if self.key.is_empty() || !text.contains(&self.key) {
            return text;
        }
        text.replace(&self.key, HIDDEN)
    }
}

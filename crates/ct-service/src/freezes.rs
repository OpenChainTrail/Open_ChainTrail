//! Issuer freeze lists on the address page (ADR-0051): read live from the official token
//! contracts by the chain's reader, then checked by a second source with the verifier's own
//! code. Never cached, never put into a trace.

use ct_core::{Address, Asset, Chain, FreezeList, FreezeState};
use ct_providers::{AccountProvider, HttpClient, ProviderError};
use ct_verify::account::eth::EthRpc;
use ct_verify::account::freeze::{
    TRON_PUBLICNODE, TRON_PUBLICNODE_HOST, eth_listed, eth_listing, tron_listed,
};

use crate::views::{AssetView, FreezeListingView, FreezeView};
use crate::{AppService, now_secs};

/// What the second source said.
enum Second {
    /// It gave the same answer (and, for a listing, confirmed it; `None`: not asked or could
    /// not be asked, e.g. no archive).
    Agrees(Option<bool>),
    Disagrees,
}

impl AppService {
    /// The freeze lists of the official tokens on the address's chain. `Ok(None)`: the chain
    /// keeps none, or its reader cannot read them.
    pub(crate) async fn freeze_views(
        &self,
        p: &dyn AccountProvider,
        address: &Address,
    ) -> (Option<Vec<FreezeView>>, Option<String>) {
        let lists = Asset::freeze_lists(address.chain());
        if lists.is_empty() {
            return (None, None);
        }
        // Each list is read on its own, all at once: a long search for when an address was
        // listed does not hold up the other list.
        let read = lists.iter().map(|list| async move {
            let state = p.freeze_state(list, address).await?;
            let read_at = now_secs();
            let second = self.second_freeze_read(list, address, &state).await;
            Ok::<_, ProviderError>(view(list, &state, read_at, p.name(), second))
        });
        let mut out = Vec::new();
        for (list, one) in lists.iter().zip(futures_util::future::join_all(read).await) {
            match one {
                Ok(v) => out.push(v),
                Err(ProviderError::Unsupported(_)) => return (None, None),
                Err(e) => {
                    return (
                        None,
                        Some(format!(
                            "{}'s {} freeze list could not be read: {e}",
                            list.issuer, list.asset.symbol
                        )),
                    );
                }
            }
        }
        (Some(out), None)
    }

    /// The second source for `list` on its chain: `Ok((name, answer))`, `Err(reason)` when
    /// there is none or it failed.
    async fn second_freeze_read(
        &self,
        list: &FreezeList,
        holder: &Address,
        state: &FreezeState,
    ) -> Result<(String, Second), String> {
        let http = self.http().map_err(|e| e.to_string())?;
        let token = list
            .asset
            .contract
            .as_ref()
            .map(|c| c.as_str().to_string())
            .unwrap_or_default();
        let chain = list.asset.chain;
        if chain == Chain::Tron {
            let listed = tron_listed(
                &http,
                TRON_PUBLICNODE_HOST,
                TRON_PUBLICNODE,
                &token,
                holder.as_str(),
            )
            .await
            .map_err(|e| format!("{TRON_PUBLICNODE_HOST}: {e}"))?;
            let s = if listed == state.listed {
                Second::Agrees(None)
            } else {
                Second::Disagrees
            };
            return Ok((TRON_PUBLICNODE_HOST.to_string(), s));
        }
        let rpc = self.second_evm(chain, http)?;
        let block = state.block.ok_or("no block to check at")?;
        let listed = eth_listed(&rpc, &token, holder.as_str(), block)
            .await
            .map_err(|e| format!("{}: {e}", rpc.name()))?;
        if listed != state.listed {
            return Ok((rpc.name().to_string(), Second::Disagrees));
        }
        let listing = match &state.listing {
            Some(l) => match &l.tx_hash {
                Some(tx) => eth_listing(&rpc, &token, holder.as_str(), l.block, tx)
                    .await
                    .ok(),
                None => None,
            },
            None => None,
        };
        Ok((rpc.name().to_string(), Second::Agrees(listing)))
    }

    /// Infura's node for the chain with the user's key; on Ethereum without one, the free
    /// public node (current state only).
    fn second_evm(&self, chain: Chain, http: HttpClient) -> Result<EthRpc, String> {
        let key = self.settings.load().infura_key.clone();
        match (key, chain) {
            (Some(k), _) => EthRpc::infura_on(chain, k, http)
                .ok_or_else(|| format!("no Infura node for {}", chain.display_name())),
            (None, Chain::Ethereum) => Ok(EthRpc::publicnode(http)),
            (None, _) => Err("a second source needs your free Infura key (Settings)".into()),
        }
    }
}

fn view(
    list: &FreezeList,
    s: &FreezeState,
    read_at: u64,
    source: &str,
    second: Result<(String, Second), String>,
) -> FreezeView {
    let (check, checked_by, check_note, listing_checked) = match second {
        Ok((by, Second::Agrees(l))) => ("agrees", Some(by), None, l),
        Ok((by, Second::Disagrees)) => ("disagrees", Some(by), None, None),
        Err(why) => ("not_checked", None, Some(why), None),
    };
    FreezeView {
        asset: AssetView::from(&list.asset),
        issuer: list.issuer.to_string(),
        listed: s.listed,
        block: s.block,
        read_at,
        source: source.to_string(),
        listing: s.listing.as_ref().map(|l| FreezeListingView {
            block: l.block,
            time: l.time,
            tx_hash: l.tx_hash.clone(),
        }),
        check: check.to_string(),
        checked_by,
        check_note: check_note.map(|n| ct_providers::redact_ids(&n)),
        listing_checked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_says_what_the_second_source_said() {
        let list = &Asset::freeze_lists(Chain::Ethereum)[0];
        let s = FreezeState {
            listed: true,
            block: Some(10),
            listing: Some(ct_core::FreezeListing {
                block: 5,
                time: Some(1),
                tx_hash: Some("0xab".into()),
            }),
        };
        let v = view(
            list,
            &s,
            7,
            "reader",
            Ok(("infura".into(), Second::Agrees(Some(true)))),
        );
        assert_eq!(
            (v.check.as_str(), v.listing_checked),
            ("agrees", Some(true))
        );
        assert_eq!(
            (v.issuer.as_str(), v.asset.symbol.as_str()),
            ("Tether", "USDT")
        );
        // A listing the second source does not confirm is passed on as that, not as unasked.
        let v = view(
            list,
            &s,
            7,
            "reader",
            Ok(("infura".into(), Second::Agrees(Some(false)))),
        );
        assert_eq!(
            (v.check.as_str(), v.listing_checked),
            ("agrees", Some(false))
        );
        let v = view(
            list,
            &s,
            7,
            "reader",
            Ok(("infura".into(), Second::Disagrees)),
        );
        assert_eq!(v.check, "disagrees");
        let v = view(list, &s, 7, "reader", Err("no key".into()));
        assert_eq!(
            (v.check.as_str(), v.check_note.as_deref()),
            ("not_checked", Some("no key"))
        );
    }
}

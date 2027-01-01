//! The label commands: looking one up, the packs in use and the user's own.

use ct_core::{Address, Chain};
use ct_labels::{BUILT_IN, FROM_LABEL_FILE, LabelRecord};
use ct_providers::account::normalize_tx_hash;
use ct_providers::bitcoin::normalize_txid;

use crate::error::{Result, ServiceError};
use crate::labels::Labels;
use crate::requests::address_on;
use crate::views::*;
use crate::{AppService, date, off_the_async_workers};
use crate::{labels, withdrawal};

impl AppService {
    pub fn label_lookup(&self, req: LabelLookupRequest) -> Result<Vec<LabelView>> {
        // Labels are kept per chain: the same hex address on Base is not Ethereum's party.
        let address = address_on(req.chain, &req.address)?;
        Ok(self
            .labels()
            .all(&address)
            .into_iter()
            .map(|r| label_view(&r))
            .collect())
    }

    pub fn label_packs(&self) -> Vec<PackView> {
        self.labels()
            .packs()
            .iter()
            .map(|p| PackView {
                id: p.meta.id.clone(),
                title: p.meta.title.clone(),
                source: p.meta.source.clone(),
                licence: p.meta.licence.clone(),
                as_of: p.meta.as_of.clone(),
                labels: p.labels,
                codes: p.codes,
                keys: p.keys,
                lenders: p.lenders,
                changes: p.changes,
                origin: p.origin.clone(),
                category: p.meta.category,
                confidence: p.meta.confidence,
                digest: p.digest.clone(),
            })
            .collect()
    }

    /// The label data in use, as a trace records it.
    pub(crate) fn label_data(&self, labels: &Labels) -> LabelDataView {
        let user = self.user_labels_dir();
        LabelDataView {
            digest: labels.digest(),
            labelled_addresses: labels.len(),
            packs: labels
                .packs()
                .iter()
                .map(|p| {
                    let path = std::path::Path::new(&p.origin);
                    PackRef {
                        id: p.meta.id.clone(),
                        title: p.meta.title.clone(),
                        as_of: p.meta.as_of.clone(),
                        labels: p.labels,
                        origin: if p.origin == BUILT_IN || p.origin == FROM_LABEL_FILE {
                            &p.origin
                        } else if user.as_deref().is_some_and(|u| path.starts_with(u)) {
                            "user"
                        } else {
                            "extra"
                        }
                        .to_string(),
                        // Built-in packs and a label file's name their file in data/labels,
                        // so their digest can be checked against the published file.
                        file: p.file.clone(),
                        digest: p.digest.clone(),
                    }
                })
                .collect(),
            label_file: labels.file.clone(),
        }
    }

    /// Add a label to the user's own pack and reload.
    pub fn label_add(&self, req: AddLabelRequest) -> Result<Vec<LabelView>> {
        let address = address_on(req.chain, &req.address)?;
        let dir = self
            .user_labels_dir()
            .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
        labels::add_user_label(
            &dir,
            &address,
            &req.entity,
            req.category,
            req.confidence,
            req.note,
            req.source,
        )?;
        self.reload_labels()?;
        self.label_lookup(LabelLookupRequest {
            address: address.to_string(),
            chain: Some(address.chain()),
        })
    }

    /// Remove one of the user's own labels (their pack only; built-in labels never change)
    /// and reload. Returns the address's labels as they are now.
    pub fn label_remove(&self, req: RemoveLabelRequest) -> Result<Vec<LabelView>> {
        let address = address_on(req.chain, &req.address)?;
        let dir = self
            .user_labels_dir()
            .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
        labels::remove_user_label(&dir, &address, &req.entity)?;
        self.reload_labels()?;
        self.label_lookup(LabelLookupRequest {
            address: address.to_string(),
            chain: Some(address.chain()),
        })
    }

    /// "My own exchange withdrawal" (ADR-0050): read the transaction, find the wallet that paid
    /// the user's address and, with `save`, label it as the exchange in the user's own pack.
    pub async fn label_from_withdrawal(
        &self,
        req: WithdrawalSeedRequest,
    ) -> Result<WithdrawalSeedView> {
        let exchange = req.exchange.trim().to_string();
        if exchange.is_empty() {
            return Err(ServiceError::invalid("name the exchange you withdrew from"));
        }
        let to = Address::parse(req.chain, &req.to)?;
        let (hash, time, payers) = if req.chain == Chain::Bitcoin {
            let txid = normalize_txid(&req.hash)?;
            let tx = self.provider.tx(&txid).await?;
            let payers = withdrawal::bitcoin_payers(&tx, &to)?;
            (txid, tx.block.as_ref().map(|b| b.time), payers)
        } else {
            let hash = normalize_tx_hash(req.chain, &req.hash)?;
            let tx = self.account_provider(req.chain)?.tx(&hash).await?;
            let payers = withdrawal::account_payers(&tx, &to)?;
            (hash, tx.block.as_ref().map(|b| b.time), payers)
        };
        let day = time.map(|t| date(t).chars().take(10).collect::<String>());
        let labels = self.labels();
        let mut wallets: Vec<SeedWalletView> = payers
            .iter()
            .map(|a| {
                let have: Vec<LabelView> =
                    labels.all(a).into_iter().map(|r| label_view(&r)).collect();
                let status = withdrawal::status(have.iter().map(|l| l.entity.as_str()), &exchange);
                SeedWalletView {
                    address: a.to_string(),
                    status: status.to_string(),
                    labels: have,
                    note: withdrawal::seed_note(
                        &exchange,
                        &hash,
                        &to,
                        day.as_deref(),
                        req.chain == Chain::Bitcoin,
                    ),
                }
            })
            .collect();
        let mut saved = 0;
        if req.save {
            let dir = self
                .user_labels_dir()
                .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
            // Writing the labels waits for their lock and reloads every pack: not on a
            // worker the other requests need (as `label_add` runs, audit ST-9).
            saved = off_the_async_workers(|| -> Result<usize> {
                let mut saved = 0;
                for (w, a) in wallets.iter_mut().zip(&payers) {
                    if w.status == "new" {
                        labels::add_user_label(
                            &dir,
                            a,
                            &exchange,
                            ct_core::EntityCategory::Exchange,
                            ct_core::Confidence::Medium,
                            Some(w.note.clone()),
                            Some(hash.clone()),
                        )?;
                        saved += 1;
                    }
                }
                if saved > 0 {
                    self.reload_labels()?;
                    let labels = self.labels();
                    for (w, a) in wallets.iter_mut().zip(&payers) {
                        w.labels = labels.all(a).into_iter().map(|r| label_view(&r)).collect();
                    }
                }
                Ok(saved)
            })?;
        }
        Ok(WithdrawalSeedView {
            chain: req.chain,
            hash,
            day,
            exchange,
            to: to.to_string(),
            wallets,
            saved,
        })
    }

    /// Download the latest OFAC list into the user labels folder and reload.
    pub async fn update_ofac(&self) -> Result<OfacUpdateView> {
        let dir = self
            .user_labels_dir()
            .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
        let xml = labels::download_ofac().await?;
        let path = dir.join("ofac-sdn.toml");
        // Parsing the list, writing it under the labels' lock and reloading every pack: not
        // on a worker the other requests need (audit ST-9).
        let (pack, stats) = off_the_async_workers(|| -> Result<_> {
            let written = labels::write_ofac_pack(&xml, &path)?;
            self.reload_labels()?;
            Ok(written)
        })?;
        Ok(OfacUpdateView {
            as_of: pack.pack.as_of,
            addresses: stats.addresses,
            entries: stats.entries,
            unsupported: stats.unsupported,
            reassigned: stats.reassigned,
            invalid: stats.invalid,
            path: crate::home_path(&path),
        })
    }
}

pub(crate) fn label_view(r: &LabelRecord) -> LabelView {
    LabelView {
        entity: r.shown().to_string(),
        category: r.category,
        category_name: r.category.as_str().to_string(),
        confidence: r.confidence,
        pack: r.pack_id.clone(),
        source: r.source.clone(),
        as_of: r.as_of.clone(),
        note: r.note.clone(),
        basis: r.basis,
        role: r.role.clone(),
        listed_from: r.listed_from.clone(),
        listed_to: r.listed_to.clone(),
        caution: r.caution.clone(),
        named_by: r.named_by.clone(),
        links: ct_labels::links_of(&r.entity)
            .map(CompanyLinkView::from)
            .collect(),
    }
}

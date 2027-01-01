//! Address labels: who owns an address, according to whom.
//!
//! Labels come in *packs*: TOML files with the pack's source, publisher, licence and date,
//! and groups of addresses per entity (`docs/DATA_SOURCES.md`). Built-in packs live in
//! `data/labels/` and are compiled into the binary, their address sets into one data file
//! installed beside it (ADR-0092); users can add their own packs in a folder. Every label becomes an `Attribution` claim with its source, never a fact.

mod builtin;
#[cfg(test)]
mod changes_tests;
#[cfg(test)]
mod codes_tests;
mod compact;
mod error;
mod index;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod kinds_tests;
#[cfg(test)]
mod lenders_tests;
mod links;
pub mod ofac;
pub mod pack;
mod paid_by;
mod sets_file;
mod update;

pub use builtin::{builtin_packs, builtin_sets};
pub use error::LabelError;
pub use index::{
    BUILT_IN, FROM_LABEL_FILE, FeeLender, LabelIndex, LabelRecord, PackSummary, sha3_hex,
};
pub use links::{CompanyLink, CompanyLinkKind, company_links, links_of};
pub use pack::{
    AddressSet, Basis, CodeRow, Group, KeyRow, LenderRow, PackFile, PackMeta, SET_RECORD,
};
pub use paid_by::only_deposit_addresses_pay;
pub use sets_file::{set_sets_folder, sets_file_name, sets_file_path, sets_file_sha256};
pub use update::{PassedOver, UpdatePack};

/// Pack id used for labels the user adds themselves.
pub const USER_PACK_ID: &str = "user";

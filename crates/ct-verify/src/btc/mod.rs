//! Bitcoin: facts proved from raw transactions, Merkle proofs and block headers.

mod check;
pub mod electrum;
pub mod header;
mod plan;
pub mod raw;
pub mod script;
pub mod source;

pub use check::{
    TIP_MARGIN_BLOCKS, verify_recording, verify_recording_proved_by, verify_recording_stoppable,
    verify_recording_with,
};
pub use electrum::{Asked, ElectrumProofs};
pub use plan::work;
pub use source::{EsploraProofs, ProofSource};

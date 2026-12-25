//! Bitcoin: facts proved from raw transactions, Merkle proofs and block headers.

mod check;
pub mod header;
mod keys;
mod plan;
pub mod raw;
pub mod script;
mod share;
pub mod signatures;
pub mod source;

pub use check::{
    TIP_MARGIN_BLOCKS, verify_recording, verify_recording_stoppable, verify_recording_with,
};
pub use plan::work;
pub use source::{EsploraProofs, ProofSource};

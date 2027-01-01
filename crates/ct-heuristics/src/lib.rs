//! Heuristics: pure functions that turn on-chain facts into scored inferences.
//!
//! Every heuristic returns its confidence and human-readable evidence, and never claims
//! certainty (`docs/TRACING.md`, ADR-0005). Weights are initial values to be calibrated
//! against labelled data; change them only together with the tests and the docs.

pub mod account;
pub mod bridgers;
pub mod btc;
pub mod fee_payer;
pub mod listed_swap;
pub mod lookalike;
pub mod one_key;
pub mod own_address;
pub mod own_wallet;
pub mod payout_match;
pub mod pays_into;
pub mod relay;
pub mod whose;

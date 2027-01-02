//! The tracing engine (`docs/TRACING.md`).
//!
//! Follows funds forwards (where did they go?) or backwards (where did they come from?),
//! allocates value pro-rata through each transaction, and stops at endpoints: services,
//! mixers, unspent funds, newly mined coins, or configured limits. The result is a list of
//! leads plus the flows behind them.

pub mod account;
pub mod btc;
pub mod graph;
pub mod labels;
pub mod report;
pub mod rules;
pub mod same_key;
pub mod sums;
pub mod testing;
#[cfg(test)]
mod thresholds;

pub use btc::{Seed, trace_bitcoin};
pub use graph::{GraphEdge, GraphNode, GraphView, NodeKind};
pub use labels::{LabelLookup, MemoryLabels, NoLabels};
pub use report::{
    CheckStep, Direction, Flow, FlowRole, LabelSeen, Lead, LeadKind, MAX_HOPS_BACKWARD,
    MAX_HOPS_FORWARD, MAX_TXS_BACKWARD, MAX_TXS_FORWARD, Progress, Reading, SMALL_BRANCHES_LISTED,
    SeedOutput, SmallBranch, StillToRead, StopReason, TXS_PER_FURTHER_START, TraceConfig,
    TraceReport, TraceStats, Waiting, WalletsDone,
};

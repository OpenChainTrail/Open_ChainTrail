//! Tracing on account chains (Ethereum, Tron): ADR-0012.

pub mod allocate;
pub mod arrival;
pub mod bridge;
mod deposit_code;
pub mod engine;
pub mod graph;
mod passed_on;
pub mod report;
mod swap_split;
pub mod testing;
mod unlisted;

pub use swap_split::SWAP_DUST_PER_WHOLE;
pub use unlisted::MAX_BALANCE_READS;

pub use allocate::{Allocation, AllocationRule, Event, allocate};
pub use arrival::{ArrivalReader, BridgeArrivals, arrival_chains, read_arrivals};
pub use deposit_code::{DepositCode, deposit_code};
pub use engine::{
    DepositProbe, IN_PART_LIMITS, SELF_TRANSFER_ROOM, deposit_probe, is_mint, trace_account,
};
pub use graph::{AccountGraphEdge, AccountGraphNode, AccountGraphView, AccountNodeLead};
pub use passed_on::{burn_of_payment, read_passed_on};
pub use report::{
    ADDRESSES_PER_FURTHER_START, AccountFlow, AccountFlowRole, AccountLead, AccountSeed,
    AccountSmallBranch, AccountStart, AccountStartTransfer, AccountTraceConfig, AccountTraceReport,
    AccountTraceStats, BridgeExit, BridgeOutcome, PassedOn, ReadInPart, Wrap,
};

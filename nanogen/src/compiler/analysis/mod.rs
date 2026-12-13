pub mod liveness;
pub mod register_allocation;

pub use liveness::{
    analyze_liveness,
    LivenessResult,
    LiveVariableSet,
};

pub use register_allocation::{
    allocate_registers,
    build_interference_graph,
    AllocationResult,
    InterferenceGraph,
};

pub mod live_intervals;
pub mod linear_scan;

pub mod cfg;

pub mod cfg_allocator;

pub mod split_allocator;
pub mod parallel_copy;
pub mod edge_lowering;

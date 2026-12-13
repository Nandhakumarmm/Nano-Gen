pub mod native;
pub mod target;
pub mod x86_64;

pub use target::{Architecture, Target};
pub use x86_64::X86_64Backend;

pub mod allocated;

pub use allocated::{
    AllocatedBackendResult,
    AllocatedX86_64Backend,
};

pub use allocated::build_allocated_executable;

pub mod spill;

pub use spill::{
    build_spill_plan,
    SpillPlan,
    SpillSlot,
};

pub mod linear_scan_backend;
pub mod x86_64_moves;
pub mod edge_assembly;
pub mod branch_retarget;
pub mod ir_branch_patching;
pub mod native_edge_integration;
pub mod native_edge_pipeline;

pub mod block_aware;

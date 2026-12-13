use crate::compiler::analysis::cfg::{
    analyze_cfg_liveness,
    ControlFlowGraph,
};
use crate::compiler::analysis::linear_scan::{
    allocate_linear_scan,
    validate_linear_scan_result,
    LinearScanResult,
};
use crate::compiler::analysis::liveness::analyze_liveness;
use crate::compiler::ir::Instruction;

#[derive(Debug, Clone)]
pub struct CfgAllocationResult {
    pub cfg: ControlFlowGraph,
    pub allocation: LinearScanResult,
}

pub fn allocate_cfg_aware(
    instructions: &[Instruction],
    registers: &[&str],
) -> Result<CfgAllocationResult, String> {
    // Build and analyze the control-flow graph.
    let cfg = analyze_cfg_liveness(instructions)?;

    // Independently compute instruction-level liveness.
    let instruction_liveness = analyze_liveness(instructions)?;

    // Verify that block boundaries agree with instruction-level dataflow.
    for block in &cfg.blocks {
        let expected_in = &instruction_liveness.live_in[block.start];
        let expected_out = &instruction_liveness.live_out[block.end - 1];

        if &block.live_in != expected_in {
            return Err(format!(
                "CFG live_in mismatch at block {}: CFG={:?}, instruction={:?}",
                block.id,
                block.live_in,
                expected_in
            ));
        }

        if &block.live_out != expected_out {
            return Err(format!(
                "CFG live_out mismatch at block {}: CFG={:?}, instruction={:?}",
                block.id,
                block.live_out,
                expected_out
            ));
        }
    }

    // Run linear scan only after CFG consistency is established.
    let allocation = allocate_linear_scan(instructions, registers)?;

    validate_linear_scan_result(&allocation)?;

    Ok(CfgAllocationResult {
        cfg,
        allocation,
    })
}

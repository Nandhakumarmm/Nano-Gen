use std::collections::BTreeMap;

use nanogen::compiler::analysis::edge_lowering::{
    EdgeLoweringResult,
    LoweredEdge,
};
use nanogen::compiler::analysis::parallel_copy::{
    MoveLocation,
    ResolvedMove,
};
use nanogen::compiler::backend::ir_branch_patching::PatchedProgram;
use nanogen::compiler::backend::native_edge_integration::{
    emit_native_edge_integration,
    native_label,
};

fn patched_program() -> PatchedProgram {
    PatchedProgram {
        instructions: vec![],
        block_labels: BTreeMap::from([
            (0, 10),
            (1, 11),
        ]),
        trampoline_labels: BTreeMap::from([
            ((0, 1), 20),
        ]),
    }
}

fn lowering_with_move() -> EdgeLoweringResult {
    EdgeLoweringResult {
        edges: vec![
            LoweredEdge {
                from_block: 0,
                to_block: 1,
                requires_critical_edge_split: false,
                moves: vec![
                    ResolvedMove {
                        from: MoveLocation::Register("r8".into()),
                        to: MoveLocation::Register("r9".into()),
                    },
                ],
            },
        ],
        critical_edges: vec![],
        total_moves: 1,
    }
}

#[test]
fn emits_trampoline_label() {
    let result = emit_native_edge_integration(
        &patched_program(),
        &lowering_with_move(),
        16,
    ).unwrap();

    assert!(result.assembly.contains(".Lnanogen_ir_20:"));
}

#[test]
fn emits_register_move_inside_trampoline() {
    let result = emit_native_edge_integration(
        &patched_program(),
        &lowering_with_move(),
        16,
    ).unwrap();

    assert!(result.assembly.contains("movq"));
    assert!(result.assembly.contains("%r8"));
    assert!(result.assembly.contains("%r9"));
}

#[test]
fn jumps_to_original_destination_block() {
    let result = emit_native_edge_integration(
        &patched_program(),
        &lowering_with_move(),
        16,
    ).unwrap();

    assert!(result.assembly.contains("jmp .Lnanogen_ir_11"));
}

#[test]
fn reports_trampoline_and_move_counts() {
    let result = emit_native_edge_integration(
        &patched_program(),
        &lowering_with_move(),
        16,
    ).unwrap();

    assert_eq!(result.trampoline_count, 1);
    assert_eq!(result.emitted_move_count, 1);
}

#[test]
fn rejects_unaligned_temporary_offset() {
    let result = emit_native_edge_integration(
        &patched_program(),
        &lowering_with_move(),
        7,
    );

    assert!(result.is_err());
}

#[test]
fn rejects_missing_trampoline_mapping() {
    let mut patched = patched_program();
    patched.trampoline_labels.clear();

    let result = emit_native_edge_integration(
        &patched,
        &lowering_with_move(),
        16,
    );

    assert!(result.is_err());
}

#[test]
fn generates_deterministic_native_labels() {
    assert_eq!(native_label(20), ".Lnanogen_ir_20");
    assert_eq!(native_label(11), ".Lnanogen_ir_11");
}

use nanogen::compiler::analysis::edge_lowering::{
    EdgeLoweringResult,
    LoweredEdge,
};
use nanogen::compiler::analysis::parallel_copy::{
    MoveLocation,
    ResolvedMove,
};
use nanogen::compiler::backend::edge_assembly::{
    basic_block_label,
    edge_target_label,
    emit_edge_trampoline,
    emit_edge_trampolines,
    edge_trampoline_label,
};

fn sample_edge() -> LoweredEdge {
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
    }
}

#[test]
fn creates_deterministic_block_labels() {
    assert_eq!(basic_block_label(3), ".Lnanogen_bb_3");
    assert_eq!(
        edge_trampoline_label(2, 5),
        ".Lnanogen_edge_2_5"
    );
}

#[test]
fn edge_with_moves_targets_trampoline() {
    let edge = sample_edge();

    assert_eq!(
        edge_target_label(&edge),
        ".Lnanogen_edge_0_1"
    );
}

#[test]
fn edge_without_moves_targets_basic_block() {
    let mut edge = sample_edge();
    edge.moves.clear();

    assert_eq!(
        edge_target_label(&edge),
        ".Lnanogen_bb_1"
    );
}

#[test]
fn emits_move_and_jump_trampoline() {
    let edge = sample_edge();

    let assembly = emit_edge_trampoline(&edge, 16).unwrap();

    assert_eq!(
        assembly,
        ".Lnanogen_edge_0_1:\n\
         \x20   movq %r8, %r9\n\
         \x20   jmp .Lnanogen_bb_1\n"
    );
}

#[test]
fn empty_move_edge_emits_no_trampoline() {
    let mut edge = sample_edge();
    edge.moves.clear();

    let assembly = emit_edge_trampoline(&edge, 16).unwrap();

    assert!(assembly.is_empty());
}

#[test]
fn emits_multiple_edges_in_order() {
    let first = sample_edge();

    let second = LoweredEdge {
        from_block: 1,
        to_block: 2,
        requires_critical_edge_split: true,
        moves: vec![
            ResolvedMove {
                from: MoveLocation::Register("r10".into()),
                to: MoveLocation::Stack(8),
            },
        ],
    };

    let lowering = EdgeLoweringResult {
        edges: vec![first, second],
        critical_edges: vec![(1, 2)],
        total_moves: 2,
    };

    let assembly = emit_edge_trampolines(&lowering, 16).unwrap();

    let first_position = assembly
        .find(".Lnanogen_edge_0_1:")
        .unwrap();

    let second_position = assembly
        .find(".Lnanogen_edge_1_2:")
        .unwrap();

    assert!(first_position < second_position);
}

#[test]
fn rejects_invalid_temporary_stack_offset() {
    let edge = sample_edge();

    assert!(emit_edge_trampoline(&edge, 7).is_err());
}

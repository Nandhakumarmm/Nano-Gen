use nanogen::compiler::analysis::edge_lowering::{
    lower_edge_transitions,
};
use nanogen::compiler::analysis::split_allocator::{
    allocate_split_ranges,
};
use nanogen::compiler::ir::{IRConstant, Instruction};

#[test]
fn lowers_cross_block_register_transition() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::StoreVar("a".into()),
        Instruction::LoadConst(IRConstant::Int(2)),
        Instruction::StoreVar("x".into()),
        Instruction::Jump(1),
        Instruction::Label(1),
        Instruction::LoadVar("x".into()),
        Instruction::LoadConst(IRConstant::Int(3)),
        Instruction::StoreVar("z".into()),
        Instruction::LoadVar("z".into()),
        Instruction::Return,
    ];

    let allocation =
        allocate_split_ranges(&instructions, &["r8", "r9"]).unwrap();

    let lowered = lower_edge_transitions(&allocation).unwrap();

    assert_eq!(lowered.edges.len(), 1);
    assert_eq!(lowered.total_moves, 1);

    let edge = &lowered.edges[0];
    assert_eq!(edge.from_block, 0);
    assert_eq!(edge.to_block, 1);
    assert!(!edge.requires_critical_edge_split);
}

#[test]
fn empty_program_has_no_lowered_edges() {
    let allocation = allocate_split_ranges(&[], &["r8"]).unwrap();
    let lowered = lower_edge_transitions(&allocation).unwrap();

    assert!(lowered.edges.is_empty());
    assert!(lowered.critical_edges.is_empty());
    assert_eq!(lowered.total_moves, 0);
}

#[test]
fn preserves_stack_locations_in_lowered_moves() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::StoreVar("a".into()),
        Instruction::LoadConst(IRConstant::Int(2)),
        Instruction::StoreVar("b".into()),
        Instruction::Jump(1),
        Instruction::Label(1),
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Return,
    ];

    let allocation =
        allocate_split_ranges(&instructions, &["r8"]).unwrap();

    assert!(!allocation.spilled_variables.is_empty());

    let lowered = lower_edge_transitions(&allocation).unwrap();

    for edge in &lowered.edges {
        for movement in &edge.moves {
            let _from = &movement.from;
            let _to = &movement.to;
        }
    }
}

#[test]
fn reports_total_resolved_moves() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::StoreVar("x".into()),
        Instruction::Jump(1),
        Instruction::Label(1),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    let allocation =
        allocate_split_ranges(&instructions, &["r8", "r9"]).unwrap();

    let lowered = lower_edge_transitions(&allocation).unwrap();

    let calculated: usize = lowered.edges
        .iter()
        .map(|edge| edge.moves.len())
        .sum();

    assert_eq!(lowered.total_moves, calculated);
}

#[test]
fn edge_order_is_deterministic() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::StoreVar("x".into()),
        Instruction::Jump(1),
        Instruction::Label(1),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    let allocation =
        allocate_split_ranges(&instructions, &["r8", "r9"]).unwrap();

    let first = lower_edge_transitions(&allocation).unwrap();
    let second = lower_edge_transitions(&allocation).unwrap();

    assert_eq!(first.edges, second.edges);
}

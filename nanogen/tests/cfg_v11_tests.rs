use nanogen::compiler::analysis::cfg::{
    analyze_cfg_liveness,
    build_cfg,
};
use nanogen::compiler::ir::{IRConstant, Instruction};

fn constant(value: i64) -> Instruction {
    Instruction::LoadConst(IRConstant::Int(value))
}

#[test]
fn empty_program_has_empty_cfg() {
    let cfg = build_cfg(&[]).unwrap();

    assert!(cfg.blocks.is_empty());
}

#[test]
fn creates_basic_blocks_from_labels() {
    let instructions = vec![
        constant(1),
        Instruction::Jump(10),
        Instruction::Label(10),
        constant(2),
        Instruction::Return,
    ];

    let cfg = build_cfg(&instructions).unwrap();

    assert_eq!(cfg.blocks.len(), 2);
    assert!(cfg.label_to_block.contains_key(&10));
}

#[test]
fn conditional_branch_has_two_successors() {
    let instructions = vec![
        constant(1),
        Instruction::JumpIfFalse(10),
        constant(2),
        Instruction::Jump(20),
        Instruction::Label(10),
        constant(3),
        Instruction::Label(20),
        Instruction::Return,
    ];

    let cfg = build_cfg(&instructions).unwrap();

    let branch_block = cfg.blocks.iter()
        .find(|block| {
            matches!(
                instructions[block.end - 1],
                Instruction::JumpIfFalse(_)
            )
        })
        .unwrap();

    assert_eq!(branch_block.successors.len(), 2);
}

#[test]
fn loop_back_edge_is_detected() {
    let instructions = vec![
        constant(0),
        Instruction::StoreVar("x".into()),

        Instruction::Label(1),
        Instruction::LoadVar("x".into()),
        constant(1),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("x".into()),

        constant(1),
        Instruction::JumpIfFalse(2),
        Instruction::Jump(1),

        Instruction::Label(2),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    let cfg = build_cfg(&instructions).unwrap();

    let loop_header = *cfg.label_to_block.get(&1).unwrap();

    let has_back_edge = cfg.blocks.iter().any(|block| {
        block.successors.contains(&loop_header)
            && block.id >= loop_header
    });

    assert!(has_back_edge);
}

#[test]
fn liveness_propagates_across_basic_blocks() {
    let instructions = vec![
        Instruction::Jump(10),
        Instruction::Label(10),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    let cfg = analyze_cfg_liveness(&instructions).unwrap();

    let entry = &cfg.blocks[0];

    assert!(entry.live_out.contains("x"));
}

#[test]
fn definition_kills_previous_liveness() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(5)),
        Instruction::StoreVar("x".into()),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    let cfg = analyze_cfg_liveness(&instructions).unwrap();

    assert!(!cfg.blocks[0].live_in.contains("x"));
}

#[test]
fn missing_branch_target_is_rejected() {
    let instructions = vec![
        constant(1),
        Instruction::Jump(999),
    ];

    assert!(build_cfg(&instructions).is_err());
}

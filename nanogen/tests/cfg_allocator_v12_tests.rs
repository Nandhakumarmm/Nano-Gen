use nanogen::compiler::analysis::cfg_allocator::allocate_cfg_aware;
use nanogen::compiler::ir::{IRConstant, Instruction};

fn constant(value: i64) -> Instruction {
    Instruction::LoadConst(IRConstant::Int(value))
}

#[test]
fn cfg_allocator_handles_empty_program() {
    let result = allocate_cfg_aware(&[], &["r8", "r9"]).unwrap();

    assert!(result.cfg.blocks.is_empty());
    assert!(result.allocation.intervals.is_empty());
}

#[test]
fn cfg_and_instruction_liveness_are_consistent() {
    let instructions = vec![
        constant(10),
        Instruction::StoreVar("x".into()),
        Instruction::Jump(10),
        Instruction::Label(10),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    let result =
        allocate_cfg_aware(&instructions, &["r8", "r9"]).unwrap();

    assert!(!result.cfg.blocks.is_empty());
    assert!(result.allocation.assignments.contains_key("x")
        || result.allocation.spills.contains("x"));
}

#[test]
fn cfg_allocator_handles_conditional_branch() {
    let instructions = vec![
        constant(5),
        Instruction::StoreVar("x".into()),

        constant(1),
        Instruction::JumpIfFalse(10),

        Instruction::LoadVar("x".into()),
        Instruction::StoreVar("y".into()),
        Instruction::Jump(20),

        Instruction::Label(10),
        constant(0),
        Instruction::StoreVar("y".into()),

        Instruction::Label(20),
        Instruction::LoadVar("y".into()),
        Instruction::Return,
    ];

    let result =
        allocate_cfg_aware(&instructions, &["r8", "r9"]).unwrap();

    assert!(result.cfg.blocks.len() >= 3);
    assert!(
        result.allocation.assignments.contains_key("y")
            || result.allocation.spills.contains("y")
    );
}

#[test]
fn cfg_allocator_handles_loop_back_edge() {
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

    let result =
        allocate_cfg_aware(&instructions, &["r8", "r9"]).unwrap();

    let header = *result.cfg.label_to_block.get(&1).unwrap();

    assert!(result.cfg.blocks.iter().any(|block| {
        block.successors.contains(&header) && block.id >= header
    }));
}

#[test]
fn cfg_allocator_rejects_missing_jump_target() {
    let instructions = vec![
        constant(1),
        Instruction::Jump(999),
    ];

    assert!(
        allocate_cfg_aware(&instructions, &["r8", "r9"]).is_err()
    );
}

use nanogen::compiler::analysis::split_allocator::{
    allocate_split_ranges,
    StorageLocation,
};
use nanogen::compiler::ir::{IRConstant, Instruction};

fn constant(value: i64) -> Instruction {
    Instruction::LoadConst(IRConstant::Int(value))
}

#[test]
fn allocates_locations_for_each_basic_block() {
    let instructions = vec![
        constant(10),
        Instruction::StoreVar("x".into()),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    let result =
        allocate_split_ranges(&instructions, &["r8", "r9"]).unwrap();

    assert_eq!(result.blocks.len(), 1);
    assert!(result.blocks[0].locations.contains_key("x"));
}

#[test]
fn creates_register_transition_across_blocks() {
    let instructions = vec![
        constant(1),
        Instruction::StoreVar("a".into()),

        constant(10),
        Instruction::StoreVar("x".into()),

        Instruction::Jump(10),

        Instruction::Label(10),
        constant(20),
        Instruction::StoreVar("z".into()),

        Instruction::LoadVar("x".into()),
        Instruction::LoadVar("z".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let result =
        allocate_split_ranges(&instructions, &["r8", "r9"]).unwrap();

    let transition = result.transitions.iter()
        .find(|edge| !edge.moves.is_empty())
        .expect("Expected a register transition");

    assert!(transition.moves.iter().any(|movement| {
        movement.variable == "x"
            && movement.from != movement.to
    }));
}

#[test]
fn spills_when_block_has_more_variables_than_registers() {
    let instructions = vec![
        constant(1),
        Instruction::StoreVar("a".into()),
        constant(2),
        Instruction::StoreVar("b".into()),
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let result =
        allocate_split_ranges(&instructions, &["r8"]).unwrap();

    assert!(!result.spilled_variables.is_empty());

    for variable in &result.spilled_variables {
        assert!(result.spill_plan.slots.contains_key(variable));
    }
}

#[test]
fn empty_program_has_no_blocks_or_spills() {
    let result = allocate_split_ranges(&[], &["r8"]).unwrap();

    assert!(result.blocks.is_empty());
    assert!(result.transitions.is_empty());
    assert!(result.spilled_variables.is_empty());
}

#[test]
fn rejects_empty_register_pool() {
    let instructions = vec![
        constant(1),
        Instruction::Return,
    ];

    assert!(
        allocate_split_ranges(&instructions, &[]).is_err()
    );
}

#[test]
fn spilled_variable_uses_stable_stack_location() {
    let instructions = vec![
        constant(1),
        Instruction::StoreVar("a".into()),
        constant(2),
        Instruction::StoreVar("b".into()),
        Instruction::Jump(10),

        Instruction::Label(10),
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let result =
        allocate_split_ranges(&instructions, &["r8"]).unwrap();

    for variable in &result.spilled_variables {
        assert!(result.spill_plan.slots.contains_key(variable));
    }

    for block in &result.blocks {
        for (variable, location) in &block.locations {
            if let StorageLocation::Stack(offset) = location {
                assert_eq!(
                    result.spill_plan.slots[variable].offset,
                    *offset
                );
            }
        }
    }
}

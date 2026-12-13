use nanogen::compiler::analysis::live_intervals::build_live_intervals;
use nanogen::compiler::analysis::linear_scan::allocate_linear_scan;
use nanogen::compiler::ir::Instruction;

#[test]
fn intervals_are_created_for_variables() {
    let instructions = vec![
        Instruction::LoadConst(
            nanogen::compiler::ir::IRConstant::Int(10)
        ),
        Instruction::StoreVar("a".into()),
        Instruction::LoadVar("a".into()),
        Instruction::Pop,
    ];

    let intervals = build_live_intervals(&instructions).unwrap();

    assert!(intervals.iter().any(|i| i.variable == "a"));
}

#[test]
fn non_overlapping_variables_reuse_register() {
    let instructions = vec![
        Instruction::LoadConst(
            nanogen::compiler::ir::IRConstant::Int(10)
        ),
        Instruction::StoreVar("a".into()),
        Instruction::LoadVar("a".into()),
        Instruction::Pop,

        Instruction::LoadConst(
            nanogen::compiler::ir::IRConstant::Int(20)
        ),
        Instruction::StoreVar("b".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Pop,
    ];

    let result =
        allocate_linear_scan(&instructions, &["r8"]).unwrap();

    assert_eq!(
        result.assignments.get("a"),
        result.assignments.get("b")
    );
    assert!(result.spills.is_empty());
}

#[test]
fn overlapping_variables_require_separate_registers_or_spills() {
    let instructions = vec![
        Instruction::LoadConst(
            nanogen::compiler::ir::IRConstant::Int(10)
        ),
        Instruction::StoreVar("a".into()),

        Instruction::LoadConst(
            nanogen::compiler::ir::IRConstant::Int(20)
        ),
        Instruction::StoreVar("b".into()),

        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Pop,
        Instruction::Pop,
    ];

    let result =
        allocate_linear_scan(&instructions, &["r8"]).unwrap();

    assert!(
        result.assignments.contains_key("a")
            || result.spills.contains("a")
    );
    assert!(
        result.assignments.contains_key("b")
            || result.spills.contains("b")
    );

    assert!(
        result.spills.contains("a")
            || result.spills.contains("b")
    );
}

#[test]
fn empty_program_has_no_allocations() {
    let result = allocate_linear_scan(&[], &["r8", "r9"]).unwrap();

    assert!(result.assignments.is_empty());
    assert!(result.spills.is_empty());
    assert!(result.intervals.is_empty());
}

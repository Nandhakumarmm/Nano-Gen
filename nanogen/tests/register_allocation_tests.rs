use nanogen::compiler::analysis::{
    allocate_registers,
    build_interference_graph,
};
use nanogen::compiler::ir::{
    IRConstant,
    Instruction,
};

#[test]
fn creates_interference_between_live_variables() {
    let code = vec![
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Pop,
        Instruction::Pop,
    ];

    let graph = build_interference_graph(&code).unwrap();

    assert!(graph["a"].contains("b"));
    assert!(graph["b"].contains("a"));
}

#[test]
fn allocates_registers_to_non_interfering_variables() {
    let code = vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::StoreVar("a".into()),
        Instruction::LoadVar("a".into()),
        Instruction::Pop,

        Instruction::LoadConst(IRConstant::Int(20)),
        Instruction::StoreVar("b".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Pop,
    ];

    let result = allocate_registers(
        &code,
        &["rax"],
    ).unwrap();

    assert!(result.spills.is_empty());
    assert_eq!(
        result.assignments["a"],
        result.assignments["b"]
    );
}

#[test]
fn interfering_variables_get_different_registers() {
    let code = vec![
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Pop,
        Instruction::Pop,
    ];

    let result = allocate_registers(
        &code,
        &["rax", "rbx"],
    ).unwrap();

    assert_ne!(
        result.assignments["a"],
        result.assignments["b"]
    );
}

#[test]
fn spills_when_registers_are_insufficient() {
    let code = vec![
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::LoadVar("c".into()),
        Instruction::Pop,
        Instruction::Pop,
        Instruction::Pop,
    ];

    let result = allocate_registers(
        &code,
        &["rax", "rbx"],
    ).unwrap();

    assert_eq!(result.assignments.len(), 2);
    assert_eq!(result.spills.len(), 1);
}

#[test]
fn reports_all_variables() {
    let code = vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::StoreVar("total".into()),
        Instruction::LoadVar("total".into()),
        Instruction::Pop,
    ];

    let result = allocate_registers(
        &code,
        &["rax", "rbx"],
    ).unwrap();

    assert!(result.assignments.contains_key("total"));
}

#[test]
fn rejects_empty_register_pool() {
    let code = vec![
        Instruction::LoadVar("x".into()),
    ];

    assert!(
        allocate_registers(&code, &[]).is_err()
    );
}

#[test]
fn produces_deterministic_allocation() {
    let code = vec![
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Pop,
        Instruction::Pop,
    ];

    let first = allocate_registers(
        &code,
        &["rax", "rbx"],
    ).unwrap();

    let second = allocate_registers(
        &code,
        &["rax", "rbx"],
    ).unwrap();

    assert_eq!(first.assignments, second.assignments);
    assert_eq!(first.spills, second.spills);
}


use nanogen::compiler::analysis::allocate_registers;
use nanogen::compiler::backend::build_allocated_executable;
use nanogen::compiler::ir::{
    IRConstant, IRProgram, Instruction,
};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn program(instructions: Vec<Instruction>) -> IRProgram {
    IRProgram {
        instructions,
        functions: vec![],
    }
}

fn temp_exe(name: &str) -> std::path::PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "nanogen_v06_{}_{}_{}",
        name,
        std::process::id(),
        id
    ))
}

fn run_native(
    name: &str,
    instructions: Vec<Instruction>,
) -> i32 {
    let exe = temp_exe(name);
    let p = program(instructions);

    build_allocated_executable(&p, &exe)
        .expect("native build failed");

    let output = Command::new(&exe)
        .output()
        .expect("native execution failed");

    let code = output.status.code()
        .expect("process terminated by signal");

    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_file(exe.with_extension("s"));

    code
}

#[test]
fn variable_reassignment_returns_latest_value() {
    let p = program(vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::StoreVar("x".into()),

        Instruction::LoadConst(IRConstant::Int(20)),
        Instruction::StoreVar("x".into()),

        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ]);

    assert_eq!(run_native("reassign", p.instructions), 20);
}

#[test]
fn simultaneously_live_variables_get_distinct_registers() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(12)),
        Instruction::StoreVar("a".into()),

        Instruction::LoadConst(IRConstant::Int(30)),
        Instruction::StoreVar("b".into()),

        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let allocation = allocate_registers(
        &instructions,
        &["r8", "r9", "rsi", "rdi", "rcx"],
    ).unwrap();

    let a = allocation.assignments.get("a")
        .expect("a should be allocated");

    let b = allocation.assignments.get("b")
        .expect("b should be allocated");

    assert_ne!(a, b, "simultaneously live variables cannot share a register");

    assert_eq!(run_native("live_conflict", instructions), 42);
}

#[test]
fn branch_merge_preserves_selected_variable_value() {
    let instructions = vec![
        // Condition = false, so jump to else.
        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::JumpIfFalse(10),

        // Then branch: x = 11
        Instruction::LoadConst(IRConstant::Int(11)),
        Instruction::StoreVar("x".into()),
        Instruction::Jump(11),

        // Else branch: x = 22
        Instruction::Label(10),
        Instruction::LoadConst(IRConstant::Int(22)),
        Instruction::StoreVar("x".into()),

        // Merge
        Instruction::Label(11),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ];

    assert_eq!(run_native("branch_merge", instructions), 22);
}

#[test]
fn deterministic_arithmetic_cases_match_expected_results() {
    let cases = [
        (3, 4, 7),
        (15, 5, 20),
        (40, 2, 42),
        (100, 23, 123),
        (7, 8, 15),
        (19, 21, 40),
        (50, 50, 100),
        (111, 9, 120),
    ];

    for (index, (a, b, expected)) in cases.iter().enumerate() {
        let instructions = vec![
            Instruction::LoadConst(IRConstant::Int(*a)),
            Instruction::StoreVar("left".into()),

            Instruction::LoadConst(IRConstant::Int(*b)),
            Instruction::StoreVar("right".into()),

            Instruction::LoadVar("left".into()),
            Instruction::LoadVar("right".into()),
            Instruction::Binary("+".into()),
            Instruction::Return,
        ];

        let actual = run_native(
            &format!("arithmetic_{}", index),
            instructions,
        );

        assert_eq!(
            actual,
            *expected,
            "failed for {} + {}",
            a,
            b
        );
    }
}

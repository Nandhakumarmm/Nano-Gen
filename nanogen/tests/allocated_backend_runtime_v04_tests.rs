
use nanogen::compiler::backend::build_allocated_executable;
use nanogen::compiler::ir::{IRConstant, IRProgram, Instruction};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_exe(name: &str) -> std::path::PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "nanogen_v04_{}_{}_{}",
        name,
        std::process::id(),
        id
    ))
}

fn make_program(instructions: Vec<Instruction>) -> IRProgram {
    IRProgram {
        instructions,
        functions: vec![],
    }
}

fn build_and_run(
    name: &str,
    instructions: Vec<Instruction>,
) -> (i32, std::path::PathBuf) {
    let exe = temp_exe(name);
    let program = make_program(instructions);

    build_allocated_executable(&program, &exe)
        .expect("native executable build failed");

    let output = Command::new(&exe)
        .output()
        .expect("failed to execute generated program");

    let code = output.status.code().expect("process terminated by signal");
    (code, exe)
}

#[test]
fn executes_native_arithmetic_and_returns_42() {
    let (code, exe) = build_and_run(
        "arithmetic",
        vec![
            Instruction::LoadConst(IRConstant::Int(40)),
            Instruction::LoadConst(IRConstant::Int(2)),
            Instruction::Binary("+".into()),
            Instruction::Return,
        ],
    );

    assert_eq!(code, 42);
    let _ = std::fs::remove_file(exe);
}

#[test]
fn executes_spilled_variables_and_returns_36() {
    let mut instructions = Vec::new();

    // All eight variables remain live until the summation.
    for i in 1..=8 {
        instructions.push(Instruction::LoadConst(IRConstant::Int(i)));
        instructions.push(Instruction::StoreVar(format!("v{}", i)));
    }

    instructions.push(Instruction::LoadVar("v1".into()));

    for i in 2..=8 {
        instructions.push(Instruction::LoadVar(format!("v{}", i)));
        instructions.push(Instruction::Binary("+".into()));
    }

    instructions.push(Instruction::Return);

    let (code, exe) = build_and_run("spill_sum", instructions);

    assert_eq!(code, 36);
    let _ = std::fs::remove_file(exe);
}

#[test]
fn executes_native_comparison_result() {
    let (code, exe) = build_and_run(
        "comparison",
        vec![
            Instruction::LoadConst(IRConstant::Int(9)),
            Instruction::LoadConst(IRConstant::Int(4)),
            Instruction::Binary(">".into()),
            Instruction::Return,
        ],
    );

    assert_eq!(code, 1);
    let _ = std::fs::remove_file(exe);
}

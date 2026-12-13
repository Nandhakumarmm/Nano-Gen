
use nanogen::compiler::backend::block_aware::BlockAwareX86_64Backend;
use nanogen::compiler::ir::{IRConstant, IRProgram, Instruction};

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_exe(name: &str) -> std::path::PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);

    std::env::temp_dir().join(format!(
        "nanogen_v22_{}_{}_{}",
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
    registers: &[&str],
) -> (i32, String, std::path::PathBuf) {
    let exe = temp_exe(name);
    let asm = exe.with_extension("s");

    let program = make_program(instructions);

    let backend = BlockAwareX86_64Backend::new();

    let result = backend
        .emit_assembly(&program, registers)
        .expect("block-aware assembly generation failed");

    std::fs::write(&asm, &result.assembly)
        .expect("failed to write assembly");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("failed to start GCC");

    assert!(
        gcc.status.success(),
        "GCC failed:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("failed to execute native program");

    let code = output.status.code()
        .expect("process terminated by signal");

    let _ = std::fs::remove_file(&asm);

    (code, result.assembly, exe)
}

fn branch_program(condition: bool) -> Vec<Instruction> {
    vec![
        Instruction::LoadConst(IRConstant::Bool(condition)),
        Instruction::JumpIfFalse(10),

        // True branch:
        // Local variable 'a' changes x's block-local register.
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::StoreVar("a".into()),
        Instruction::LoadVar("a".into()),
        Instruction::Pop,

        Instruction::LoadConst(IRConstant::Int(7)),
        Instruction::StoreVar("x".into()),
        Instruction::Jump(20),

        // False branch:
        Instruction::Label(10),
        Instruction::LoadConst(IRConstant::Int(9)),
        Instruction::StoreVar("x".into()),

        // Merge:
        Instruction::Label(20),
        Instruction::LoadVar("x".into()),
        Instruction::Return,
    ]
}

#[test]
fn v22_native_arithmetic_returns_42() {
    let (code, _, exe) = build_and_run(
        "arithmetic",
        vec![
            Instruction::LoadConst(IRConstant::Int(40)),
            Instruction::LoadConst(IRConstant::Int(2)),
            Instruction::Binary("+".into()),
            Instruction::Return,
        ],
        &["r8", "r9"],
    );

    assert_eq!(code, 42);
    let _ = std::fs::remove_file(exe);
}

#[test]
fn v22_branch_merge_executes_edge_register_moves() {
    for (condition, expected) in [(true, 7), (false, 9)] {
        let (code, assembly, exe) = build_and_run(
            "branch_merge",
            branch_program(condition),
            &["r8", "r9"],
        );

        assert_eq!(
            code,
            expected,
            "condition={}",
            condition
        );

        assert!(
            assembly.contains(".Lnanogen_v22_edge_"),
            "Expected an edge trampoline in assembly:\n{}",
            assembly
        );

        let _ = std::fs::remove_file(exe);
    }
}

#[test]
fn v22_branch_merge_handles_spilled_edge_values() {
    for (condition, expected) in [(true, 7), (false, 9)] {
        let (code, assembly, exe) = build_and_run(
            "spilled_branch",
            branch_program(condition),
            &["r8"],
        );

        assert_eq!(
            code,
            expected,
            "condition={}",
            condition
        );

        assert!(
            assembly.contains("QWORD PTR [rbp-"),
            "Expected stack memory operands:\n{}",
            assembly
        );

        let _ = std::fs::remove_file(exe);
    }
}


use nanogen::compiler::backend::{
    build_allocated_executable,
    AllocatedX86_64Backend,
};
use nanogen::compiler::ir::{
    IRConstant, IRProgram, Instruction,
};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn make_program(instructions: Vec<Instruction>) -> IRProgram {
    IRProgram {
        instructions,
        functions: vec![],
    }
}

fn temp_exe(name: &str) -> std::path::PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "nanogen_v05_{}_{}_{}",
        name,
        std::process::id(),
        id
    ))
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
        .expect("native executable failed to start");

    let code = output.status.code()
        .expect("process terminated by signal");

    (code, exe)
}

#[test]
fn allocated_register_is_used_in_assembly() {
    let p = make_program(vec![
        Instruction::LoadConst(IRConstant::Int(21)),
        Instruction::StoreVar("answer".into()),
        Instruction::LoadVar("answer".into()),
        Instruction::Return,
    ]);

    let result = AllocatedX86_64Backend::new()
        .emit_assembly(&p)
        .unwrap();

    let reg = result.assignments
        .get("answer")
        .expect("answer should receive a register");

    assert!(result.assembly.contains(
        &format!("mov {}, r10", reg)
    ));

    assert!(result.assembly.contains(
        &format!("push {}", reg)
    ));
}

#[test]
fn spill_variable_uses_stack_memory() {
    let mut instructions = Vec::new();

    for i in 1..=8 {
        instructions.push(
            Instruction::LoadConst(IRConstant::Int(i))
        );
        instructions.push(
            Instruction::StoreVar(format!("v{}", i))
        );
    }

    for i in 1..=8 {
        instructions.push(
            Instruction::LoadVar(format!("v{}", i))
        );
        if i != 8 {
            instructions.push(Instruction::Pop);
        }
    }

    let p = make_program(instructions);

    let result = AllocatedX86_64Backend::new()
        .emit_assembly(&p)
        .unwrap();

    assert!(!result.spills.is_empty());
    assert!(result.assembly.contains("[rbp-"));
}

#[test]
fn native_integer_division_returns_7() {
    let (code, exe) = build_and_run(
        "division",
        vec![
            Instruction::LoadConst(IRConstant::Int(42)),
            Instruction::LoadConst(IRConstant::Int(6)),
            Instruction::Binary("/".into()),
            Instruction::Return,
        ],
    );

    assert_eq!(code, 7);
    let _ = std::fs::remove_file(exe);
}

#[test]
fn native_if_else_returns_correct_branch() {
    let (code, exe) = build_and_run(
        "if_else",
        vec![
            Instruction::LoadConst(IRConstant::Int(0)),
            Instruction::JumpIfFalse(10),

            Instruction::LoadConst(IRConstant::Int(5)),
            Instruction::Return,

            Instruction::Label(10),
            Instruction::LoadConst(IRConstant::Int(7)),
            Instruction::Return,
        ],
    );

    assert_eq!(code, 7);
    let _ = std::fs::remove_file(exe);
}

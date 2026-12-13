use std::process::Command;

use nanogen::compiler::backend::native::build_executable;
use nanogen::compiler::backend::{Target, X86_64Backend};
use nanogen::compiler::ir::{IRConstant, IRProgram, Instruction};

fn run_program(instructions: Vec<Instruction>, expected: i32) {
    let program = IRProgram {
        instructions,
        functions: vec![],
    };

    let path = std::env::temp_dir().join(format!(
        "nanogen_v02_{}_{}",
        std::process::id(),
        expected
    ));

    build_executable(&program, &path)
        .unwrap_or_else(|e| panic!("Build failed: {}", e));

    let result = Command::new(&path)
        .status()
        .expect("Execution failed");

    assert_eq!(result.code(), Some(expected));

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("s"));
}

#[test]
fn native_comparison_greater_than() {
    run_program(
        vec![
            Instruction::LoadConst(IRConstant::Int(10)),
            Instruction::LoadConst(IRConstant::Int(5)),
            Instruction::Binary(">".to_string()),
        ],
        1,
    );
}

#[test]
fn native_if_else_execution() {
    run_program(
        vec![
            Instruction::LoadConst(IRConstant::Int(10)),
            Instruction::LoadConst(IRConstant::Int(5)),
            Instruction::Binary(">".to_string()),
            Instruction::JumpIfFalse(1),

            // True branch
            Instruction::LoadConst(IRConstant::Int(42)),
            Instruction::Jump(2),

            // False branch
            Instruction::Label(1),
            Instruction::LoadConst(IRConstant::Int(0)),

            Instruction::Label(2),
        ],
        42,
    );
}

#[test]
fn emits_comparison_instructions() {
    let program = IRProgram {
        instructions: vec![
            Instruction::LoadConst(IRConstant::Int(10)),
            Instruction::LoadConst(IRConstant::Int(5)),
            Instruction::Binary("<=".to_string()),
        ],
        functions: vec![],
    };

    let backend = X86_64Backend::new(Target::x86_64());
    let assembly = backend.emit_assembly(&program).unwrap();

    assert!(assembly.contains("setle al"));
    assert!(assembly.contains("cmp rax, rbx"));
}

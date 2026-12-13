use std::process::Command;

use nanogen::compiler::backend::native::build_executable;
use nanogen::compiler::ir::{IRConstant, IRProgram, Instruction};

#[test]
fn builds_and_runs_native_integer_addition() {
    let program = IRProgram {
        instructions: vec![
            Instruction::LoadConst(IRConstant::Int(40)),
            Instruction::LoadConst(IRConstant::Int(2)),
            Instruction::Binary("+".to_string()),
        ],
        functions: vec![],
    };

    let output_path = std::env::temp_dir()
        .join(format!("nanogen_native_test_{}", std::process::id()));

    if let Err(error) = build_executable(&program, &output_path) {
        panic!("Native executable build failed: {}", error);
    }

    let result = Command::new(&output_path)
        .status()
        .expect("Could not execute native binary");

    assert_eq!(result.code(), Some(42));

    let _ = std::fs::remove_file(&output_path);
    let _ = std::fs::remove_file(output_path.with_extension("s"));
}

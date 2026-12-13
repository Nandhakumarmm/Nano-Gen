use nanogen::compiler::backend::linear_scan_backend::{
    build_linear_scan_executable,
    LinearScanX86_64Backend,
};
use nanogen::compiler::ir::{IRConstant, IRProgram, Instruction};

fn constant(value: i64) -> Instruction {
    Instruction::LoadConst(IRConstant::Int(value))
}

#[test]
fn v09_generates_native_executable() {
    let program = IRProgram {
        instructions: vec![
            constant(40),
            constant(2),
            Instruction::Binary("+".into()),
            Instruction::Return,
        ],
        functions: vec![],
    };

    let path = std::env::temp_dir().join("nanogen_v09_add");

    let result = build_linear_scan_executable(&program, &path)
        .expect("V0.9 executable generation failed");

    assert!(result.assembly.contains(".Lnanogen_v09_epilogue"));

    let execution = std::process::Command::new(&path)
        .status()
        .expect("Failed to execute native program");

    assert_eq!(execution.code(), Some(42));

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("s"));
}

#[test]
fn v09_spills_when_registers_are_insufficient() {
    let mut instructions = Vec::new();

    for (name, value) in [
        ("a", 10),
        ("b", 20),
        ("c", 30),
        ("d", 40),
        ("e", 50),
        ("f", 60),
    ] {
        instructions.push(constant(value));
        instructions.push(Instruction::StoreVar(name.into()));
    }

    instructions.push(Instruction::LoadVar("a".into()));
    instructions.push(Instruction::LoadVar("b".into()));
    instructions.push(Instruction::Binary("+".into()));

    for name in ["c", "d", "e", "f"] {
        instructions.push(Instruction::LoadVar(name.into()));
        instructions.push(Instruction::Binary("+".into()));
    }

    instructions.push(Instruction::Return);

    let program = IRProgram {
        instructions,
        functions: vec![],
    };

    let backend = LinearScanX86_64Backend::new();
    let result = backend.emit_assembly(&program).unwrap();

    assert!(!result.spills.is_empty());
    assert!(!result.stack_slots.is_empty());

    for variable in &result.spills {
        assert!(result.stack_slots.contains_key(variable));
    }
}

#[test]
fn v09_native_spill_execution_returns_210() {
    let mut instructions = Vec::new();

    for (name, value) in [
        ("a", 10),
        ("b", 20),
        ("c", 30),
        ("d", 40),
        ("e", 50),
        ("f", 60),
    ] {
        instructions.push(constant(value));
        instructions.push(Instruction::StoreVar(name.into()));
    }

    instructions.push(Instruction::LoadVar("a".into()));
    instructions.push(Instruction::LoadVar("b".into()));
    instructions.push(Instruction::Binary("+".into()));

    for name in ["c", "d", "e", "f"] {
        instructions.push(Instruction::LoadVar(name.into()));
        instructions.push(Instruction::Binary("+".into()));
    }

    instructions.push(Instruction::Return);

    let program = IRProgram {
        instructions,
        functions: vec![],
    };

    let path = std::env::temp_dir().join("nanogen_v09_spill");

    let result = build_linear_scan_executable(&program, &path)
        .expect("V0.9 spill executable generation failed");

    assert!(!result.spills.is_empty());

    let execution = std::process::Command::new(&path)
        .status()
        .expect("Failed to execute spill program");

    assert_eq!(execution.code(), Some(210));

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("s"));
}

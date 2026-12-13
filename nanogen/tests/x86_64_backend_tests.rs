use nanogen::compiler::backend::{Target, X86_64Backend};
use nanogen::compiler::ir::{IRConstant, IRProgram, Instruction};

#[test]
fn emits_integer_addition() {
    let program = IRProgram {
        instructions: vec![
            Instruction::LoadConst(IRConstant::Int(10)),
            Instruction::LoadConst(IRConstant::Int(20)),
            Instruction::Binary("+".to_string()),
            Instruction::Pop,
        ],
        functions: vec![],
    };

    let backend = X86_64Backend::new(Target::x86_64());
    let assembly = backend.emit_assembly(&program).unwrap();

    assert!(assembly.contains("add rax, rbx"));
    assert!(assembly.contains("global main"));
}

#[test]
fn rejects_unsupported_constants() {
    let program = IRProgram {
        instructions: vec![
            Instruction::LoadConst(IRConstant::String("hello".to_string())),
        ],
        functions: vec![],
    };

    let backend = X86_64Backend::new(Target::x86_64());
    assert!(backend.emit_assembly(&program).is_err());
}

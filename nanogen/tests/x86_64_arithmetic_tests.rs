use nanogen::compiler::backend::{X86_64Backend, Target};
use nanogen::compiler::ir::{
    IRConstant,
    IRProgram,
    Instruction,
};

fn make_program(operations: Vec<Instruction>) -> IRProgram {
    IRProgram {
        instructions: operations,
        functions: vec![],
    }
}

#[test]
fn emits_floor_division() {
    let program = make_program(vec![
        Instruction::LoadConst(IRConstant::Int(-7)),
        Instruction::LoadConst(IRConstant::Int(2)),
        Instruction::Binary("//".into()),
    ]);

    let assembly = X86_64Backend::new(Target::x86_64())
        .emit_assembly(&program)
        .expect("assembly generation failed");

    assert!(assembly.contains("idiv rbx"));
    assert!(assembly.contains("L_floor_done"));
    assert!(assembly.contains("dec rax"));
    assert!(assembly.contains("L_arithmetic_div_zero"));
}

#[test]
fn emits_modulo() {
    let program = make_program(vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::LoadConst(IRConstant::Int(3)),
        Instruction::Binary("%".into()),
    ]);

    let assembly = X86_64Backend::new(Target::x86_64())
        .emit_assembly(&program)
        .expect("assembly generation failed");

    assert!(assembly.contains("idiv rbx"));
    assert!(assembly.contains("mov rax, rdx"));
}

#[test]
fn emits_division_by_zero_guard() {
    let program = make_program(vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::Binary("//".into()),
    ]);

    let assembly = X86_64Backend::new(Target::x86_64())
        .emit_assembly(&program)
        .expect("assembly generation failed");

    assert!(assembly.contains("jz .L_arithmetic_div_zero"));
}

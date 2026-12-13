
use nanogen::compiler::backend::AllocatedX86_64Backend;
use nanogen::compiler::ir::{
    IRConstant, IRProgram, Instruction,
};

fn program(instructions: Vec<Instruction>) -> IRProgram {
    IRProgram {
        instructions,
        functions: vec![],
    }
}

#[test]
fn emits_register_allocated_variable_code() {
    let p = program(vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::StoreVar("a".into()),
        Instruction::LoadVar("a".into()),
        Instruction::LoadConst(IRConstant::Int(5)),
        Instruction::Binary("+".into()),
    ]);

    let result = AllocatedX86_64Backend::new()
        .emit_assembly(&p)
        .unwrap();

    assert!(result.assignments.contains_key("a"));
    assert!(result.assembly.contains("push"));
    assert!(result.assembly.contains("add r10, r11"));
}

#[test]
fn reports_spill_slots() {
    let mut instructions = Vec::new();

    // Keep several variables live simultaneously.
    for i in 0..8 {
        instructions.push(Instruction::LoadConst(IRConstant::Int(i)));
        instructions.push(Instruction::StoreVar(format!("v{}", i)));
    }

    for i in 0..8 {
        instructions.push(Instruction::LoadVar(format!("v{}", i)));
        if i != 7 {
            instructions.push(Instruction::Pop);
        }
    }

    let p = program(instructions);
    let result = AllocatedX86_64Backend::new()
        .emit_assembly(&p)
        .unwrap();

    assert!(!result.spills.is_empty());
    assert!(!result.stack_slots.is_empty());
    assert!(result.assembly.contains("[rbp-"));
}

#[test]
fn emits_conditional_jump() {
    let p = program(vec![
        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::JumpIfFalse(10),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Pop,
        Instruction::Jump(11),
        Instruction::Label(10),
        Instruction::LoadConst(IRConstant::Int(2)),
        Instruction::Pop,
        Instruction::Label(11),
    ]);

    let result = AllocatedX86_64Backend::new()
        .emit_assembly(&p)
        .unwrap();

    assert!(result.assembly.contains("jz .L10"));
    assert!(result.assembly.contains("jmp .L11"));
}

#[test]
fn rejects_function_calls_for_now() {
    let p = program(vec![
        Instruction::Call {
            name: "work".into(),
            arg_count: 0,
        }
    ]);

    let result = AllocatedX86_64Backend::new().emit_assembly(&p);
    assert!(result.is_err());
}

#[test]
fn rejects_float_constants_for_now() {
    let p = program(vec![
        Instruction::LoadConst(IRConstant::Float(2.5)),
    ]);

    let result = AllocatedX86_64Backend::new().emit_assembly(&p);
    assert!(result.is_err());
}

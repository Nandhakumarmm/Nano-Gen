use nanogen::compiler::ir::{
    IRConstant, IRProgram, Instruction,
    NumericOperator, NumericType, TypedInstruction,
};
use nanogen::compiler::typed_lowering::lower_numeric_ir;

fn lower(instructions: Vec<Instruction>) -> Vec<TypedInstruction> {
    let program = IRProgram {
        instructions,
        functions: vec![],
    };

    lower_numeric_ir(&program).unwrap().instructions
}

#[test]
fn lowers_integer_addition() {
    let result = lower(vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::LoadConst(IRConstant::Int(20)),
        Instruction::Binary("+".into()),
    ]);

    assert_eq!(result, vec![
        TypedInstruction::LoadInt(10),
        TypedInstruction::LoadInt(20),
        TypedInstruction::NumericBinary {
            operator: NumericOperator::Add,
            operand_type: NumericType::I64,
        },
    ]);
}

#[test]
fn lowers_float_multiplication() {
    let result = lower(vec![
        Instruction::LoadConst(IRConstant::Float(2.5)),
        Instruction::LoadConst(IRConstant::Float(4.0)),
        Instruction::Binary("*".into()),
    ]);

    assert_eq!(result, vec![
        TypedInstruction::LoadFloat(2.5),
        TypedInstruction::LoadFloat(4.0),
        TypedInstruction::NumericBinary {
            operator: NumericOperator::Multiply,
            operand_type: NumericType::F64,
        },
    ]);
}

#[test]
fn detects_mixed_numeric_operands() {
    let result = lower(vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::LoadConst(IRConstant::Float(2.5)),
        Instruction::Binary("+".into()),
    ]);

    assert_eq!(
        result.last(),
        Some(&TypedInstruction::NumericBinary {
            operator: NumericOperator::Add,
            operand_type: NumericType::F64,
        })
    );
}


#[test]
fn mixed_integer_float_inserts_conversion() {
    let result = lower(vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::LoadConst(IRConstant::Float(2.5)),
        Instruction::Binary("+".into()),
    ]);

    assert_eq!(result, vec![
        TypedInstruction::LoadInt(10),
        TypedInstruction::LoadFloat(2.5),
        TypedInstruction::Convert {
            from: NumericType::I64,
            to: NumericType::F64,
        },
        TypedInstruction::NumericBinary {
            operator: NumericOperator::Add,
            operand_type: NumericType::F64,
        },
    ]);
}

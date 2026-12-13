use super::ir::{IRConstant, Instruction, IRProgram};
use super::ir::TypedInstruction;
use super::ir::{NumericOperator, NumericType, TypedIRProgram};

pub fn lower_numeric_ir(program: &IRProgram) -> Result<TypedIRProgram, String> {
    let mut instructions = Vec::new();
    let mut stack = Vec::<NumericType>::new();

    for instruction in &program.instructions {
        match instruction {
            Instruction::LoadConst(IRConstant::Int(value)) => {
                instructions.push(TypedInstruction::LoadInt(*value));
                stack.push(NumericType::I64);
            }

            Instruction::LoadConst(IRConstant::Float(value)) => {
                instructions.push(TypedInstruction::LoadFloat(*value));
                stack.push(NumericType::F64);
            }

            Instruction::Binary(operator) => {
                let right = stack.pop()
                    .ok_or("Typed IR: missing right operand")?;
                let left = stack.pop()
                    .ok_or("Typed IR: missing left operand")?;

                // Promote both operands to F64 when either operand is F64.
                let operand_type = if left == NumericType::F64
                    || right == NumericType::F64
                {
                    NumericType::F64
                } else {
                    NumericType::I64
                };

                if left != operand_type {
                    instructions.push(TypedInstruction::Convert {
                        from: left,
                        to: operand_type,
                    });
                }

                if right != operand_type {
                    instructions.push(TypedInstruction::Convert {
                        from: right,
                        to: operand_type,
                    });
                }

                let operator = match operator.as_str() {
                    "+" => NumericOperator::Add,
                    "-" => NumericOperator::Subtract,
                    "*" => NumericOperator::Multiply,
                    "/" => NumericOperator::Divide,
                    "//" => NumericOperator::FloorDivide,
                    "%" => NumericOperator::Modulo,
                    "**" => NumericOperator::Power,
                    other => return Err(format!(
                        "Unsupported typed numeric operator: {}", other
                    )),
                };

                instructions.push(TypedInstruction::NumericBinary {
                    operator,
                    operand_type,
                });

                stack.push(operand_type);
            }

            Instruction::Pop => {
                stack.pop().ok_or("Typed IR: stack underflow at Pop")?;
            }

            other => {
                return Err(format!(
                    "Typed lowering does not yet support instruction: {:?}",
                    other
                ));
            }
        }
    }

    Ok(TypedIRProgram { instructions })
}

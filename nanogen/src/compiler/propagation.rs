
use std::collections::HashMap;

use super::ir::{IRConstant, IRProgram, Instruction};

#[derive(Debug, Clone, PartialEq)]
pub struct PropagationReport {
    pub propagated_variables: usize,
}

pub struct ConstantPropagation;

impl ConstantPropagation {
    pub fn new() -> Self {
        Self
    }

    pub fn optimize(&self, program: &mut IRProgram) -> PropagationReport {
        let mut count = Self::process(&mut program.instructions);

        for function in &mut program.functions {
            count += Self::process(&mut function.instructions);
        }

        PropagationReport {
            propagated_variables: count,
        }
    }

    fn process(code: &mut Vec<Instruction>) -> usize {
        let mut output = Vec::with_capacity(code.len());
        let mut constants: HashMap<String, IRConstant> = HashMap::new();
        let mut stack: Vec<Option<IRConstant>> = Vec::new();
        let mut propagated = 0;

        for instruction in code.iter() {
            match instruction {
                Instruction::LoadConst(value) => {
                    output.push(instruction.clone());
                    stack.push(Some(value.clone()));
                }

                Instruction::LoadVar(name) => {
                    if let Some(value) = constants.get(name).cloned() {
                        output.push(Instruction::LoadConst(value.clone()));
                        stack.push(Some(value));
                        propagated += 1;
                    } else {
                        output.push(instruction.clone());
                        stack.push(None);
                    }
                }

                Instruction::StoreVar(name) => {
                    let value = stack.pop().flatten();

                    if let Some(value) = value {
                        constants.insert(name.clone(), value);
                    } else {
                        constants.remove(name);
                    }

                    output.push(instruction.clone());
                }

                Instruction::Binary(_) | Instruction::Unary(_) => {
                    // Constant evaluation belongs to Constant Folding.
                    // Preserve the original arithmetic instructions.
                    if matches!(instruction, Instruction::Binary(_)) {
                        stack.pop();
                        stack.pop();
                    } else {
                        stack.pop();
                    }

                    output.push(instruction.clone());
                    stack.push(None);
                }

                Instruction::Call { arg_count, .. } => {
                    for _ in 0..*arg_count {
                        stack.pop();
                    }

                    output.push(instruction.clone());
                    stack.push(None);
                }

                Instruction::Pop => {
                    stack.pop();
                    output.push(instruction.clone());
                }

                Instruction::JumpIfFalse(_) => {
                    stack.pop();
                    output.push(instruction.clone());
                    constants.clear();
                    stack.clear();
                }

                Instruction::Jump(_) | Instruction::Label(_) => {
                    output.push(instruction.clone());
                    constants.clear();
                    stack.clear();
                }

                Instruction::Return => {
                    stack.clear();
                    output.push(instruction.clone());
                }
            }
        }

        *code = output;
        propagated
    }
}

impl Default for ConstantPropagation {
    fn default() -> Self {
        Self::new()
    }
}

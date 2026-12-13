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

                Instruction::Binary(op) => {
                    let right = stack.pop().flatten();
                    let left = stack.pop().flatten();

                    if let (Some(a), Some(b)) = (left, right) {
                        if let Some(result) = Self::calculate(&a, op, &b) {
                            // Replace the two constant loads with one result.
                            if output.len() >= 2 {
                                output.truncate(output.len() - 2);
                            }

                            output.push(Instruction::LoadConst(result.clone()));
                            stack.push(Some(result));
                            continue;
                        }
                    }

                    output.push(instruction.clone());
                    stack.push(None);
                }

                Instruction::Unary(op) => {
                    let value = stack.pop().flatten();

                    if let Some(value) = value {
                        if let Some(result) = Self::unary(op, &value) {
                            output.push(Instruction::LoadConst(result.clone()));
                            stack.push(Some(result));
                            continue;
                        }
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

                // Control-flow boundaries: do not propagate across branches.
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

    fn calculate(
        a: &IRConstant,
        op: &str,
        b: &IRConstant,
    ) -> Option<IRConstant> {
        match (a, b) {
            (IRConstant::Int(x), IRConstant::Int(y)) => {
                let value = match op {
                    "+" => x.checked_add(*y)?,
                    "-" => x.checked_sub(*y)?,
                    "*" => x.checked_mul(*y)?,
                    "/" if *y != 0 && x % y == 0 => x.checked_div(*y)?,
                    "%" if *y != 0 => x.checked_rem(*y)?,
                    _ => return None,
                };
                Some(IRConstant::Int(value))
            }

            (IRConstant::Float(x), IRConstant::Float(y)) => {
                Self::float_calculate(*x, op, *y)
            }

            (IRConstant::Int(x), IRConstant::Float(y)) => {
                Self::float_calculate(*x as f64, op, *y)
            }

            (IRConstant::Float(x), IRConstant::Int(y)) => {
                Self::float_calculate(*x, op, *y as f64)
            }

            _ => None,
        }
    }

    fn float_calculate(x: f64, op: &str, y: f64) -> Option<IRConstant> {
        let result = match op {
            "+" => x + y,
            "-" => x - y,
            "*" => x * y,
            "/" if y != 0.0 => x / y,
            "%" if y != 0.0 => x % y,
            _ => return None,
        };

        if result.is_finite() {
            Some(IRConstant::Float(result))
        } else {
            None
        }
    }

    fn unary(op: &str, value: &IRConstant) -> Option<IRConstant> {
        match (op, value) {
            ("-", IRConstant::Int(v)) => {
                Some(IRConstant::Int(v.checked_neg()?))
            }
            ("-", IRConstant::Float(v)) => {
                Some(IRConstant::Float(-v))
            }
            ("!", IRConstant::Bool(v)) => {
                Some(IRConstant::Bool(!v))
            }
            _ => None,
        }
    }
}

impl Default for ConstantPropagation {
    fn default() -> Self {
        Self::new()
    }
}

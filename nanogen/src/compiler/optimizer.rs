use super::ir::{IRConstant, IRProgram, Instruction};

#[derive(Debug, Clone, PartialEq)]
pub struct OptimizationReport {
    pub folded_operations: usize,
}

pub struct Optimizer;

impl Optimizer {
    pub fn new() -> Self { Self }

    pub fn optimize(&self, program: &mut IRProgram) -> OptimizationReport {
        let mut count = Self::fold_to_fixed_point(&mut program.instructions);

        for function in &mut program.functions {
            count += Self::fold_to_fixed_point(&mut function.instructions);
        }

        OptimizationReport { folded_operations: count }
    }

    fn fold_to_fixed_point(code: &mut Vec<Instruction>) -> usize {
        let mut total = 0;

        loop {
            let folded = Self::fold_once(code);
            total += folded;

            if folded == 0 {
                break;
            }
        }

        total
    }

    fn fold_once(code: &mut Vec<Instruction>) -> usize {
        let mut output = Vec::new();
        let mut count = 0;
        let mut i = 0;

        while i < code.len() {
            if i + 2 < code.len() {
                let left = match &code[i] {
                    Instruction::LoadConst(v) => Some(v.clone()),
                    _ => None,
                };

                let right = match &code[i + 1] {
                    Instruction::LoadConst(v) => Some(v.clone()),
                    _ => None,
                };

                let op = match &code[i + 2] {
                    Instruction::Binary(v) => Some(v.clone()),
                    _ => None,
                };

                if let (Some(a), Some(b), Some(op)) = (left, right, op) {
                    if let Some(value) = Self::calculate(&a, &op, &b) {
                        output.push(Instruction::LoadConst(value));
                        count += 1;
                        i += 3;
                        continue;
                    }
                }
            }

            output.push(code[i].clone());
            i += 1;
        }

        *code = output;
        count
    }

    fn calculate(a: &IRConstant, op: &str, b: &IRConstant) -> Option<IRConstant> {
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
                Self::float_calc(*x, op, *y)
            }

            (IRConstant::Int(x), IRConstant::Float(y)) => {
                Self::float_calc(*x as f64, op, *y)
            }

            (IRConstant::Float(x), IRConstant::Int(y)) => {
                Self::float_calc(*x, op, *y as f64)
            }

            _ => None,
        }
    }

    fn float_calc(x: f64, op: &str, y: f64) -> Option<IRConstant> {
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
}

impl Default for Optimizer {
    fn default() -> Self { Self::new() }
}

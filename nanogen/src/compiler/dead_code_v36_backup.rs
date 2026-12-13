use std::collections::HashSet;

use super::ir::{IRProgram, Instruction};

#[derive(Debug, Clone, PartialEq)]
pub struct DeadCodeReport {
    pub removed_assignments: usize,
}

pub struct DeadCodeElimination;

impl DeadCodeElimination {
    pub fn new() -> Self {
        Self
    }

    pub fn optimize(&self, program: &mut IRProgram) -> DeadCodeReport {
        let mut removed = Self::process(&mut program.instructions);

        for function in &mut program.functions {
            removed += Self::process(&mut function.instructions);
        }

        DeadCodeReport {
            removed_assignments: removed,
        }
    }

    fn process(code: &mut Vec<Instruction>) -> usize {
        // V0.1 deliberately avoids modifying control-flow regions.
        if code.iter().any(|instruction| {
            matches!(
                instruction,
                Instruction::Jump(_)
                    | Instruction::JumpIfFalse(_)
                    | Instruction::Label(_)
            )
        }) {
            return 0;
        }

        let mut live = HashSet::<String>::new();
        let mut keep = vec![true; code.len()];
        let mut removed = 0;

        for i in (0..code.len()).rev() {
            match &code[i] {
                Instruction::LoadVar(name) => {
                    live.insert(name.clone());
                }

                Instruction::StoreVar(name) => {
                    if live.contains(name) {
                        live.remove(name);
                    } else if i > 0
                        && matches!(code[i - 1], Instruction::LoadConst(_))
                    {
                        // Remove only a simple literal assignment.
                        // Never remove calls or complex expressions.
                        keep[i] = false;
                        keep[i - 1] = false;
                        removed += 1;
                    }
                }

                // Calls and other instructions are retained.
                _ => {}
            }
        }

        let mut index = 0;
        code.retain(|_| {
            let should_keep = keep[index];
            index += 1;
            should_keep
        });

        removed
    }
}

impl Default for DeadCodeElimination {
    fn default() -> Self {
        Self::new()
    }
}

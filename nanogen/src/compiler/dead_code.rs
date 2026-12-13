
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
        let mut removed = 0;

        for function in &mut program.functions {
            removed += Self::process(&mut function.instructions);
        }

        removed += Self::process(&mut program.instructions);

        DeadCodeReport {
            removed_assignments: removed,
        }
    }

    fn process(_code: &mut Vec<Instruction>) -> usize {
        // Conservative mode: preserve all instructions.
        0
    }
}

impl Default for DeadCodeElimination {
    fn default() -> Self {
        Self::new()
    }
}

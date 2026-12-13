use super::dead_code::{DeadCodeElimination, DeadCodeReport};
use super::ir::IRProgram;
use super::optimizer::{OptimizationReport, Optimizer};
use super::propagation::{ConstantPropagation, PropagationReport};

#[derive(Debug, Clone, PartialEq)]
pub struct PipelineReport {
    pub propagation: PropagationReport,
    pub folding: OptimizationReport,
    pub dead_code: DeadCodeReport,
}

pub struct OptimizationPipeline {
    propagation: ConstantPropagation,
    folding: Optimizer,
    dead_code: DeadCodeElimination,
}

impl OptimizationPipeline {
    pub fn new() -> Self {
        Self {
            propagation: ConstantPropagation::new(),
            folding: Optimizer::new(),
            dead_code: DeadCodeElimination::new(),
        }
    }

    pub fn optimize(&self, program: &mut IRProgram) -> PipelineReport {
        let propagation = self.propagation.optimize(program);
        let folding = self.folding.optimize(program);
        let dead_code = self.dead_code.optimize(program);

        PipelineReport {
            propagation,
            folding,
            dead_code,
        }
    }
}

impl Default for OptimizationPipeline {
    fn default() -> Self {
        Self::new()
    }
}

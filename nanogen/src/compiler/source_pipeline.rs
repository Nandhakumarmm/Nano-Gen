
use crate::lexer::{tokenize, Token};
use crate::parser::{Parser, Stmt};

use super::backend::block_aware::{
    BlockAwareBackendResult,
    BlockAwareX86_64Backend,
};

use super::ir::IRProgram;
use super::pipeline::{
    OptimizationPipeline,
    PipelineReport,
};
use super::validator::{
    IRValidator,
    ValidationReport,
};
use super::Compiler;

#[derive(Debug, Clone)]
pub struct SourceCompilation {
    pub tokens: Vec<Token>,
    pub statements: Vec<Stmt>,
    pub ir: IRProgram,
    pub optimization: PipelineReport,
    pub validation: ValidationReport,
    pub backend: BlockAwareBackendResult,
}

pub fn compile_source_to_assembly(
    source: &str,
    registers: &[&str],
) -> Result<SourceCompilation, String> {

    // Stage 1: Lexical analysis
    let tokens = tokenize(source)
        .map_err(|e| format!("Lexer error: {e}"))?;

    // Stage 2: Parsing
    let mut parser = Parser::new(tokens.clone());

    let statements = parser.parse()
        .map_err(|e| format!("Parser error: {e}"))?;

    // Stage 3: AST -> IR
    let mut compiler = Compiler::new();

    let mut ir = compiler.compile(&statements)
        .map_err(|e| format!("IR compilation error: {e}"))?;

    // Stage 4: Validate generated IR
    let validator = IRValidator::new();

    let initial_validation = validator.validate(&ir);

    if !initial_validation.valid {
        let errors = initial_validation.errors
            .iter()
            .map(|e| format!("{}: {}", e.location, e.message))
            .collect::<Vec<_>>()
            .join("\n");

        return Err(format!("Initial IR validation failed:\n{errors}"));
    }

    // Stage 5: Optimization
    let optimization_pipeline = OptimizationPipeline::new();
    let optimization = optimization_pipeline.optimize(&mut ir);

    // Stage 6: Validate optimized IR
    let validation = validator.validate(&ir);

    if !validation.valid {
        let errors = validation.errors
            .iter()
            .map(|e| format!("{}: {}", e.location, e.message))
            .collect::<Vec<_>>()
            .join("\n");

        return Err(format!("Optimized IR validation failed:\n{errors}"));
    }

    // Stage 7: Native x86-64 assembly generation
    let backend = BlockAwareX86_64Backend::new()
        .emit_assembly(&ir, registers)
        .map_err(|e| format!("Backend error: {e}"))?;

    Ok(SourceCompilation {
        tokens,
        statements,
        ir,
        optimization,
        validation,
        backend,
    })
}

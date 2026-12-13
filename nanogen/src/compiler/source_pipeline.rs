use crate::lexer::{tokenize_with_diagnostics, Token};
use crate::parser::{Parser, Stmt};

use super::diagnostics::{
    Diagnostic,
    DiagnosticEngine,
    DiagnosticLevel,
};

use super::backend::block_aware::{
    BlockAwareBackendResult,
    BlockAwareX86_64Backend,
};

use super::semantic::SemanticAnalyzer;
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

/// Compile source with structured diagnostics.
/// Each stage stops immediately when it reports errors.
pub fn compile_source_with_diagnostics(
    source: &str,
    file: &str,
    registers: &[&str],
) -> Result<SourceCompilation, DiagnosticEngine> {

    // Stage 1: Lexer
    let lexed = tokenize_with_diagnostics(source, file);

    if lexed.diagnostics.has_errors() {
        return Err(lexed.diagnostics);
    }

    let tokens = lexed.tokens;

    // Stage 2: Parser
    let mut parser = Parser::with_file(tokens.clone(), file);
    let parsed = parser.parse_with_diagnostics();

    if parsed.diagnostics.has_errors() {
        return Err(parsed.diagnostics);
    }

    let statements = parsed.statements;

    // Stage 3: Semantic Analysis
    SemanticAnalyzer::new()
        .analyze(&statements)?;

    // Stage 4: AST -> IR
    let mut compiler = Compiler::new();

    let mut ir = compiler.compile(&statements).map_err(|error| {
        let mut diagnostics = DiagnosticEngine::new();
        diagnostics.emit(
            Diagnostic::new(
                DiagnosticLevel::Error,
                "C001",
                format!("IR compilation error: {}", error),
            ),
        );
        diagnostics
    })?;

    // Stage 5: Initial IR validation
    let validator = IRValidator::new();
    let initial_validation = validator.validate(&ir);

    if !initial_validation.valid {
        let mut diagnostics = DiagnosticEngine::new();

        for error in &initial_validation.errors {
            diagnostics.emit(
                Diagnostic::new(
                    DiagnosticLevel::Error,
                    "C002",
                    format!("IR validation: {}", error.message),
                )
                .with_note(format!("IR location: {}", error.location)),
            );
        }

        return Err(diagnostics);
    }

    // Stage 6: Optimization
    let optimization_pipeline = OptimizationPipeline::new();
    let optimization = optimization_pipeline.optimize(&mut ir);

    // Stage 7: Optimized IR validation
    let validation = validator.validate(&ir);

    if !validation.valid {
        let mut diagnostics = DiagnosticEngine::new();

        for error in &validation.errors {
            diagnostics.emit(
                Diagnostic::new(
                    DiagnosticLevel::Error,
                    "C003",
                    format!("Optimized IR validation: {}", error.message),
                )
                .with_note(format!("IR location: {}", error.location)),
            );
        }

        return Err(diagnostics);
    }

    // Stage 8: Native x86-64 assembly generation
    let backend = BlockAwareX86_64Backend::new()
        .emit_assembly(&ir, registers)
        .map_err(|error| {
            let mut diagnostics = DiagnosticEngine::new();
            diagnostics.emit(
                Diagnostic::new(
                    DiagnosticLevel::Error,
                    "C004",
                    format!("Backend error: {}", error),
                ),
            );
            diagnostics
        })?;

    Ok(SourceCompilation {
        tokens,
        statements,
        ir,
        optimization,
        validation,
        backend,
    })
}

/// Backward-compatible API.
pub fn compile_source_to_assembly(
    source: &str,
    registers: &[&str],
) -> Result<SourceCompilation, String> {
    compile_source_with_diagnostics(source, "<source>", registers)
        .map_err(|diagnostics| diagnostics.render())
}

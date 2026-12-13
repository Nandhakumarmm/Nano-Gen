use crate::compiler::diagnostics::DiagnosticEngine;
use crate::lexer::tokenize_with_diagnostics;
use crate::parser::{Parser, Stmt};

/// Runs lexical analysis followed by syntax analysis.
/// Any errors stop the pipeline before the next stage.
pub fn analyze_source(
    source: &str,
    file: &str,
) -> Result<Vec<Stmt>, DiagnosticEngine> {

    // Stage 1: Lexer
    let lexed = tokenize_with_diagnostics(source, file);

    if lexed.diagnostics.has_errors() {
        return Err(lexed.diagnostics);
    }

    // Stage 2: Parser runs only when Lexer succeeds.
    let mut parser = Parser::with_file(lexed.tokens, file);
    let parsed = parser.parse_with_diagnostics();

    if parsed.diagnostics.has_errors() {
        return Err(parsed.diagnostics);
    }

    // Only valid AST reaches the next compiler stage.
    Ok(parsed.statements)
}

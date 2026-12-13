use nanogen::lexer::tokenize_with_diagnostics;
use nanogen::parser::Parser;

#[test]
fn detects_multiple_syntax_errors() {
    let source = "A =\nB = * 10\nC = +";

    let lexed = tokenize_with_diagnostics(source, "main.nano");
    assert!(!lexed.diagnostics.has_errors());

    let mut parser = Parser::with_file(lexed.tokens, "main.nano");
    let result = parser.parse_with_diagnostics();

    assert!(result.diagnostics.error_count() >= 2);
}

#[test]
fn continues_after_syntax_error() {
    let source = "A =\nB = 20";

    let lexed = tokenize_with_diagnostics(source, "main.nano");
    let mut parser = Parser::with_file(lexed.tokens, "main.nano");

    let result = parser.parse_with_diagnostics();

    assert!(result.diagnostics.has_errors());
    assert!(!result.statements.is_empty());
}

#[test]
fn valid_program_has_no_parser_errors() {
    let source = "A = 10\nB = A + 20";

    let lexed = tokenize_with_diagnostics(source, "main.nano");
    let mut parser = Parser::with_file(lexed.tokens, "main.nano");

    let result = parser.parse_with_diagnostics();

    assert!(!result.diagnostics.has_errors());
    assert_eq!(result.statements.len(), 2);
}

#[test]
fn detects_missing_closing_brace() {
    let source = "if true {\nA = 10";

    let lexed = tokenize_with_diagnostics(source, "main.nano");
    let mut parser = Parser::with_file(lexed.tokens, "main.nano");

    let result = parser.parse_with_diagnostics();

    assert!(result.diagnostics.has_errors());
}

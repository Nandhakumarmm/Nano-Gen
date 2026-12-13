use nanogen::compiler::source_diagnostics::analyze_source;

#[test]
fn lexer_error_stops_parser_stage() {
    let source = "A = @\nB = *";

    let result = analyze_source(source, "main.nano");

    let diagnostics = result.unwrap_err();
    let output = diagnostics.render();

    assert!(output.contains("L006"));
    assert!(!output.contains("P001"));
}

#[test]
fn parser_error_stops_ast_output() {
    let source = "A =\nB = * 10";

    let result = analyze_source(source, "main.nano");

    assert!(result.is_err());

    let diagnostics = result.unwrap_err();
    assert!(diagnostics.has_errors());
    assert!(diagnostics.render().contains("P001"));
}

#[test]
fn valid_source_returns_ast() {
    let source = "A = 10\nB = A + 20";

    let result = analyze_source(source, "main.nano");

    assert!(result.is_ok());
    assert_eq!(result.unwrap().len(), 2);
}

#[test]
fn multiple_lexer_errors_stop_pipeline() {
    let source = "A = @\nB = $\nC = 30";

    let result = analyze_source(source, "main.nano");

    let diagnostics = result.unwrap_err();

    assert_eq!(diagnostics.error_count(), 2);
    assert!(!diagnostics.render().contains("P001"));
}

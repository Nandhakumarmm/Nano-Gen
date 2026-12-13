use nanogen::compiler::source_pipeline::{
    compile_source_with_diagnostics,
};

#[test]
fn lexer_error_stops_source_compilation() {
    let result = compile_source_with_diagnostics(
        "A = @\nB = 20",
        "main.nano",
        &["r8", "r9"],
    );

    let diagnostics = result.unwrap_err();
    let output = diagnostics.render();

    assert!(output.contains("L006"));
    assert!(!output.contains("P001"));
    assert!(!output.contains("C001"));
    assert!(!output.contains("C004"));
}

#[test]
fn parser_error_stops_ir_and_backend_stages() {
    let result = compile_source_with_diagnostics(
        "A =\nB = 20",
        "main.nano",
        &["r8", "r9"],
    );

    let diagnostics = result.unwrap_err();
    let output = diagnostics.render();

    assert!(output.contains("P001"));
    assert!(!output.contains("C001"));
    assert!(!output.contains("C004"));
}

#[test]
fn valid_source_reaches_native_backend() {
    let result = compile_source_with_diagnostics(
        "A = 10\nB = A + 20",
        "main.nano",
        &["r8", "r9"],
    );

    let compilation = result.expect("Valid source should compile");

    assert!(compilation.validation.valid);
    assert!(!compilation.backend.assembly.is_empty());
}

use nanogen::lexer::{tokenize_with_diagnostics, Token};

#[test]
fn detects_multiple_invalid_characters() {
    let result = tokenize_with_diagnostics(
        "A = 10\nB = @ + 20\nC = $ + 30",
        "main.nano",
    );

    assert_eq!(result.diagnostics.error_count(), 2);
    assert!(result.diagnostics.render().contains("L006"));
}

#[test]
fn reports_exact_source_locations() {
    let result = tokenize_with_diagnostics(
        "A = 10\nB = @",
        "main.nano",
    );

    let diagnostic = &result.diagnostics.diagnostics()[0];

    let location = diagnostic.location.as_ref().unwrap();

    assert_eq!(location.line, 2);
    assert_eq!(location.column, 5);
}

#[test]
fn continues_tokenization_after_invalid_character() {
    let result = tokenize_with_diagnostics(
        "A = 10\nB = @ + 20\nC = 30",
        "main.nano",
    );

    assert!(result.diagnostics.has_errors());

    assert!(result.tokens.iter().any(
        |token| matches!(token, Token::Identifier(name) if name == "C")
    ));

    assert!(result.tokens.iter().any(
        |token| matches!(token, Token::Number(value) if value == "30")
    ));
}

#[test]
fn preserves_valid_tokenization() {
    let result = tokenize_with_diagnostics(
        "A = 10\nB = A + 20",
        "main.nano",
    );

    assert!(!result.diagnostics.has_errors());
    assert!(result.tokens.iter().any(
        |token| matches!(token, Token::Identifier(name) if name == "A")
    ));
}

#[test]
fn backward_compatible_tokenize_api() {
    let result = nanogen::lexer::tokenize("A = 10");

    assert!(result.is_ok());
}

use nanogen::compiler::semantic::SemanticAnalyzer;
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn analyze(source: &str) -> Result<(), String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(tokens);
    let statements = parser.parse()?;

    SemanticAnalyzer::new()
        .analyze(&statements)
        .map_err(|diagnostics| diagnostics.render())
}

#[test]
fn global_variable_accessible_inside_function() {
    let source = r#"
A = 100

func Calculate() {
    B = A + 20
    print(B)
}
"#;

    assert!(analyze(source).is_ok());
}

#[test]
fn function_variable_reusable_inside_function() {
    let source = r#"
func Calculate() {
    B = 200

    if true {
        C = 300
        print(B)
    }

    print(B)
    print(C)
}
"#;

    assert!(analyze(source).is_ok());
}

#[test]
fn function_variable_not_accessible_outside() {
    let source = r#"
func Calculate() {
    B = 200
}

print(B)
"#;

    let error = analyze(source).unwrap_err();
    assert!(error.contains("S001"));
}

#[test]
fn detects_undefined_variable() {
    let source = "print(UNKNOWN)";

    let error = analyze(source).unwrap_err();
    assert!(error.contains("S001"));
}

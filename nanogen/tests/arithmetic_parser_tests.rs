use nanogen::lexer::tokenize;
use nanogen::parser::{Expr, Parser, Stmt};

fn parse_expression(source: &str) -> Expr {
    let tokens = tokenize(source).expect("Tokenization failed");
    let mut parser = Parser::new(tokens);
    let statements = parser.parse().expect("Parsing failed");

    match statements.into_iter().next().expect("No statement") {
        Stmt::Assignment { value, .. } => value,
        _ => panic!("Expected assignment"),
    }
}

fn assert_binary(expr: &Expr, expected_op: &str) {
    match expr {
        Expr::Binary { op, .. } => assert_eq!(op, expected_op),
        _ => panic!("Expected binary expression with operator {expected_op}"),
    }
}

#[test]
fn exponentiation_is_right_associative() {
    let expr = parse_expression("result = 2 ** 3 ** 2");

    match &expr {
        Expr::Binary { op, right, .. } => {
            assert_eq!(op, "**");
            assert_binary(right, "**");
        }
        _ => panic!("Expected exponentiation expression"),
    }
}

#[test]
fn multiplication_has_higher_precedence_than_addition() {
    let expr = parse_expression("result = 2 + 3 * 4");

    match &expr {
        Expr::Binary { op, right, .. } => {
            assert_eq!(op, "+");
            assert_binary(right, "*");
        }
        _ => panic!("Expected addition expression"),
    }
}

#[test]
fn parentheses_override_precedence() {
    let expr = parse_expression("result = (2 + 3) * 4");

    match &expr {
        Expr::Binary { op, left, .. } => {
            assert_eq!(op, "*");
            assert_binary(left, "+");
        }
        _ => panic!("Expected multiplication expression"),
    }
}

#[test]
fn floor_division_is_recognized() {
    let expr = parse_expression("result = 20 // 3");
    assert_binary(&expr, "//");
}

#[test]
fn modulo_is_recognized() {
    let expr = parse_expression("result = 10 % 3");
    assert_binary(&expr, "%");
}

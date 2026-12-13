use crate::compiler::diagnostics::{
    Diagnostic,
    DiagnosticEngine,
    DiagnosticLevel,
    SourceLocation,
};

#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    Identifier(String),
    Number(String),
    String(String),
    Keyword(String),

    Assign,
    Equal,
    NotEqual,
    Greater,
    Less,
    GreaterEqual,
    LessEqual,

    Plus,
    Minus,
    Star,
    Slash,
    Percent,

    Power,
    FloorDivide,

    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    PercentAssign,
    PowerAssign,
    FloorDivideAssign,

    Increment,
    Decrement,

    And,
    Or,
    Not,

    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,

    Newline,
    Semicolon,
    Eof,
}

fn is_keyword(name: &str) -> bool {
    matches!(
        name,
        "func" | "return" | "if" | "else" |
        "for" | "in" | "true" | "false" | "none" |
        "global" | "nonlocal"
    )
}

pub struct LexResult {
    pub tokens: Vec<Token>,
    pub diagnostics: DiagnosticEngine,
}

pub fn tokenize_with_diagnostics(source: &str, file: &str) -> LexResult {
    let mut tokens = Vec::new();
    let mut diagnostics = DiagnosticEngine::new();

    let mut chars = source.chars().peekable();

    let mut line = 1usize;
    let mut column = 1usize;

    while let Some(&ch) = chars.peek() {
        let start_column = column;

        match ch {
            ' ' | '\t' | '\r' => {
                chars.next();
                column += 1;
            }

            '\n' => {
                chars.next();
                tokens.push(Token::Newline);
                line += 1;
                column = 1;
            }

            '#' => {
                while let Some(c) = chars.next() {
                    if c == '\n' {
                        tokens.push(Token::Newline);
                        line += 1;
                        column = 1;
                        break;
                    }
                    column += 1;
                }
            }

            ';' => {
                chars.next();
                column += 1;
                tokens.push(Token::Semicolon);
            }

            '=' => {
                chars.next();
                column += 1;

                if chars.peek() == Some(&'=') {
                    chars.next();
                    column += 1;
                    tokens.push(Token::Equal);
                } else {
                    tokens.push(Token::Assign);
                }
            }

            '!' => {
                chars.next();
                column += 1;

                if chars.peek() == Some(&'=') {
                    chars.next();
                    column += 1;
                    tokens.push(Token::NotEqual);
                } else {
                    tokens.push(Token::Not);
                }
            }

            '>' => {
                chars.next();
                column += 1;

                if chars.peek() == Some(&'=') {
                    chars.next();
                    column += 1;
                    tokens.push(Token::GreaterEqual);
                } else {
                    tokens.push(Token::Greater);
                }
            }

            '<' => {
                chars.next();
                column += 1;

                if chars.peek() == Some(&'=') {
                    chars.next();
                    column += 1;
                    tokens.push(Token::LessEqual);
                } else {
                    tokens.push(Token::Less);
                }
            }

            '&' | '|' => {
                let operator = chars.next().unwrap();
                column += 1;

                if chars.peek() == Some(&operator) {
                    chars.next();
                    column += 1;

                    if operator == '&' {
                        tokens.push(Token::And);
                    } else {
                        tokens.push(Token::Or);
                    }
                } else {
                    let expected = if operator == '&' { "&&" } else { "||" };

                    diagnostics.emit(
                        Diagnostic::new(
                            DiagnosticLevel::Error,
                            "L001",
                            format!("Expected {}", expected),
                        )
                        .with_location(SourceLocation::new(
                            file, line, start_column,
                        )),
                    );
                }
            }

            '+' => {
                chars.next(); column += 1;
                if chars.peek() == Some(&'=') {
                    chars.next(); column += 1;
                    tokens.push(Token::PlusAssign);
                } else {
                    tokens.push(Token::Plus);
                }
            }
            '-' => {
                chars.next(); column += 1;
                if chars.peek() == Some(&'=') {
                    chars.next(); column += 1;
                    tokens.push(Token::MinusAssign);
                } else {
                    tokens.push(Token::Minus);
                }
            }
            '*' => {
                chars.next(); column += 1;
                if chars.peek() == Some(&'*') {
                    chars.next(); column += 1;
                    if chars.peek() == Some(&'=') {
                        chars.next(); column += 1;
                        tokens.push(Token::PowerAssign);
                    } else {
                        tokens.push(Token::Power);
                    }
                } else if chars.peek() == Some(&'=') {
                    chars.next(); column += 1;
                    tokens.push(Token::StarAssign);
                } else {
                    tokens.push(Token::Star);
                }
            }
            '/' => {
                chars.next(); column += 1;
                if chars.peek() == Some(&'/') {
                    chars.next(); column += 1;
                    if chars.peek() == Some(&'=') {
                        chars.next(); column += 1;
                        tokens.push(Token::FloorDivideAssign);
                    } else {
                        tokens.push(Token::FloorDivide);
                    }
                } else if chars.peek() == Some(&'=') {
                    chars.next(); column += 1;
                    tokens.push(Token::SlashAssign);
                } else {
                    tokens.push(Token::Slash);
                }
            }
            '%' => {
                chars.next(); column += 1;
                if chars.peek() == Some(&'=') {
                    chars.next(); column += 1;
                    tokens.push(Token::PercentAssign);
                } else {
                    tokens.push(Token::Percent);
                }
            }

            '(' => { chars.next(); column += 1; tokens.push(Token::LParen); }
            ')' => { chars.next(); column += 1; tokens.push(Token::RParen); }
            '{' => { chars.next(); column += 1; tokens.push(Token::LBrace); }
            '}' => { chars.next(); column += 1; tokens.push(Token::RBrace); }
            ',' => { chars.next(); column += 1; tokens.push(Token::Comma); }

            '"' | '\'' => {
                let quote = chars.next().unwrap();
                column += 1;

                let mut value = String::new();
                let mut closed = false;

                while let Some(c) = chars.next() {
                    if c == quote {
                        column += 1;
                        closed = true;
                        break;
                    }

                    if c == '\n' {
                        diagnostics.emit(
                            Diagnostic::new(
                                DiagnosticLevel::Error,
                                "L002",
                                "Unterminated string literal",
                            )
                            .with_location(SourceLocation::new(
                                file, line, start_column,
                            )),
                        );

                        line += 1;
                        column = 1;
                        break;
                    }

                    if c == '\\' {
                        column += 1;

                        match chars.next() {
                            Some('n') => { value.push('\n'); column += 1; }
                            Some('t') => { value.push('\t'); column += 1; }
                            Some('r') => { value.push('\r'); column += 1; }
                            Some('\\') => { value.push('\\'); column += 1; }
                            Some('"') => { value.push('"'); column += 1; }
                            Some('\'') => { value.push('\''); column += 1; }

                            Some(other) => {
                                column += 1;
                                diagnostics.emit(
                                    Diagnostic::new(
                                        DiagnosticLevel::Error,
                                        "L003",
                                        format!("Invalid escape sequence: \\{}", other),
                                    )
                                    .with_location(SourceLocation::new(
                                        file, line, column - 1,
                                    )),
                                );
                            }

                            None => {
                                diagnostics.emit(
                                    Diagnostic::new(
                                        DiagnosticLevel::Error,
                                        "L004",
                                        "Incomplete escape sequence",
                                    )
                                    .with_location(SourceLocation::new(
                                        file, line, column,
                                    )),
                                );
                                break;
                            }
                        }
                    } else {
                        value.push(c);
                        column += 1;
                    }
                }

                if !closed && !diagnostics.has_errors() {
                    diagnostics.emit(
                        Diagnostic::new(
                            DiagnosticLevel::Error,
                            "L002",
                            "Unterminated string literal",
                        )
                        .with_location(SourceLocation::new(
                            file, line, start_column,
                        )),
                    );
                }

                if closed {
                    tokens.push(Token::String(value));
                }
            }

            '0'..='9' => {
                let mut number = String::new();
                let mut has_dot = false;

                while let Some(&c) = chars.peek() {
                    if c.is_ascii_digit() {
                        number.push(c);
                        chars.next();
                        column += 1;
                    } else if c == '.' && !has_dot {
                        has_dot = true;
                        number.push(c);
                        chars.next();
                        column += 1;
                    } else {
                        break;
                    }
                }

                if number.ends_with('.') {
                    diagnostics.emit(
                        Diagnostic::new(
                            DiagnosticLevel::Error,
                            "L005",
                            format!("Invalid number: {}", number),
                        )
                        .with_location(SourceLocation::new(
                            file, line, start_column,
                        )),
                    );
                } else {
                    tokens.push(Token::Number(number));
                }
            }

            c if unicode_ident::is_xid_start(c) || c == '_' => {
                let mut name = String::new();

                while let Some(&c) = chars.peek() {
                    if unicode_ident::is_xid_continue(c) || c == '_' {
                        name.push(c);
                        chars.next();
                        column += 1;
                    } else {
                        break;
                    }
                }

                if is_keyword(&name) {
                    tokens.push(Token::Keyword(name));
                } else {
                    tokens.push(Token::Identifier(name));
                }
            }

            _ => {
                chars.next();
                column += 1;

                diagnostics.emit(
                    Diagnostic::new(
                        DiagnosticLevel::Error,
                        "L006",
                        format!(
                            "Unexpected character: '{}' (U+{:04X})",
                            ch, ch as u32
                        ),
                    )
                    .with_location(SourceLocation::new(
                        file, line, start_column,
                    )),
                );
            }
        }
    }

    tokens.push(Token::Eof);

    LexResult {
        tokens,
        diagnostics,
    }
}

// Backward-compatible API.
pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let result = tokenize_with_diagnostics(source, "<source>");

    if result.diagnostics.has_errors() {
        return Err(result.diagnostics.render());
    }

    Ok(result.tokens)
}

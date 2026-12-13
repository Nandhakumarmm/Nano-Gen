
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
        "for" | "in" | "true" | "false" | "none"
    )
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = source.chars().peekable();

    while let Some(&ch) = chars.peek() {
        match ch {
            ' ' | '\t' | '\r' => {
                chars.next();
            }

            '\n' => {
                chars.next();
                tokens.push(Token::Newline);
            }

            '#' => {
                // Ignore comment until newline
                while let Some(c) = chars.next() {
                    if c == '\n' {
                        tokens.push(Token::Newline);
                        break;
                    }
                }
            }

            ';' => {
                chars.next();
                tokens.push(Token::Semicolon);
            }

            '=' => {
                chars.next();
                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::Equal);
                } else {
                    tokens.push(Token::Assign);
                }
            }

            '!' => {
                chars.next();
                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::NotEqual);
                } else {
                    tokens.push(Token::Not);
                }
            }

            '>' => {
                chars.next();
                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::GreaterEqual);
                } else {
                    tokens.push(Token::Greater);
                }
            }

            '<' => {
                chars.next();
                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::LessEqual);
                } else {
                    tokens.push(Token::Less);
                }
            }

            '&' => {
                chars.next();
                if chars.next() == Some('&') {
                    tokens.push(Token::And);
                } else {
                    return Err("Expected &&".to_string());
                }
            }

            '|' => {
                chars.next();
                if chars.next() == Some('|') {
                    tokens.push(Token::Or);
                } else {
                    return Err("Expected ||".to_string());
                }
            }

            '+' => { chars.next(); tokens.push(Token::Plus); }
            '-' => { chars.next(); tokens.push(Token::Minus); }
            '*' => { chars.next(); tokens.push(Token::Star); }
            '/' => { chars.next(); tokens.push(Token::Slash); }
            '%' => { chars.next(); tokens.push(Token::Percent); }

            '(' => { chars.next(); tokens.push(Token::LParen); }
            ')' => { chars.next(); tokens.push(Token::RParen); }
            '{' => { chars.next(); tokens.push(Token::LBrace); }
            '}' => { chars.next(); tokens.push(Token::RBrace); }
            ',' => { chars.next(); tokens.push(Token::Comma); }

            '"' | '\'' => {
                let quote = chars.next().unwrap();
                let mut value = String::new();
                let mut closed = false;

                while let Some(c) = chars.next() {
                    if c == quote {
                        closed = true;
                        break;
                    }

                    if c == '\n' {
                        return Err("Unterminated string literal".to_string());
                    }

                    if c == '\\' {
                        match chars.next() {
                            Some('n') => value.push('\n'),
                            Some('t') => value.push('\t'),
                            Some('r') => value.push('\r'),
                            Some('\\') => value.push('\\'),
                            Some('"') => value.push('"'),
                            Some('\'') => value.push('\''),
                            Some(other) => {
                                return Err(format!(
                                    "Invalid escape sequence: \\{}", other
                                ));
                            }
                            None => {
                                return Err("Incomplete escape sequence".to_string());
                            }
                        }
                    } else {
                        value.push(c);
                    }
                }

                if !closed {
                    return Err("Unterminated string literal".to_string());
                }

                tokens.push(Token::String(value));
            }

            '0'..='9' => {
                let mut number = String::new();
                let mut has_dot = false;

                while let Some(&c) = chars.peek() {
                    if c.is_ascii_digit() {
                        number.push(c);
                        chars.next();
                    } else if c == '.' && !has_dot {
                        has_dot = true;
                        number.push(c);
                        chars.next();
                    } else {
                        break;
                    }
                }

                if number.ends_with('.') {
                    return Err(format!("Invalid number: {}", number));
                }

                tokens.push(Token::Number(number));
            }

            c if unicode_ident::is_xid_start(c) || c == '_' => {
                let mut name = String::new();

                while let Some(&c) = chars.peek() {
                    if unicode_ident::is_xid_continue(c) || c == '_' {
                        name.push(c);
                        chars.next();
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
                return Err(format!(
                    "Unexpected character: '{}' (U+{:04X})",
                    ch, ch as u32
                ));
            }
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

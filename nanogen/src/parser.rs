
use crate::lexer::Token;

#[derive(Debug, Clone)]
pub enum Expr {
    Number(String),
    String(String),
    Identifier(String),
    Boolean(bool),
    None,
    Unary {
        op: String,
        value: Box<Expr>,
    },
    Binary {
        left: Box<Expr>,
        op: String,
        right: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Assignment {
        name: String,
        value: Expr,
    },
    Expression(Expr),
    If {
        condition: Expr,
        body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    Function {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
}

pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.position.min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();

        if !matches!(token, Token::Eof) {
            self.position += 1;
        }

        token
    }

    fn skip_separators(&mut self) {
        while matches!(
            self.current(),
            Token::Newline | Token::Semicolon
        ) {
            self.advance();
        }
    }

    fn expect(
        &mut self,
        expected: Token,
    ) -> Result<(), String> {
        if *self.current() == expected {
            self.advance();
            Ok(())
        } else {
            Err(format!(
                "Expected {:?}, found {:?}",
                expected,
                self.current()
            ))
        }
    }

    fn identifier(&mut self) -> Result<String, String> {
        match self.advance() {
            Token::Identifier(name) => Ok(name),
            token => Err(format!(
                "Expected identifier, found {:?}",
                token
            )),
        }
    }

    pub fn parse(&mut self) -> Result<Vec<Stmt>, String> {
        let mut statements = Vec::new();

        self.skip_separators();

        while !matches!(self.current(), Token::Eof) {
            statements.push(self.parse_statement()?);
            self.skip_separators();
        }

        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Stmt, String> {
        match self.current() {
            Token::Keyword(word) if word == "if" => {
                self.parse_if()
            }

            Token::Keyword(word) if word == "func" => {
                self.parse_function()
            }

            Token::Keyword(word) if word == "return" => {
                self.advance();

                if matches!(
                    self.current(),
                    Token::Newline
                    | Token::Semicolon
                    | Token::RBrace
                    | Token::Eof
                ) {
                    Ok(Stmt::Return(None))
                } else {
                    Ok(Stmt::Return(Some(self.parse_expression(0)?)))
                }
            }

            Token::Identifier(_) => {
                if let (
                    Token::Identifier(name),
                    Some(Token::Assign)
                ) = (
                    self.current().clone(),
                    self.tokens.get(self.position + 1)
                ) {
                    let name = name;
                    self.advance();
                    self.advance();

                    let value = self.parse_expression(0)?;

                    Ok(Stmt::Assignment {
                        name,
                        value,
                    })
                } else {
                    Ok(Stmt::Expression(
                        self.parse_expression(0)?
                    ))
                }
            }

            _ => {
                Ok(Stmt::Expression(
                    self.parse_expression(0)?
                ))
            }
        }
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(Token::LBrace)?;

        let mut body = Vec::new();
        self.skip_separators();

        while !matches!(
            self.current(),
            Token::RBrace | Token::Eof
        ) {
            body.push(self.parse_statement()?);
            self.skip_separators();
        }

        self.expect(Token::RBrace)?;

        Ok(body)
    }

    fn parse_if(&mut self) -> Result<Stmt, String> {
        self.advance();

        let condition = self.parse_expression(0)?;
        let body = self.parse_block()?;

        let else_body = match self.current() {
            Token::Keyword(word) if word == "else" => {
                self.advance();
                self.parse_block()?
            }

            _ => Vec::new(),
        };

        Ok(Stmt::If {
            condition,
            body,
            else_body,
        })
    }

    fn parse_function(&mut self) -> Result<Stmt, String> {
        self.advance();

        let name = self.identifier()?;

        self.expect(Token::LParen)?;

        let mut params = Vec::new();

        while !matches!(self.current(), Token::RParen) {
            params.push(self.identifier()?);

            if matches!(self.current(), Token::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        self.expect(Token::RParen)?;

        let body = self.parse_block()?;

        Ok(Stmt::Function {
            name,
            params,
            body,
        })
    }

    fn precedence(token: &Token) -> Option<u8> {
        match token {
            Token::Or => Some(1),
            Token::And => Some(2),

            Token::Equal
            | Token::NotEqual
            | Token::Greater
            | Token::Less
            | Token::GreaterEqual
            | Token::LessEqual => Some(3),

            Token::Plus | Token::Minus => Some(4),

            Token::Star
            | Token::Slash
            | Token::Percent => Some(5),

            _ => None,
        }
    }

    fn operator(token: &Token) -> String {
        match token {
            Token::Or => "||",
            Token::And => "&&",
            Token::Equal => "==",
            Token::NotEqual => "!=",
            Token::Greater => ">",
            Token::Less => "<",
            Token::GreaterEqual => ">=",
            Token::LessEqual => "<=",
            Token::Plus => "+",
            Token::Minus => "-",
            Token::Star => "*",
            Token::Slash => "/",
            Token::Percent => "%",
            _ => "?",
        }.to_string()
    }

    fn parse_expression(
        &mut self,
        min_precedence: u8,
    ) -> Result<Expr, String> {
        let mut left = self.parse_primary()?;

        loop {
            let precedence = match Self::precedence(self.current()) {
                Some(p) if p >= min_precedence => p,
                _ => break,
            };

            let op = Self::operator(self.current());
            self.advance();

            let right = self.parse_expression(precedence + 1)?;

            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let token = self.advance();

        match token {
            Token::Number(value) => {
                Ok(Expr::Number(value))
            }

            Token::String(value) => {
                Ok(Expr::String(value))
            }

            Token::Identifier(name) => {
                if matches!(self.current(), Token::LParen) {
                    self.advance();

                    let mut args = Vec::new();

                    while !matches!(self.current(), Token::RParen) {
                        args.push(self.parse_expression(0)?);

                        if matches!(self.current(), Token::Comma) {
                            self.advance();
                        } else {
                            break;
                        }
                    }

                    self.expect(Token::RParen)?;

                    Ok(Expr::Call { name, args })
                } else {
                    Ok(Expr::Identifier(name))
                }
            }

            Token::Keyword(word) if word == "true" => {
                Ok(Expr::Boolean(true))
            }

            Token::Keyword(word) if word == "false" => {
                Ok(Expr::Boolean(false))
            }

            Token::Keyword(word) if word == "none" => {
                Ok(Expr::None)
            }

            Token::Minus => {
                let value = self.parse_expression(6)?;

                Ok(Expr::Unary {
                    op: "-".to_string(),
                    value: Box::new(value),
                })
            }

            Token::Not => {
                let value = self.parse_expression(6)?;

                Ok(Expr::Unary {
                    op: "!".to_string(),
                    value: Box::new(value),
                })
            }

            Token::LParen => {
                let expression = self.parse_expression(0)?;
                self.expect(Token::RParen)?;
                Ok(expression)
            }

            other => Err(format!(
                "Unexpected expression token: {:?}",
                other
            )),
        }
    }
}

use crate::lexer::Token;
use crate::compiler::diagnostics::{
    Diagnostic,
    DiagnosticEngine,
    DiagnosticLevel,
    SourceLocation,
};

#[derive(Debug, Clone)]
pub enum Expr {
    Number(String),
    String(String),
    Identifier(String),
    Boolean(bool),
    None,
    Unary { op: String, value: Box<Expr> },
    Binary { left: Box<Expr>, op: String, right: Box<Expr> },
    Call { name: String, args: Vec<Expr> },
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Assignment { name: String, value: Expr },
    Expression(Expr),
    If { condition: Expr, body: Vec<Stmt>, else_body: Vec<Stmt> },
    Function { name: String, params: Vec<String>, body: Vec<Stmt> },
    Global(Vec<String>),
    Nonlocal(Vec<String>),
    Return(Option<Expr>),
}

pub struct ParseResult {
    pub statements: Vec<Stmt>,
    pub diagnostics: DiagnosticEngine,
}

pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
    diagnostics: DiagnosticEngine,
    file: String,
    line: usize,
    column: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self::with_file(tokens, "<source>")
    }

    pub fn with_file(tokens: Vec<Token>, file: impl Into<String>) -> Self {
        Self {
            tokens,
            position: 0,
            diagnostics: DiagnosticEngine::new(),
            file: file.into(),
            line: 1,
            column: 1,
        }
    }

    fn current(&self) -> &Token {
        self.tokens
            .get(self.position)
            .or_else(|| self.tokens.last())
            .expect("Parser requires at least one token")
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();

        if !matches!(token, Token::Eof) {
            self.position += 1;

            match token {
                Token::Newline => {
                    self.line += 1;
                    self.column = 1;
                }
                _ => self.column += 1,
            }
        }

        token
    }

    fn report(&mut self, code: &str, message: String) {
        self.diagnostics.emit(
            Diagnostic::new(DiagnosticLevel::Error, code, message)
                .with_location(SourceLocation::new(
                    self.file.clone(),
                    self.line,
                    self.column,
                )),
        );
    }

    fn skip_separators(&mut self) {
        while matches!(self.current(), Token::Newline | Token::Semicolon) {
            self.advance();
        }
    }

    fn synchronize(&mut self) {
        // If the failed parser operation already consumed a statement
        // separator, preserve the next statement.
        if self.position > 0
            && matches!(
                self.tokens.get(self.position - 1),
                Some(Token::Newline | Token::Semicolon)
            )
        {
            return;
        }

        while !matches!(
            self.current(),
            Token::Newline | Token::Semicolon | Token::RBrace | Token::Eof
        ) {
            self.advance();
        }

        self.skip_separators();
    }

    fn expect(&mut self, expected: Token) -> Result<(), String> {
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
            token => Err(format!("Expected identifier, found {:?}", token)),
        }
    }

    pub fn parse(&mut self) -> Result<Vec<Stmt>, String> {
        let mut statements = Vec::new();
        self.skip_separators();

        while !matches!(self.current(), Token::Eof) {
            match self.parse_statement() {
                Ok(statement) => statements.push(statement),
                Err(error) => {
                    return Err(error);
                }
            }

            self.skip_separators();
        }

        Ok(statements)
    }

    pub fn parse_with_diagnostics(&mut self) -> ParseResult {
        let mut statements = Vec::new();
        self.skip_separators();

        while !matches!(self.current(), Token::Eof) {
            let previous_position = self.position;

            match self.parse_statement() {
                Ok(statement) => statements.push(statement),
                Err(error) => {
                    self.report("P001", error);
                    self.synchronize();
                }
            }

            // Prevent infinite recovery loops.
            if self.position == previous_position {
                self.advance();
            }

            self.skip_separators();
        }

        ParseResult {
            statements,
            diagnostics: std::mem::take(&mut self.diagnostics),
        }
    }

    fn parse_name_declaration(&mut self, is_global: bool) -> Result<Stmt, String> {
        self.advance();

        let mut names = vec![self.identifier()?];

        while matches!(self.current(), Token::Comma) {
            self.advance();
            names.push(self.identifier()?);
        }

        if is_global {
            Ok(Stmt::Global(names))
        } else {
            Ok(Stmt::Nonlocal(names))
        }
    }

    fn parse_statement(&mut self) -> Result<Stmt, String> {
        match self.current() {
            Token::Keyword(word) if word == "global" => {
                self.parse_name_declaration(true)
            }

            Token::Keyword(word) if word == "nonlocal" => {
                self.parse_name_declaration(false)
            }

            Token::Keyword(word) if word == "if" => self.parse_if(),
            Token::Keyword(word) if word == "func" => self.parse_function(),

            Token::Keyword(word) if word == "return" => {
                self.advance();

                if matches!(
                    self.current(),
                    Token::Newline | Token::Semicolon | Token::RBrace | Token::Eof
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
                    self.tokens.get(self.position + 1),
                ) {
                    self.advance();
                    self.advance();

                    let value = self.parse_expression(0)?;

                    Ok(Stmt::Assignment { name, value })
                } else {
                    Ok(Stmt::Expression(self.parse_expression(0)?))
                }
            }

            _ => Ok(Stmt::Expression(self.parse_expression(0)?)),
        }
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(Token::LBrace)?;

        let mut body = Vec::new();
        self.skip_separators();

        while !matches!(self.current(), Token::RBrace | Token::Eof) {
            let previous_position = self.position;

            match self.parse_statement() {
                Ok(statement) => body.push(statement),
                Err(error) => {
                    self.report("P001", error);
                    self.synchronize();
                }
            }

            if self.position == previous_position {
                self.advance();
            }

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

        Ok(Stmt::If { condition, body, else_body })
    }

    fn parse_function(&mut self) -> Result<Stmt, String> {
        self.advance();

        let name = self.identifier()?;
        self.expect(Token::LParen)?;

        let mut params = Vec::new();

        while !matches!(self.current(), Token::RParen | Token::Eof) {
            params.push(self.identifier()?);

            if matches!(self.current(), Token::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        self.expect(Token::RParen)?;
        let body = self.parse_block()?;

        Ok(Stmt::Function { name, params, body })
    }

    fn precedence(token: &Token) -> Option<u8> {
        match token {
            Token::Or => Some(1),
            Token::And => Some(2),

            Token::Equal | Token::NotEqual | Token::Greater |
            Token::Less | Token::GreaterEqual | Token::LessEqual => Some(3),

            Token::Plus | Token::Minus => Some(4),

            Token::Star | Token::Slash |
            Token::FloorDivide | Token::Percent => Some(5),

            Token::Power => Some(6),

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
            Token::FloorDivide => "//",
            Token::Percent => "%",
            Token::Power => "**",
            _ => "?",
        }.to_string()
    }

    fn parse_expression(&mut self, min_precedence: u8) -> Result<Expr, String> {
        let mut left = self.parse_primary()?;

        loop {
            let precedence = match Self::precedence(self.current()) {
                Some(p) if p >= min_precedence => p,
                _ => break,
            };

            let op = Self::operator(self.current());
            self.advance();

            // Power is right-associative; all other binary operators
            // are left-associative.
            let next_min_precedence = if op == "**" {
                precedence
            } else {
                precedence + 1
            };

            let right = self.parse_expression(next_min_precedence)?;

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
            Token::Number(value) => Ok(Expr::Number(value)),
            Token::String(value) => Ok(Expr::String(value)),

            Token::Identifier(name) => {
                if matches!(self.current(), Token::LParen) {
                    self.advance();

                    let mut args = Vec::new();

                    while !matches!(self.current(), Token::RParen | Token::Eof) {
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

            Token::Keyword(word) if word == "true" || word == "True" => {
                Ok(Expr::Boolean(true))
            }
            Token::Keyword(word) if word == "false" || word == "False" => {
                Ok(Expr::Boolean(false))
            }
            Token::Keyword(word) if word == "none" => Ok(Expr::None),

            Token::Minus => {
                let value = self.parse_expression(6)?;
                Ok(Expr::Unary { op: "-".to_string(), value: Box::new(value) })
            }

            Token::Not => {
                let value = self.parse_expression(6)?;
                Ok(Expr::Unary { op: "!".to_string(), value: Box::new(value) })
            }

            Token::LParen => {
                let expression = self.parse_expression(0)?;
                self.expect(Token::RParen)?;
                Ok(expression)
            }

            other => Err(format!("Unexpected expression token: {:?}", other)),
        }
    }
}

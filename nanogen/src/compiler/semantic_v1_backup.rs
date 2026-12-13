use std::collections::{HashMap, HashSet};

use crate::parser::{Expr, Stmt};

use super::diagnostics::{
    Diagnostic,
    DiagnosticEngine,
    DiagnosticLevel,
};

#[derive(Debug, Clone)]
struct FunctionInfo {
    parameters: Vec<String>,
    local_variables: HashSet<String>,
}

#[derive(Debug, Default)]
pub struct SemanticAnalyzer {
    globals: HashSet<String>,
    functions: HashMap<String, FunctionInfo>,
    diagnostics: DiagnosticEngine,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn analyze(
        mut self,
        statements: &[Stmt],
    ) -> Result<(), DiagnosticEngine> {

        // Pass 1: Collect global variables and function declarations.
        for statement in statements {
            match statement {
                Stmt::Assignment { name, .. } => {
                    self.globals.insert(name.clone());
                }

                Stmt::Function { name, params, body } => {
                    if self.functions.contains_key(name) {
                        self.error(
                            "S002",
                            format!("Duplicate function declaration: {}", name),
                        );
                        continue;
                    }

                    let mut locals: HashSet<String> =
                        params.iter().cloned().collect();

                    Self::collect_function_variables(body, &mut locals);

                    self.functions.insert(
                        name.clone(),
                        FunctionInfo {
                            parameters: params.clone(),
                            local_variables: locals,
                        },
                    );
                }

                _ => {}
            }
        }

        // Pass 2: Validate expressions and variable references.
        for statement in statements {
            self.validate_statement(statement, None);
        }

        if self.diagnostics.has_errors() {
            Err(self.diagnostics)
        } else {
            Ok(())
        }
    }

    fn collect_function_variables(
        statements: &[Stmt],
        variables: &mut HashSet<String>,
    ) {
        for statement in statements {
            match statement {
                Stmt::Assignment { name, .. } => {
                    variables.insert(name.clone());
                }

                Stmt::If {
                    body,
                    else_body,
                    ..
                } => {
                    // Python-style: if/else does not create a new scope.
                    Self::collect_function_variables(body, variables);
                    Self::collect_function_variables(else_body, variables);
                }

                // A nested function owns its own local variables.
                Stmt::Function { .. } => {}

                _ => {}
            }
        }
    }

    fn validate_statement(
        &mut self,
        statement: &Stmt,
        function: Option<&FunctionInfo>,
    ) {
        match statement {
            Stmt::Assignment { value, .. } => {
                self.validate_expression(value, function);
            }

            Stmt::Expression(expression) => {
                self.validate_expression(expression, function);
            }

            Stmt::If {
                condition,
                body,
                else_body,
            } => {
                self.validate_expression(condition, function);

                for item in body {
                    self.validate_statement(item, function);
                }

                for item in else_body {
                    self.validate_statement(item, function);
                }
            }

            Stmt::Function { name, body, .. } => {
                if let Some(info) = self.functions.get(name).cloned() {
                    for item in body {
                        self.validate_statement(item, Some(&info));
                    }
                }
            }

            Stmt::Return(value) => {
                if let Some(expression) = value {
                    self.validate_expression(expression, function);
                }
            }
        }
    }

    fn validate_expression(
        &mut self,
        expression: &Expr,
        function: Option<&FunctionInfo>,
    ) {
        match expression {
            Expr::Identifier(name) => {
                let is_global = self.globals.contains(name);

                let is_local = function
                    .map(|info| info.local_variables.contains(name))
                    .unwrap_or(false);

                let is_function = self.functions.contains_key(name);

                if !is_global && !is_local && !is_function {
                    self.error(
                        "S001",
                        format!("Undefined variable: {}", name),
                    );
                }
            }

            Expr::Unary { value, .. } => {
                self.validate_expression(value, function);
            }

            Expr::Binary { left, right, .. } => {
                self.validate_expression(left, function);
                self.validate_expression(right, function);
            }

            Expr::Call { name, args } => {
                if let Some(info) = self.functions.get(name) {
                    if args.len() != info.parameters.len() {
                        self.error(
                            "S003",
                            format!(
                                "Function '{}' expects {} arguments, found {}",
                                name,
                                info.parameters.len(),
                                args.len()
                            ),
                        );
                    }
                } else if name != "print" {
                    self.error(
                        "S004",
                        format!("Undefined function: {}", name),
                    );
                }

                for argument in args {
                    self.validate_expression(argument, function);
                }
            }

            Expr::Number(_)
            | Expr::String(_)
            | Expr::Boolean(_)
            | Expr::None => {}
        }
    }

    fn error(&mut self, code: &str, message: String) {
        self.diagnostics.emit(
            Diagnostic::new(
                DiagnosticLevel::Error,
                code,
                message,
            ),
        );
    }
}

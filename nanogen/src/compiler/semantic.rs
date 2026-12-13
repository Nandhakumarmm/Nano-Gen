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
    nested_functions: HashMap<String, FunctionInfo>,
    global_names: HashSet<String>,
    nonlocal_names: HashSet<String>,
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
        self.collect_global_declarations(statements);

        for statement in statements {
            self.validate_statement(statement, &[]);
        }

        if self.diagnostics.has_errors() {
            Err(self.diagnostics)
        } else {
            Ok(())
        }
    }

    fn collect_global_declarations(&mut self, statements: &[Stmt]) {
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

                    let info = Self::build_function_info(
                        params,
                        body,
                        &mut self.diagnostics,
                    );

                    self.functions.insert(name.clone(), info);
                }

                _ => {}
            }
        }
    }

    fn collect_scope_declarations(
        statements: &[Stmt],
        globals: &mut HashSet<String>,
        nonlocals: &mut HashSet<String>,
    ) {
        for statement in statements {
            match statement {
                Stmt::Global(names) => {
                    globals.extend(names.iter().cloned());
                }
                Stmt::Nonlocal(names) => {
                    nonlocals.extend(names.iter().cloned());
                }
                Stmt::If { body, else_body, .. } => {
                    Self::collect_scope_declarations(body, globals, nonlocals);
                    Self::collect_scope_declarations(else_body, globals, nonlocals);
                }
                Stmt::Function { .. } => {}
                _ => {}
            }
        }
    }

    fn build_function_info(
        params: &[String],
        body: &[Stmt],
        diagnostics: &mut DiagnosticEngine,
    ) -> FunctionInfo {
        let mut locals: HashSet<String> =
            params.iter().cloned().collect();

        Self::collect_function_variables(body, &mut locals);

        let mut global_names = HashSet::new();
        let mut nonlocal_names = HashSet::new();

        Self::collect_scope_declarations(
            body,
            &mut global_names,
            &mut nonlocal_names,
        );

        for name in &global_names {
            locals.remove(name);
        }

        for name in &nonlocal_names {
            locals.remove(name);
        }

        for name in global_names.intersection(&nonlocal_names) {
            diagnostics.emit(Diagnostic::new(
                DiagnosticLevel::Error,
                "S005",
                format!("Name '{}' declared as both global and nonlocal", name),
            ));
        }

        for name in params {
            if global_names.contains(name) || nonlocal_names.contains(name) {
                diagnostics.emit(Diagnostic::new(
                    DiagnosticLevel::Error,
                    "S006",
                    format!("Parameter '{}' cannot be declared global or nonlocal", name),
                ));
            }
        }

        let mut nested_functions = HashMap::new();

        for statement in body {
            if let Stmt::Function {
                name,
                params,
                body,
            } = statement
            {
                if nested_functions.contains_key(name) {
                    diagnostics.emit(Diagnostic::new(
                        DiagnosticLevel::Error,
                        "S002",
                        format!(
                            "Duplicate nested function declaration: {}",
                            name
                        ),
                    ));
                    continue;
                }

                let nested = Self::build_function_info(
                    params,
                    body,
                    diagnostics,
                );

                nested_functions.insert(name.clone(), nested);
            }
        }

        FunctionInfo {
            parameters: params.to_vec(),
            local_variables: locals,
            nested_functions,
            global_names,
            nonlocal_names,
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
                    Self::collect_function_variables(body, variables);
                    Self::collect_function_variables(else_body, variables);
                }

                Stmt::Function { .. } => {}

                _ => {}
            }
        }
    }

    fn variable_exists(
        name: &str,
        scopes: &[FunctionInfo],
        globals: &HashSet<String>,
    ) -> bool {
        scopes.iter().rev().any(|scope| {
            scope.local_variables.contains(name)
                || scope.global_names.contains(name)
                || scope.nonlocal_names.contains(name)
        }) || globals.contains(name)
    }

    fn find_function<'a>(
        name: &str,
        scopes: &'a [FunctionInfo],
        globals: &'a HashMap<String, FunctionInfo>,
    ) -> Option<&'a FunctionInfo> {
        for scope in scopes.iter().rev() {
            if let Some(function) = scope.nested_functions.get(name) {
                return Some(function);
            }
        }

        globals.get(name)
    }

    fn validate_statement(
        &mut self,
        statement: &Stmt,
        scopes: &[FunctionInfo],
    ) {
        match statement {
            Stmt::Assignment { value, .. } => {
                self.validate_expression(value, scopes);
            }

            Stmt::Expression(expression) => {
                self.validate_expression(expression, scopes);
            }

            Stmt::If {
                condition,
                body,
                else_body,
            } => {
                self.validate_expression(condition, scopes);

                for item in body {
                    self.validate_statement(item, scopes);
                }

                for item in else_body {
                    self.validate_statement(item, scopes);
                }
            }

            Stmt::Function { name, body, .. } => {
                let info = Self::find_function(
                    name,
                    scopes,
                    &self.functions,
                ).cloned();

                if let Some(info) = info {
                    let mut child_scopes = scopes.to_vec();

                    // Current function becomes the innermost lexical scope.
                    child_scopes.push(info);

                    for item in body {
                        self.validate_statement(item, &child_scopes);
                    }
                }
            }

            Stmt::Global(_) => {}

            Stmt::Nonlocal(names) => {
                for name in names {
                    let found = scopes
                        .iter()
                        .rev()
                        .skip(1)
                        .any(|scope| {
                            scope.local_variables.contains(name)
                                && !scope.global_names.contains(name)
                                && !scope.nonlocal_names.contains(name)
                        });

                    if !found {
                        self.error(
                            "S007",
                            format!("No binding for nonlocal variable: {}", name),
                        );
                    }
                }
            }

            Stmt::Return(value) => {
                if let Some(expression) = value {
                    self.validate_expression(expression, scopes);
                }
            }
        }
    }

    fn validate_expression(
        &mut self,
        expression: &Expr,
        scopes: &[FunctionInfo],
    ) {
        match expression {
            Expr::Identifier(name) => {
                let is_function = Self::find_function(
                    name,
                    scopes,
                    &self.functions,
                ).is_some();

                let exists = Self::variable_exists(
                    name,
                    scopes,
                    &self.globals,
                );

                if !exists && !is_function {
                    self.error(
                        "S001",
                        format!("Undefined variable: {}", name),
                    );
                }
            }

            Expr::Unary { value, .. } => {
                self.validate_expression(value, scopes);
            }

            Expr::Binary { left, right, .. } => {
                self.validate_expression(left, scopes);
                self.validate_expression(right, scopes);
            }

            Expr::Call { name, args } => {
                let function = Self::find_function(
                    name,
                    scopes,
                    &self.functions,
                ).cloned();

                if let Some(info) = function {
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
                    self.validate_expression(argument, scopes);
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

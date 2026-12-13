
use std::collections::HashMap;
use std::fmt;

use crate::parser::{Expr, Stmt};

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    None,
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(v) => write!(f, "{v}"),
            Value::Float(v) => write!(f, "{v}"),
            Value::String(v) => write!(f, "{v}"),
            Value::Bool(v) => write!(f, "{v}"),
            Value::None => write!(f, "none"),
        }
    }
}

#[derive(Clone)]
struct Function {
    params: Vec<String>,
    body: Vec<Stmt>,
}

enum Flow {
    Continue,
    Return(Value),
}

pub struct Interpreter {
    globals: HashMap<String, Value>,
    functions: HashMap<String, Function>,
    output: Vec<String>,
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            globals: HashMap::new(),
            functions: HashMap::new(),
            output: Vec::new(),
        }
    }

    pub fn run(&mut self, program: &[Stmt]) -> Result<(), String> {
        let mut scope = HashMap::new();

        match self.execute_block(program, &mut scope)? {
            Flow::Continue => Ok(()),
            Flow::Return(_) => Err("return is not allowed at top level".into()),
        }
    }

    pub fn take_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.output)
    }

    fn execute_block(
        &mut self,
        statements: &[Stmt],
        scope: &mut HashMap<String, Value>,
    ) -> Result<Flow, String> {
        for statement in statements {
            match statement {
                Stmt::Assignment { name, value } => {
                    let result = self.evaluate(value, scope)?;
                    scope.insert(name.clone(), result);
                }

                Stmt::Expression(expr) => {
                    self.evaluate(expr, scope)?;
                }

                Stmt::If {
                    condition,
                    body,
                    else_body,
                } => {
                    let condition = self.evaluate(condition, scope)?;

                    if self.is_truthy(&condition) {
                        match self.execute_block(body, scope)? {
                            Flow::Continue => {}
                            result @ Flow::Return(_) => return Ok(result),
                        }
                    } else {
                        match self.execute_block(else_body, scope)? {
                            Flow::Continue => {}
                            result @ Flow::Return(_) => return Ok(result),
                        }
                    }
                }

                Stmt::Function { name, params, body } => {
                    self.functions.insert(
                        name.clone(),
                        Function {
                            params: params.clone(),
                            body: body.clone(),
                        },
                    );
                }

                Stmt::Return(expression) => {
                    let value = match expression {
                        Some(expr) => self.evaluate(expr, scope)?,
                        None => Value::None,
                    };

                    return Ok(Flow::Return(value));
                }
            }
        }

        Ok(Flow::Continue)
    }

    fn evaluate(
        &mut self,
        expr: &Expr,
        scope: &mut HashMap<String, Value>,
    ) -> Result<Value, String> {
        match expr {
            Expr::Number(number) => {
                if let Ok(value) = number.parse::<i64>() {
                    Ok(Value::Int(value))
                } else if let Ok(value) = number.parse::<f64>() {
                    Ok(Value::Float(value))
                } else {
                    Err(format!("Invalid number: {number}"))
                }
            }

            Expr::String(value) => Ok(Value::String(value.clone())),

            Expr::Boolean(value) => Ok(Value::Bool(*value)),

            Expr::None => Ok(Value::None),

            Expr::Identifier(name) => {
                scope.get(name)
                    .or_else(|| self.globals.get(name))
                    .cloned()
                    .ok_or_else(|| format!("Undefined variable: {name}"))
            }

            Expr::Unary { op, value } => {
                let value = self.evaluate(value, scope)?;

                match op.as_str() {
                    "-" => match value {
                        Value::Int(v) => Ok(Value::Int(-v)),
                        Value::Float(v) => Ok(Value::Float(-v)),
                        _ => Err("Unary '-' requires a number".into()),
                    },

                    "!" | "not" => {
                        Ok(Value::Bool(!self.is_truthy(&value)))
                    }

                    _ => Err(format!("Unknown unary operator: {op}")),
                }
            }

            Expr::Binary { left, op, right } => {
                let left = self.evaluate(left, scope)?;

                if op == "&&" || op == "and" {
                    if !self.is_truthy(&left) {
                        return Ok(Value::Bool(false));
                    }

                    let right = self.evaluate(right, scope)?;
                    return Ok(Value::Bool(self.is_truthy(&right)));
                }

                if op == "||" || op == "or" {
                    if self.is_truthy(&left) {
                        return Ok(Value::Bool(true));
                    }

                    let right = self.evaluate(right, scope)?;
                    return Ok(Value::Bool(self.is_truthy(&right)));
                }

                let right = self.evaluate(right, scope)?;
                self.binary_operation(left, op, right)
            }

            Expr::Call { name, args } => {
                let mut values = Vec::new();

                for arg in args {
                    values.push(self.evaluate(arg, scope)?);
                }

                if name == "print" {
                    let line = values
                        .iter()
                        .map(|value| value.to_string())
                        .collect::<Vec<_>>()
                        .join(" ");

                    self.output.push(line);
                    return Ok(Value::None);
                }

                let function = self.functions.get(name)
                    .cloned()
                    .ok_or_else(|| format!("Undefined function: {name}"))?;

                if function.params.len() != values.len() {
                    return Err(format!(
                        "Function '{name}' expects {} arguments, got {}",
                        function.params.len(),
                        values.len()
                    ));
                }

                let mut local_scope = HashMap::new();

                for (param, value) in function.params.iter().zip(values) {
                    local_scope.insert(param.clone(), value);
                }

                match self.execute_block(&function.body, &mut local_scope)? {
                    Flow::Continue => Ok(Value::None),
                    Flow::Return(value) => Ok(value),
                }
            }
        }
    }

    fn binary_operation(
        &self,
        left: Value,
        op: &str,
        right: Value,
    ) -> Result<Value, String> {
        match op {
            "+" => match (&left, &right) {
                (Value::String(a), Value::String(b)) => {
                    Ok(Value::String(format!("{a}{b}")))
                }
                _ => self.numeric_operation(left, op, right),
            },

            "-" | "*" | "/" | "%" => {
                self.numeric_operation(left, op, right)
            }

            "==" => Ok(Value::Bool(self.equal(&left, &right))),
            "!=" => Ok(Value::Bool(!self.equal(&left, &right))),

            ">" | "<" | ">=" | "<=" => {
                let a = self.to_number(&left)?;
                let b = self.to_number(&right)?;

                let result = match op {
                    ">" => a > b,
                    "<" => a < b,
                    ">=" => a >= b,
                    "<=" => a <= b,
                    _ => unreachable!(),
                };

                Ok(Value::Bool(result))
            }

            _ => Err(format!("Unknown binary operator: {op}")),
        }
    }

    fn numeric_operation(
        &self,
        left: Value,
        op: &str,
        right: Value,
    ) -> Result<Value, String> {
        match (&left, &right) {
            (Value::Int(a), Value::Int(b)) => {
                let result = match op {
                    "+" => Value::Int(a.checked_add(*b)
                        .ok_or("Integer overflow")?),
                    "-" => Value::Int(a.checked_sub(*b)
                        .ok_or("Integer overflow")?),
                    "*" => Value::Int(a.checked_mul(*b)
                        .ok_or("Integer overflow")?),
                    "/" => {
                        if *b == 0 {
                            return Err("Division by zero".into());
                        }
                        if a % b == 0 {
                            Value::Int(a / b)
                        } else {
                            Value::Float(*a as f64 / *b as f64)
                        }
                    }
                    "%" => {
                        if *b == 0 {
                            return Err("Modulo by zero".into());
                        }
                        Value::Int(a % b)
                    }
                    _ => return Err(format!("Invalid operator: {op}")),
                };

                Ok(result)
            }

            _ => {
                let a = self.to_number(&left)?;
                let b = self.to_number(&right)?;

                if (op == "/" || op == "%") && b == 0.0 {
                    return Err("Division by zero".into());
                }

                let result = match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    _ => return Err(format!("Invalid operator: {op}")),
                };

                Ok(Value::Float(result))
            }
        }
    }

    fn to_number(&self, value: &Value) -> Result<f64, String> {
        match value {
            Value::Int(v) => Ok(*v as f64),
            Value::Float(v) => Ok(*v),
            _ => Err("Numeric operation requires numbers".into()),
        }
    }

    fn equal(&self, a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Float(x), Value::Float(y)) => x == y,
            (Value::Int(x), Value::Float(y)) => *x as f64 == *y,
            (Value::Float(x), Value::Int(y)) => *x == *y as f64,
            (Value::String(x), Value::String(y)) => x == y,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::None, Value::None) => true,
            _ => false,
        }
    }

    fn is_truthy(&self, value: &Value) -> bool {
        match value {
            Value::Bool(v) => *v,
            Value::Int(v) => *v != 0,
            Value::Float(v) => *v != 0.0,
            Value::String(v) => !v.is_empty(),
            Value::None => false,
        }
    }
}

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

use crate::parser::{Expr, Stmt};

type EnvRef = Rc<RefCell<Environment>>;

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
    closure: EnvRef,
}

#[derive(Default)]
struct Environment {
    values: HashMap<String, Value>,
    functions: HashMap<String, Function>,
    parent: Option<EnvRef>,
    global_names: HashSet<String>,
    nonlocal_names: HashSet<String>,
}

impl Environment {
    fn new(parent: Option<EnvRef>) -> EnvRef {
        Rc::new(RefCell::new(Self {
            parent,
            ..Self::default()
        }))
    }
}

enum Flow {
    Continue,
    Return(Value),
}

pub struct Interpreter {
    globals: EnvRef,
    output: Vec<String>,
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            globals: Environment::new(None),
            output: Vec::new(),
        }
    }

    pub fn run(&mut self, program: &[Stmt]) -> Result<(), String> {
        let global = self.globals.clone();

        match self.execute_block(program, &global)? {
            Flow::Continue => Ok(()),
            Flow::Return(_) => Err("return is not allowed at top level".into()),
        }
    }

    pub fn take_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.output)
    }

    fn collect_declarations(
        statements: &[Stmt],
        global_names: &mut HashSet<String>,
        nonlocal_names: &mut HashSet<String>,
    ) {
        for statement in statements {
            match statement {
                Stmt::Global(names) => {
                    global_names.extend(names.iter().cloned());
                }
                Stmt::Nonlocal(names) => {
                    nonlocal_names.extend(names.iter().cloned());
                }
                Stmt::If { body, else_body, .. } => {
                    Self::collect_declarations(
                        body,
                        global_names,
                        nonlocal_names,
                    );
                    Self::collect_declarations(
                        else_body,
                        global_names,
                        nonlocal_names,
                    );
                }
                Stmt::Function { .. } => {}
                _ => {}
            }
        }
    }

    fn lookup_variable(
        scope: &EnvRef,
        name: &str,
    ) -> Option<Value> {
        let (value, parent) = {
            let env = scope.borrow();
            (env.values.get(name).cloned(), env.parent.clone())
        };

        if value.is_some() {
            return value;
        }

        parent.and_then(|p| Self::lookup_variable(&p, name))
    }

    fn find_nonlocal_scope(
        scope: &EnvRef,
        name: &str,
    ) -> Option<EnvRef> {
        let parent = scope.borrow().parent.clone()?;

        let mut current = Some(parent);

        while let Some(env_ref) = current {
            let (found, next) = {
                let env = env_ref.borrow();
                (
                    env.values.contains_key(name),
                    env.parent.clone(),
                )
            };

            if found {
                return Some(env_ref);
            }

            current = next;
        }

        None
    }

    fn assign(
        &self,
        scope: &EnvRef,
        name: String,
        value: Value,
    ) -> Result<(), String> {
        let (is_global, is_nonlocal) = {
            let env = scope.borrow();
            (
                env.global_names.contains(&name),
                env.nonlocal_names.contains(&name),
            )
        };

        if is_global {
            self.globals.borrow_mut().values.insert(name, value);
            return Ok(());
        }

        if is_nonlocal {
            let target = Self::find_nonlocal_scope(scope, &name)
                .ok_or_else(|| {
                    format!("No binding for nonlocal variable: {name}")
                })?;

            target.borrow_mut().values.insert(name, value);
            return Ok(());
        }

        scope.borrow_mut().values.insert(name, value);
        Ok(())
    }

    fn lookup_function(
        scope: &EnvRef,
        name: &str,
    ) -> Option<Function> {
        let (function, parent) = {
            let env = scope.borrow();
            (
                env.functions.get(name).cloned(),
                env.parent.clone(),
            )
        };

        if function.is_some() {
            return function;
        }

        parent.and_then(|p| Self::lookup_function(&p, name))
    }

    fn execute_block(
        &mut self,
        statements: &[Stmt],
        scope: &EnvRef,
    ) -> Result<Flow, String> {
        for statement in statements {
            match statement {
                Stmt::Assignment { name, value } => {
                    let result = self.evaluate(value, scope)?;
                    self.assign(scope, name.clone(), result)?;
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

                    let selected = if self.is_truthy(&condition) {
                        body
                    } else {
                        else_body
                    };

                    match self.execute_block(selected, scope)? {
                        Flow::Continue => {}
                        result @ Flow::Return(_) => return Ok(result),
                    }
                }

                Stmt::Function { name, params, body } => {
                    let function = Function {
                        params: params.clone(),
                        body: body.clone(),
                        closure: scope.clone(),
                    };

                    scope.borrow_mut()
                        .functions
                        .insert(name.clone(), function);
                }

                Stmt::Global(_) | Stmt::Nonlocal(_) => {}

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

    fn call_function(
        &mut self,
        function: Function,
        values: Vec<Value>,
        name: &str,
    ) -> Result<Value, String> {
        if function.params.len() != values.len() {
            return Err(format!(
                "Function '{}' expects {} arguments, got {}",
                name,
                function.params.len(),
                values.len()
            ));
        }

        let local = Environment::new(Some(function.closure));

        {
            let mut env = local.borrow_mut();

            for (param, value) in function.params.iter().zip(values) {
                env.values.insert(param.clone(), value);
            }
        }

        let mut global_names = std::collections::HashSet::new();
        let mut nonlocal_names = std::collections::HashSet::new();

        Self::collect_declarations(
            &function.body,
            &mut global_names,
            &mut nonlocal_names,
        );

        {
            let mut env = local.borrow_mut();
            env.global_names = global_names;
            env.nonlocal_names = nonlocal_names;
        }

        {
            let env = local.borrow();

            for name in &env.global_names {
                if env.nonlocal_names.contains(name) {
                    return Err(format!(
                        "Name '{}' declared as both global and nonlocal",
                        name
                    ));
                }
            }

            for name in &env.nonlocal_names {
                if Self::find_nonlocal_scope(&local, name).is_none() {
                    return Err(format!(
                        "No binding for nonlocal variable: {name}"
                    ));
                }
            }
        }

        match self.execute_block(&function.body, &local)? {
            Flow::Continue => Ok(Value::None),
            Flow::Return(value) => Ok(value),
        }
    }

    fn evaluate(
        &mut self,
        expr: &Expr,
        scope: &EnvRef,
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
                Self::lookup_variable(scope, name)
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

                let function = Self::lookup_function(scope, name)
                    .ok_or_else(|| format!("Undefined function: {name}"))?;

                self.call_function(function, values, name)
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

            "-" | "*" | "/" | "%" | "//" | "**" => {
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
                    "+" => Value::Int(
                        a.checked_add(*b).ok_or("Integer overflow")?
                    ),
                    "-" => Value::Int(
                        a.checked_sub(*b).ok_or("Integer overflow")?
                    ),
                    "*" => Value::Int(
                        a.checked_mul(*b).ok_or("Integer overflow")?
                    ),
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
                    "//" => {
                        if *b == 0 {
                            return Err("Floor division by zero".into());
                        }
                        let quotient = (*a as f64 / *b as f64).floor();
                        if !quotient.is_finite()
                            || quotient < i64::MIN as f64
                            || quotient >= 9223372036854775808.0
                        {
                            return Err("Integer overflow".into());
                        }
                        Value::Int(quotient as i64)
                    }
                    "**" => {
                        if *b >= 0 {
                            let exponent = u32::try_from(*b)
                                .map_err(|_| "Exponent out of range")?;
                            Value::Int(
                                a.checked_pow(exponent)
                                    .ok_or("Integer overflow")?
                            )
                        } else {
                            Value::Float((*a as f64).powf(*b as f64))
                        }
                    }
                    _ => return Err(format!("Invalid operator: {op}")),
                };

                Ok(result)
            }

            _ => {
                let a = self.to_number(&left)?;
                let b = self.to_number(&right)?;

                if (op == "/" || op == "%" || op == "//") && b == 0.0 {
                    return Err("Division by zero".into());
                }

                let result = match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    "//" => (a / b).floor(),
                    "**" => a.powf(b),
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

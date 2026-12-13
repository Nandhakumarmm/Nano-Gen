pub mod analysis;
pub mod backend;
pub mod diagnostics;
pub mod semantic;
pub mod source_diagnostics;
pub mod ir {
    #[derive(Debug, Clone, PartialEq)]
    pub enum IRConstant {
        Int(i64),
        Float(f64),
        String(String),
        Bool(bool),
        None,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub enum Instruction {
        LoadConst(IRConstant),
        LoadVar(String),
        StoreVar(String),
        Unary(String),
        Binary(String),
        Call { name: String, arg_count: usize },
        Pop,
        JumpIfFalse(usize),
        Jump(usize),
        Label(usize),
        Return,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct IRFunction {
        pub name: String,
        pub params: Vec<String>,
        pub instructions: Vec<Instruction>,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct IRProgram {
        pub instructions: Vec<Instruction>,
        pub functions: Vec<IRFunction>,
    }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericType {
    I64,
    F64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    FloorDivide,
    Modulo,
    Power,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypedInstruction {
    LoadInt(i64),
    LoadFloat(f64),

    Convert {
        from: NumericType,
        to: NumericType,
    },

    NumericBinary {
        operator: NumericOperator,
        operand_type: NumericType,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypedIRProgram {
    pub instructions: Vec<TypedInstruction>,
}

impl NumericType {
    pub fn is_integer(self) -> bool {
        matches!(self, Self::I64)
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::F64)
    }
}

}

use crate::parser::{Expr, Stmt};
use ir::{IRConstant, IRFunction, IRProgram, Instruction};

pub struct Compiler {
    next_label: usize,
}

impl Compiler {
    pub fn new() -> Self {
        Self { next_label: 0 }
    }

    fn label(&mut self) -> usize {
        let value = self.next_label;
        self.next_label += 1;
        value
    }

    pub fn compile(&mut self, statements: &[Stmt]) -> Result<IRProgram, String> {
        let mut instructions = Vec::new();
        let mut functions = Vec::new();

        self.compile_statements(statements, &mut instructions, &mut functions)?;

        Ok(IRProgram { instructions, functions })
    }

    fn compile_statements(
        &mut self,
        statements: &[Stmt],
        output: &mut Vec<Instruction>,
        functions: &mut Vec<IRFunction>,
    ) -> Result<(), String> {
        for stmt in statements {
            self.compile_statement(stmt, output, functions)?;
        }
        Ok(())
    }

    fn compile_statement(
        &mut self,
        stmt: &Stmt,
        output: &mut Vec<Instruction>,
        functions: &mut Vec<IRFunction>,
    ) -> Result<(), String> {
        match stmt {
            Stmt::Assignment { name, value } => {
                self.compile_expr(value, output)?;
                output.push(Instruction::StoreVar(name.clone()));
            }

            Stmt::Expression(expr) => {
                self.compile_expr(expr, output)?;
                output.push(Instruction::Pop);
            }

            Stmt::If { condition, body, else_body } => {
                let else_label = self.label();
                let end_label = self.label();

                self.compile_expr(condition, output)?;
                output.push(Instruction::JumpIfFalse(else_label));

                self.compile_statements(body, output, functions)?;
                output.push(Instruction::Jump(end_label));

                output.push(Instruction::Label(else_label));
                self.compile_statements(else_body, output, functions)?;
                output.push(Instruction::Label(end_label));
            }

            Stmt::Function { name, params, body } => {
                let mut function_code = Vec::new();
                let mut nested_functions = Vec::new();

                self.compile_statements(
                    body,
                    &mut function_code,
                    &mut nested_functions,
                )?;

                functions.extend(nested_functions);
                functions.push(IRFunction {
                    name: name.clone(),
                    params: params.clone(),
                    instructions: function_code,
                });
            }

            Stmt::Global(_) | Stmt::Nonlocal(_) => {
                // Scope declarations are semantic metadata.
                // They do not emit standalone runtime instructions.
            }

            Stmt::Return(value) => {
                if let Some(expr) = value {
                    self.compile_expr(expr, output)?;
                } else {
                    output.push(Instruction::LoadConst(IRConstant::None));
                }
                output.push(Instruction::Return);
            }
        }
        Ok(())
    }

    fn compile_expr(
        &mut self,
        expr: &Expr,
        output: &mut Vec<Instruction>,
    ) -> Result<(), String> {
        match expr {
            Expr::Number(n) => {
                let value = if n.contains('.') {
                    IRConstant::Float(
                        n.parse().map_err(|_| format!("Invalid number: {n}"))?
                    )
                } else {
                    IRConstant::Int(
                        n.parse().map_err(|_| format!("Invalid integer: {n}"))?
                    )
                };
                output.push(Instruction::LoadConst(value));
            }

            Expr::String(s) => {
                output.push(Instruction::LoadConst(IRConstant::String(s.clone())));
            }

            Expr::Boolean(b) => {
                output.push(Instruction::LoadConst(IRConstant::Bool(*b)));
            }

            Expr::None => {
                output.push(Instruction::LoadConst(IRConstant::None));
            }

            Expr::Identifier(name) => {
                output.push(Instruction::LoadVar(name.clone()));
            }

            Expr::Unary { op, value } => {
                self.compile_expr(value, output)?;
                output.push(Instruction::Unary(op.clone()));
            }

            Expr::Binary { left, op, right } => {
                self.compile_expr(left, output)?;
                self.compile_expr(right, output)?;
                output.push(Instruction::Binary(op.clone()));
            }

            Expr::Call { name, args } => {
                for arg in args {
                    self.compile_expr(arg, output)?;
                }
                output.push(Instruction::Call {
                    name: name.clone(),
                    arg_count: args.len(),
                });
            }
        }
        Ok(())
    }
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}

pub mod optimizer;

pub mod propagation;

pub mod dead_code;

pub mod pipeline;

pub mod validator;

pub mod source_pipeline;

pub mod typed_lowering;

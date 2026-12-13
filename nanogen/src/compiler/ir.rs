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

use std::collections::HashSet;
use super::ir::{IRFunction, IRProgram, Instruction};

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationError {
    pub location: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationReport {
    pub valid: bool,
    pub errors: Vec<ValidationError>,
}

pub struct IRValidator;

impl IRValidator {
    pub fn new() -> Self {
        Self
    }

    pub fn validate(&self, program: &IRProgram) -> ValidationReport {
        let mut errors = Vec::new();

        Self::validate_code(
            "main",
            &program.instructions,
            false,
            &mut errors,
        );

        let mut function_names = HashSet::new();

        for function in &program.functions {
            if function.name.trim().is_empty() {
                errors.push(ValidationError {
                    location: "function table".into(),
                    message: "Function name cannot be empty".into(),
                });
            }

            if !function_names.insert(function.name.clone()) {
                errors.push(ValidationError {
                    location: format!("function {}", function.name),
                    message: "Duplicate function name".into(),
                });
            }

            Self::validate_function(function, &mut errors);
        }

        ValidationReport {
            valid: errors.is_empty(),
            errors,
        }
    }

    fn validate_function(
        function: &IRFunction,
        errors: &mut Vec<ValidationError>,
    ) {
        let location = format!("function {}", function.name);
        let mut params = HashSet::new();

        for param in &function.params {
            if param.trim().is_empty() {
                errors.push(ValidationError {
                    location: location.clone(),
                    message: "Parameter name cannot be empty".into(),
                });
            }

            if !params.insert(param.clone()) {
                errors.push(ValidationError {
                    location: location.clone(),
                    message: format!("Duplicate parameter: {param}"),
                });
            }
        }

        Self::validate_code(
            &location,
            &function.instructions,
            true,
            errors,
        );
    }

    fn validate_code(
        location: &str,
        instructions: &[Instruction],
        inside_function: bool,
        errors: &mut Vec<ValidationError>,
    ) {
        let mut labels = HashSet::new();

        for instruction in instructions {
            if let Instruction::Label(label) = instruction {
                if !labels.insert(*label) {
                    errors.push(ValidationError {
                        location: location.into(),
                        message: format!("Duplicate label: {label}"),
                    });
                }
            }
        }

        for (index, instruction) in instructions.iter().enumerate() {
            match instruction {
                Instruction::Jump(target)
                | Instruction::JumpIfFalse(target) => {
                    if !labels.contains(target) {
                        errors.push(ValidationError {
                            location: format!("{location}, instruction {index}"),
                            message: format!(
                                "Jump target label {target} does not exist"
                            ),
                        });
                    }
                }

                Instruction::Return if !inside_function => {
                    errors.push(ValidationError {
                        location: format!("{location}, instruction {index}"),
                        message: "Return is not allowed at top level".into(),
                    });
                }

                _ => {}
            }
        }
    }
}

impl Default for IRValidator {
    fn default() -> Self {
        Self::new()
    }
}

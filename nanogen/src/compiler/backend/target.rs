#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
}

#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub architecture: Architecture,
}

impl Target {
    pub fn x86_64() -> Self {
        Self {
            architecture: Architecture::X86_64,
        }
    }
}

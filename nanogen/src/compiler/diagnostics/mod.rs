use std::collections::HashSet;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DiagnosticLevel {
    Error,
    Warning,
    Note,
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceLocation {
    pub file: String,
    pub line: usize,
    pub column: usize,
}

impl SourceLocation {
    pub fn new(file: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            file: file.into(),
            line,
            column,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub code: String,
    pub message: String,
    pub location: Option<SourceLocation>,
    pub notes: Vec<String>,
}

impl Diagnostic {
    pub fn new(
        level: DiagnosticLevel,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            level,
            code: code.into(),
            message: message.into(),
            location: None,
            notes: Vec::new(),
        }
    }

    pub fn with_location(mut self, location: SourceLocation) -> Self {
        self.location = Some(location);
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level = match self.level {
            DiagnosticLevel::Error => "ERROR",
            DiagnosticLevel::Warning => "WARNING",
            DiagnosticLevel::Note => "NOTE",
            DiagnosticLevel::Help => "HELP",
        };

        writeln!(f, "{}[{}]: {}", level, self.code, self.message)?;

        if let Some(location) = &self.location {
            writeln!(
                f,
                "  --> {}:{}:{}",
                location.file,
                location.line,
                location.column
            )?;
        }

        for note in &self.notes {
            writeln!(f, "   = {}", note)?;
        }

        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct DiagnosticEngine {
    diagnostics: Vec<Diagnostic>,
    fingerprints: HashSet<Diagnostic>,
}

impl DiagnosticEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn emit(&mut self, diagnostic: Diagnostic) {
        if self.fingerprints.insert(diagnostic.clone()) {
            self.diagnostics.push(diagnostic);
        }
    }

    pub fn error(&mut self, code: &str, message: &str) {
        self.emit(Diagnostic::new(
            DiagnosticLevel::Error,
            code,
            message,
        ));
    }

    pub fn warning(&mut self, code: &str, message: &str) {
        self.emit(Diagnostic::new(
            DiagnosticLevel::Warning,
            code,
            message,
        ));
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.level == DiagnosticLevel::Error)
    }

    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.level == DiagnosticLevel::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.level == DiagnosticLevel::Warning)
            .count()
    }

    pub fn clear(&mut self) {
        self.diagnostics.clear();
        self.fingerprints.clear();
    }

    pub fn render(&self) -> String {
        self.diagnostics
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_diagnostic() {
        let mut engine = DiagnosticEngine::new();
        engine.error("N001", "Undefined identifier");

        assert!(engine.has_errors());
        assert_eq!(engine.error_count(), 1);
    }

    #[test]
    fn test_warning_is_not_error() {
        let mut engine = DiagnosticEngine::new();
        engine.warning("N002", "Unused variable");

        assert!(!engine.has_errors());
        assert_eq!(engine.error_count(), 0);
    }

    #[test]
    fn test_source_location() {
        let diagnostic = Diagnostic::new(
            DiagnosticLevel::Error,
            "N003",
            "Unexpected token",
        )
        .with_location(SourceLocation::new("main.nano", 5, 10));

        assert_eq!(diagnostic.location.unwrap().line, 5);
    }

    #[test]
    fn test_diagnostic_render() {
        let mut engine = DiagnosticEngine::new();

        engine.emit(
            Diagnostic::new(
                DiagnosticLevel::Error,
                "N001",
                "Undefined identifier",
            )
            .with_location(SourceLocation::new("main.nano", 2, 5)),
        );

        let output = engine.render();

        assert!(output.contains("ERROR[N001]"));
        assert!(output.contains("main.nano:2:5"));
    }

    #[test]
    fn test_multiple_errors() {
        let mut engine = DiagnosticEngine::new();

        engine.emit(
            Diagnostic::new(DiagnosticLevel::Error, "N001", "Undefined identifier")
                .with_location(SourceLocation::new("main.nano", 2, 5)),
        );

        engine.emit(
            Diagnostic::new(DiagnosticLevel::Error, "N002", "Unexpected token")
                .with_location(SourceLocation::new("main.nano", 4, 8)),
        );

        engine.emit(
            Diagnostic::new(DiagnosticLevel::Error, "N003", "Missing closing brace")
                .with_location(SourceLocation::new("main.nano", 7, 1)),
        );

        assert_eq!(engine.error_count(), 3);
        assert!(engine.has_errors());

        let output = engine.render();

        assert!(output.contains("N001"));
        assert!(output.contains("N002"));
        assert!(output.contains("N003"));
    }

    #[test]
    fn test_duplicate_diagnostic_suppression() {
        let mut engine = DiagnosticEngine::new();

        engine.error("N001", "Undefined identifier");
        engine.error("N001", "Undefined identifier");

        assert_eq!(engine.error_count(), 1);
    }

    #[test]
    fn test_clear_diagnostics() {
        let mut engine = DiagnosticEngine::new();

        engine.error("N001", "Undefined identifier");
        engine.clear();

        assert!(!engine.has_errors());
        assert_eq!(engine.diagnostics().len(), 0);
    }
}

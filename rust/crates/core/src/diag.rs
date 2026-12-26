use serde::Serialize;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// Where something is. Lines and columns count from 1, in characters.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Span {
    pub file: std::sync::Arc<str>,
    pub line: u32,
    pub col: u32,
    pub len: u32,
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub at: Span,
    pub message: String,
    /// The name to use instead, when one is close.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggest: Option<String>,
}

impl Diagnostic {
    pub fn error(code: &'static str, at: &Span, message: impl Into<String>) -> Self {
        Self { severity: Severity::Error, code, at: at.clone(), message: message.into(), suggest: None }
    }
    pub fn warning(code: &'static str, at: &Span, message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, ..Self::error(code, at, message) }
    }
    /// Whether it stops a drawing. An E8 is about the design and not the
    /// source, such as an open decision, so it fails `check` and still draws.
    pub fn blocks(&self) -> bool {
        self.severity == Severity::Error && !self.code.starts_with("E8")
    }
    /// Whether it's about a rule, a waiver, a decision or access.
    pub fn governs(&self) -> bool {
        self.code[1..].starts_with('8')
    }
    pub fn suggest(mut self, s: Option<String>) -> Self {
        self.suggest = s;
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = if self.severity == Severity::Warning { "warning: " } else { "" };
        write!(f, "{}: {word}{}", self.at, self.message)?;
        match &self.suggest {
            Some(s) => write!(f, ", did you mean `{s}`? [{}]", self.code),
            None => write!(f, " [{}]", self.code),
        }
    }
}

pub type Result<T> = std::result::Result<T, Box<Diagnostic>>;

pub fn fail<T>(code: &'static str, at: &Span, message: impl Into<String>) -> Result<T> {
    Err(Box::new(Diagnostic::error(code, at, message)))
}

//! Allows easy formatting and printing of errors to stderr.

use std::{error::Error, fmt::Display};

#[derive(Debug)]
/// Extra textual context for an error.
pub struct ContextualizedError<'a> {
    context: String,
    source: &'a (dyn Error + 'static),
}
impl<'a> ContextualizedError<'a> {
    pub fn new(context: String, source: &'a (dyn Error + 'static)) -> Self {
        Self { context, source }
    }
}
impl<'a> Display for ContextualizedError<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.context)
    }
}
impl<'a> Error for ContextualizedError<'a> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.source)
    }
}
pub trait ErrorContext {
    fn with_context<'a>(&'a self, s: impl FnOnce() -> String) -> ContextualizedError<'a>;
}
impl<T: Error + 'static> ErrorContext for T {
    fn with_context<'a>(&'a self, s: impl FnOnce() -> String) -> ContextualizedError<'a> {
        ContextualizedError::new(s(), self)
    }
}
/// Handle the formatting and printing of an error.
pub fn print_err(err: &dyn Error) {
    eprintln!("error: {err}");
    let mut source = err.source();
    while let Some(s) = source {
        eprintln!("  cause: {s}");
        source = s.source();
    }
}

use serde::Serialize;
use std::path::Path;

#[derive(Debug, thiserror::Error, Serialize)]
#[error("{code}: {message}")]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
    pub path: Option<String>,
}

impl AppError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), path: None }
    }
    pub fn at(mut self, p: &Path) -> Self {
        self.path = Some(p.to_string_lossy().into_owned());
        self
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::new("io", e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, AppError>;

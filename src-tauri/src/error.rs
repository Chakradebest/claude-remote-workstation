use serde::Serialize;

/// A failure the interface can explain. `code` chooses the message, `detail` is shown with it.
#[derive(Debug, Serialize, PartialEq)]
pub struct AppError {
    pub code: &'static str,
    pub detail: String,
}

pub type Result<T> = std::result::Result<T, AppError>;

pub fn error(code: &'static str, detail: impl ToString) -> AppError {
    AppError { code, detail: detail.to_string() }
}

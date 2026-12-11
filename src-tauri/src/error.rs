//! Errors returned to the frontend.
//!
//! They serialize as `{ "kind": "validation", "errors": { field: message } }`
//! for form errors, or `{ "kind": "message", "message": "..." }` otherwise.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

/// Validation messages keyed by field, e.g. `materials.0.quantity`.
pub type FieldErrors = BTreeMap<String, String>;

#[derive(Debug)]
pub enum AppError {
    Validation(FieldErrors),
    NotFound,
    /// Nobody is signed in (or the account was turned off).
    Unauthenticated,
    /// A rule the user can fix, such as deleting a material that is in use.
    Rule(String),
    Database(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    fn message(&self) -> String {
        match self {
            AppError::Validation(_) => "The given data was invalid.".into(),
            AppError::NotFound => "Not found.".into(),
            AppError::Unauthenticated => "Please sign in.".into(),
            AppError::Rule(message) => message.clone(),
            AppError::Database(message) => format!("Database error: {message}"),
        }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        match error {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound,
            other => AppError::Database(other.to_string()),
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        match self {
            AppError::Validation(errors) => {
                state.serialize_field("kind", "validation")?;
                state.serialize_field("errors", errors)?;
            }
            other => {
                state.serialize_field("kind", "message")?;
                state.serialize_field("message", &other.message())?;
            }
        }
        state.end()
    }
}

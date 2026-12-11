//! Form validation with clear, field-level messages.
//!
//! Strings are trimmed and empty strings count as missing. Numbers may arrive
//! as JSON numbers or numeric strings, as form inputs send them.

use crate::error::{AppError, AppResult, FieldErrors};
use serde_json::Value;

pub struct Validator<'a> {
    input: &'a Value,
    errors: FieldErrors,
}

/// "materials.0.quantity" → "quantity", "unit_price" → "unit price".
fn label(field: &str) -> String {
    field.rsplit('.').next().unwrap_or(field).replace('_', " ")
}

impl<'a> Validator<'a> {
    pub fn new(input: &'a Value) -> Self {
        Validator { input, errors: FieldErrors::new() }
    }

    /// The raw value at a dotted path such as "costs.0.name".
    fn value(&self, path: &str) -> &'a Value {
        path.split('.').fold(self.input, |value, key| match key.parse::<usize>() {
            Ok(index) if value.is_array() => &value[index],
            _ => &value[key],
        })
    }

    /// Record an error, keeping the first one for each field.
    pub fn fail(&mut self, field: &str, message: impl Into<String>) {
        self.errors.entry(field.to_string()).or_insert_with(|| message.into());
    }

    pub fn has_error(&self, field: &str) -> bool {
        self.errors.contains_key(field)
    }

    /// The number of rows in an optional list field.
    pub fn len(&self, field: &str) -> usize {
        self.value(field).as_array().map_or(0, Vec::len)
    }

    /// A required string of at most `max` characters, trimmed.
    pub fn string(&mut self, field: &str, max: usize) -> String {
        let value = self.optional_string(field, max);
        if value.is_none() {
            self.fail(field, format!("The {} field is required.", label(field)));
        }
        value.unwrap_or_default()
    }

    /// An optional string of at most `max` characters; empty means none.
    pub fn optional_string(&mut self, field: &str, max: usize) -> Option<String> {
        let text = match self.value(field) {
            Value::String(text) => text.trim().to_string(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        };
        if text.is_empty() {
            return None;
        }
        if text.chars().count() > max {
            self.fail(field, format!("The {} field must not be greater than {max} characters.", label(field)));
        }
        Some(text)
    }

    /// A required number between `min` and `max` (inclusive).
    pub fn number(&mut self, field: &str, min: f64, max: f64) -> f64 {
        let raw = self.value(field);
        if raw.is_null() || raw.as_str().is_some_and(|text| text.trim().is_empty()) {
            self.fail(field, format!("The {} field is required.", label(field)));
            return 0.0;
        }

        let number = match raw {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse::<f64>().ok(),
            _ => None,
        };
        let Some(number) = number.filter(|n| n.is_finite()) else {
            self.fail(field, format!("The {} field must be a number.", label(field)));
            return 0.0;
        };

        if number < min {
            self.fail(field, format!("The {} field must be at least {min}.", label(field)));
        } else if number > max {
            self.fail(field, format!("The {} field must not be greater than {max}.", label(field)));
        }
        number
    }

    /// A required whole number between `min` and `max`.
    pub fn integer(&mut self, field: &str, min: i64, max: i64) -> i64 {
        let number = self.number(field, min as f64, max as f64);
        if number.fract() != 0.0 {
            self.fail(field, format!("The {} field must be an integer.", label(field)));
        }
        number as i64
    }

    /// A required value that must be one of `options`.
    pub fn one_of(&mut self, field: &str, options: &[&str]) -> String {
        let value = self.string(field, 255);
        if !value.is_empty() && !options.contains(&value.as_str()) {
            self.fail(field, format!("The selected {} is invalid.", label(field)));
        }
        value
    }

    /// Finish: the errors, if there are any.
    pub fn finish(self) -> AppResult<()> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(AppError::Validation(self.errors))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reports_missing_and_out_of_range_fields() {
        let input = json!({ "name": "  ", "unit_price": "-1", "rows": [{ "quantity": "abc" }] });
        let mut v = Validator::new(&input);
        v.string("name", 255);
        v.number("unit_price", 0.0, 100.0);
        v.number("rows.0.quantity", 0.0, 10.0);

        let Err(AppError::Validation(errors)) = v.finish() else { panic!("expected errors") };
        assert_eq!(errors["name"], "The name field is required.");
        assert_eq!(errors["unit_price"], "The unit price field must be at least 0.");
        assert_eq!(errors["rows.0.quantity"], "The quantity field must be a number.");
    }

    #[test]
    fn accepts_numbers_sent_as_strings() {
        let input = json!({ "price": "12.50", "pieces": 3 });
        let mut v = Validator::new(&input);
        assert_eq!(v.number("price", 0.0, 100.0), 12.5);
        assert_eq!(v.integer("pieces", 0, 10), 3);
        assert!(v.finish().is_ok());
    }
}

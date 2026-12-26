//! Port of Symfony\Component\Mime\Part\Multipart\FormDataPart (RFC 7578):
//! the fields and how they become parts. The part itself is a
//! [`MultipartPart`](crate::part::MultipartPart) of kind `FormData`.
//!
//! The fields are a PHP array: [`FormKey`]s (a numeric string key is an
//! int key, as in PHP) and [`FormValue`]s.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/Multipart/FormDataPart.php

use crate::exception::{Class, Error, Result};
use crate::part::{Part, TextPart};

pub(crate) const CLASS: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\FormDataPart";

/// A PHP array key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormKey {
    Int(i64),
    String(Vec<u8>),
}

impl FormKey {
    fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Int(i) => i.to_string().into_bytes(),
            Self::String(s) => s.clone(),
        }
    }
}

impl From<i64> for FormKey {
    fn from(key: i64) -> Self {
        Self::Int(key)
    }
}

impl From<&str> for FormKey {
    /// PHP's key cast: a decimal integer string (no sign but `-`, no
    /// leading zero, in range) is an int key.
    fn from(key: &str) -> Self {
        let digits = key.strip_prefix('-').unwrap_or(key);
        let canonical = !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && (digits == "0" || !digits.starts_with('0'))
            && key != "-0";
        match key.parse::<i64>() {
            Ok(i) if canonical => Self::Int(i),
            _ => Self::String(key.as_bytes().to_vec()),
        }
    }
}

/// A form field value: a string, a `TextPart` (or `DataPart`), or an
/// array of fields.
#[derive(Debug, Clone, PartialEq)]
pub enum FormValue {
    String(Vec<u8>),
    Part(Box<Part>),
    Array(Vec<(FormKey, Self)>),
}

impl From<&str> for FormValue {
    fn from(value: &str) -> Self {
        Self::String(value.as_bytes().to_vec())
    }
}

impl From<String> for FormValue {
    fn from(value: String) -> Self {
        Self::String(value.into_bytes())
    }
}

impl From<Part> for FormValue {
    fn from(value: Part) -> Self {
        Self::Part(Box::new(value))
    }
}

impl From<TextPart> for FormValue {
    fn from(value: TextPart) -> Self {
        Self::Part(Box::new(Part::Text(value)))
    }
}

impl From<crate::part::DataPart> for FormValue {
    fn from(value: crate::part::DataPart) -> Self {
        Self::Part(Box::new(Part::Data(value)))
    }
}

impl FormValue {
    /// A PHP list: keys 0, 1, 2, ...
    pub fn list(values: impl IntoIterator<Item = Self>) -> Self {
        Self::Array(
            values
                .into_iter()
                .zip(0..)
                .map(|(v, i)| (FormKey::Int(i), v))
                .collect(),
        )
    }

    /// An array with keys.
    pub fn array<K: Into<FormKey>>(entries: impl IntoIterator<Item = (K, Self)>) -> Self {
        Self::Array(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
}

/// `configurePart()`: `form-data`, the name and unfolded headers. Parts
/// created without an explicit encoding use `8bit` with the `form-data`
/// disposition.
fn configure(name: &[u8], part: &mut TextPart) {
    part.set_disposition("form-data");
    part.set_name(name);
    part.get_headers_mut().set_max_line_length(i64::MAX);
}

fn prepare(
    item: &FormValue,
    key: &FormKey,
    root: Option<&[u8]>,
    values: &mut Vec<Part>,
) -> Result<()> {
    let (key, item) = match (root, key, item) {
        (None, FormKey::Int(_), FormValue::Array(entries)) => {
            let [(key, item)] = entries.as_slice() else {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        "Form field values with integer keys can only have one array element, the key being the field name and the value being the field value, {} provided.",
                        entries.len()
                    ),
                ));
            };
            (key, item)
        }
        _ => (key, item),
    };

    let field_name = match root {
        Some(root) => {
            let mut name = root.to_vec();
            name.push(b'[');
            name.extend_from_slice(&key.to_bytes());
            name.push(b']');
            name
        }
        None => key.to_bytes(),
    };

    match item {
        FormValue::Array(entries) => {
            for (k, v) in entries {
                prepare(v, k, Some(&field_name), values)?;
            }
        }
        FormValue::String(value) => {
            let mut part = TextPart::new(value.clone(), Some("utf-8"), "plain", Some("8bit"))?;
            configure(&field_name, &mut part);
            values.push(Part::Text(part));
        }
        FormValue::Part(part) => match &**part {
            Part::Text(part) => {
                let mut part = part.clone();
                configure(&field_name, &mut part);
                values.push(Part::Text(part));
            }
            Part::Data(part) => {
                let mut part = part.clone();
                configure(&field_name, part.as_text_part_mut());
                values.push(Part::Data(part));
            }
            other => {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        "The value of the form field \"{}\" can only be a string, an array, or an instance of TextPart, \"{}\" given.",
                        String::from_utf8_lossy(&field_name),
                        other.class()
                    ),
                ));
            }
        },
    }
    Ok(())
}

/// `getParts()` of a `FormDataPart`: `prepareFields($fields)`.
pub(crate) fn prepare_fields(fields: &[(FormKey, FormValue)]) -> Result<Vec<Part>> {
    let mut values = Vec::new();
    for (key, item) in fields {
        prepare(item, key, None, &mut values)?;
    }
    Ok(values)
}

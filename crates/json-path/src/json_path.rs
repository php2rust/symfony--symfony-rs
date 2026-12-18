//! `JsonPath`: builds a `JSONPath` query.
//!
//! Upstream: symfony/json-path JsonPath.php

use std::fmt;
use std::fmt::Write as _;

/// `JsonPath`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JsonPath {
    path: String,
}

impl Default for JsonPath {
    fn default() -> Self {
        Self::new("$")
    }
}

impl JsonPath {
    /// `new JsonPath($path)`.
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }

    fn with(&self, suffix: &str) -> Self {
        Self::new(format!("{}{suffix}", self.path))
    }

    /// `key($key)`.
    #[must_use]
    pub fn key(&self, key: &str) -> Self {
        self.with(&format!("[\"{}\"]", escape_key(key)))
    }

    /// `index($index)`.
    #[must_use]
    pub fn index(&self, index: i64) -> Self {
        self.with(&format!("[{index}]"))
    }

    /// `deepScan()`.
    #[must_use]
    pub fn deep_scan(&self) -> Self {
        self.with("..")
    }

    /// `all()`.
    #[must_use]
    pub fn all(&self) -> Self {
        self.with("[*]")
    }

    /// `first()`.
    #[must_use]
    pub fn first(&self) -> Self {
        self.with("[0]")
    }

    /// `last()`.
    #[must_use]
    pub fn last(&self) -> Self {
        self.with("[-1]")
    }

    /// `slice($start, $end, $step)`.
    #[must_use]
    pub fn slice(&self, start: i64, end: Option<i64>, step: Option<i64>) -> Self {
        let mut slice = format!(
            "{start}:{}",
            end.map_or_else(String::new, |end| end.to_string())
        );
        if let Some(step) = step {
            slice.push(':');
            slice.push_str(&step.to_string());
        }
        self.with(&format!("[{slice}]"))
    }

    /// `filter($expression)`.
    #[must_use]
    pub fn filter(&self, expression: &str) -> Self {
        self.with(&format!("[?({expression})]"))
    }

    /// `(string) $path`.
    pub fn as_str(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for JsonPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)
    }
}

impl From<&str> for JsonPath {
    fn from(path: &str) -> Self {
        Self::new(path)
    }
}

impl From<String> for JsonPath {
    fn from(path: String) -> Self {
        Self::new(path)
    }
}

/// `escapeKey($key)`.
fn escape_key(key: &str) -> String {
    let mut escaped = String::with_capacity(key.len());
    for c in key.chars() {
        match c {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '\u{8}' => escaped.push_str("\\b"),
            '\u{c}' => escaped.push_str("\\f"),
            c if u32::from(c) <= 31 => {
                let _ = write!(escaped, "\\u{:04x}", u32::from(c));
            }
            c => escaped.push(c),
        }
    }
    escaped
}

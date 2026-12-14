//! PHP functions the generators use to write PHP code, and the closures
//! of value transformers.
//!
//! Upstream: none

pub mod closure;

pub use closure::Closure;

/// `var_export($string, true)`: a single-quoted PHP string.
pub fn var_export_string(string: &str) -> String {
    let mut out = String::with_capacity(string.len() + 2);
    out.push('\'');
    for c in string.chars() {
        if matches!(c, '\'' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('\'');
    out
}

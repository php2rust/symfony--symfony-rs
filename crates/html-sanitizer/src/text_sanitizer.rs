//! The text sanitizers: HTML entity encoding and URL checks.
//!
//! Upstream: none

pub mod string_sanitizer;
pub mod url_sanitizer;

/// A built-in pattern; an invalid one is a bug in this crate.
pub(crate) fn built_in(pattern: &str) -> regex::bytes::Regex {
    match regex::bytes::Regex::new(pattern) {
        Ok(regex) => regex,
        Err(e) => panic!("invalid built-in pattern {pattern}: {e}"),
    }
}

/// [`built_in`] for patterns that match text.
pub(crate) fn built_in_text(pattern: &str) -> regex::Regex {
    match regex::Regex::new(pattern) {
        Ok(regex) => regex,
        Err(e) => panic!("invalid built-in pattern {pattern}: {e}"),
    }
}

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

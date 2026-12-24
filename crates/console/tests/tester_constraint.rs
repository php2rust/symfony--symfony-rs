//! What the `Tester\Constraint` tests share.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_rustfony_console::tester::constraint::{Constraint, ExpectationFailed};

pub(crate) type R = Result<(), ExpectationFailed>;

/// `expectExceptionMessageMatches('/Failed asserting that <what>\..*<expected>/s')`.
pub(crate) fn assert_fails(
    constraint: &dyn Constraint<i64>,
    what: &str,
    expected: &str,
    exit_code: i64,
) {
    let error = constraint
        .evaluate(&exit_code, "", false)
        .expect_err("ExpectationFailedException");
    let pattern = fancy_regex::Regex::new(&format!(
        "(?s)Failed asserting that {}\\..*{}",
        fancy_regex::escape(what),
        fancy_regex::escape(expected)
    ))
    .expect("regex");
    assert!(pattern.is_match(&error.0).expect("match"), "{error}");
}

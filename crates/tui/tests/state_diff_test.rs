//! Upstream: symfony/tui Tests/StateDiffTest.php

use rstest::rstest;

use crate::state_diff::{Failure, StateDiff, Stats};
use crate::support::assert_contains;

#[test]
fn testIdenticalOutputs() {
    let output = b"Line 1\nLine 2\nLine 3";

    let result = StateDiff::compare(output, output);

    assert!(result.identical);
    assert_eq!("Outputs are identical", result.summary);
    assert_eq!(0, result.diff_lines.len());
    assert_eq!(b"", result.diff_text.as_slice());
    assert_eq!(
        Stats {
            added: 0,
            removed: 0,
            changed: 0,
            unchanged: 0
        },
        result.stats
    );
}

#[test]
fn testAddedLines() {
    let expected = b"Line 1\nLine 2";
    let actual = b"Line 1\nLine 2\nLine 3";

    let result = StateDiff::compare(expected, actual);

    assert!(!result.identical);
    assert_eq!(1, result.stats.added);
    assert_eq!(0, result.stats.removed);
    assert_contains("+Line 3", &result.diff_text);
}

#[test]
fn testRemovedLines() {
    let expected = b"Line 1\nLine 2\nLine 3";
    let actual = b"Line 1\nLine 2";

    let result = StateDiff::compare(expected, actual);

    assert!(!result.identical);
    assert_eq!(0, result.stats.added);
    assert_eq!(1, result.stats.removed);
    assert_contains("-Line 3", &result.diff_text);
}

#[test]
fn testChangedLines() {
    let expected = b"Line 1\nOld Line\nLine 3";
    let actual = b"Line 1\nNew Line\nLine 3";

    let result = StateDiff::compare(expected, actual);

    assert!(!result.identical);
    assert_eq!(1, result.stats.changed);
    assert_contains("-Old Line", &result.diff_text);
    assert_contains("+New Line", &result.diff_text);
}

#[test]
fn testComplexDiff() {
    let expected = b"Header\nLine A\nLine B\nLine C\nFooter";
    let actual = b"Header\nLine A\nLine B Modified\nLine D\nFooter";

    let result = StateDiff::compare(expected, actual);

    assert!(!result.identical);
    // Changed: Line B -> Line B Modified
    // Changed: Line C -> Line D
    assert!(0 < result.stats.changed + result.stats.added + result.stats.removed);
}

#[test]
fn testSideBySide() {
    let expected = b"Line 1\nLine 2";
    let actual = b"Line 1\nDifferent";

    let result = StateDiff::side_by_side(expected, actual, 60);

    assert_contains("Expected", &result);
    assert_contains("Actual", &result);
    assert_contains("Line 1", &result);
    assert_contains("Different", &result);
}

#[test]
fn testHtmlReport() {
    let failures = [(
        "test_step01",
        Failure {
            expected: b"Line 1\nLine 2".to_vec(),
            actual: b"Line 1\nModified".to_vec(),
            step: b"initial".to_vec(),
            ..Failure::default()
        },
    )];

    let html = StateDiff::generate_html_report(&failures, &[], 2, 1, "Test Report");

    assert_contains("<!DOCTYPE html>", &html);
    assert_contains("Test Report", &html);
    assert_contains("test_step01", &html);
    assert_contains("diff-changed", &html);
    assert_contains("1/2 steps passed", &html);
}

#[rstest]
#[case::both_empty(b"", b"", true)]
#[case::empty_expected(b"", b"Line 1\nLine 2", false)]
#[case::empty_actual(b"Line 1\nLine 2", b"", false)]
fn testEmptyInputEdgeCases(
    #[case] expected: &[u8],
    #[case] actual: &[u8],
    #[case] identical: bool,
) {
    let result = StateDiff::compare(expected, actual);

    assert_eq!(identical, result.identical);
}

#[test]
fn testUnifiedDiffFormat() {
    let expected = b"A\nB\nC";
    let actual = b"A\nX\nC";

    let result = StateDiff::compare(expected, actual);

    assert_contains("--- expected", &result.diff_text);
    assert_contains("+++ actual", &result.diff_text);
    assert_contains("@@", &result.diff_text);
}

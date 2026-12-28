//! Port of upstream's `JsonPathTokenizerTest`: each test replays the
//! `tokenize()` calls PHP made when running it (see `support.rs`).
//!
//! Upstream: symfony/json-path Tests/Tokenizer/JsonPathTokenizerTest.php

use php2rs_rustfony_json_path::JsonPath;
use php2rs_rustfony_json_path::tokenizer::JsonPathTokenizer;

use crate::support::{Context, replay};

#[test]
fn test_simple_path() {
    replay(
        "JsonPathTokenizerTest",
        "testSimplePath",
        &Context::default(),
    );
}

#[test]
fn test_bracket_notation() {
    replay(
        "JsonPathTokenizerTest",
        "testBracketNotation",
        &Context::default(),
    );
}

#[test]
fn test_filter_expressions() {
    replay(
        "JsonPathTokenizerTest",
        "testFilterExpressions",
        &Context::default(),
    );
}

#[test]
fn test_invalid_filter_next_to_string_literal_throws() {
    replay(
        "JsonPathTokenizerTest",
        "testInvalidFilterNextToStringLiteralThrows",
        &Context::default(),
    );
}

#[test]
fn test_complex_paths() {
    replay(
        "JsonPathTokenizerTest",
        "testComplexPaths",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_empty_expression() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForEmptyExpression",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_when_not_starting_with_dollar() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionWhenNotStartingWithDollar",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_unmatched_closing_bracket() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForUnmatchedClosingBracket",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_empty_brackets() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForEmptyBrackets",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_unexpected_chars_before_filter() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForUnexpectedCharsBeforeFilter",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_unmatched_parenthesis_in_filter() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForUnmatchedParenthesisInFilter",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_path_ending_with_dot() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForPathEndingWithDot",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_bracket_after_single_dot() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForBracketAfterSingleDot",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_trailing_descendant_segment() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForTrailingDescendantSegment",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_selector_without_dot() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForSelectorWithoutDot",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_unclosed_bracket() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForUnclosedBracket",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_unclosed_string_literal() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForUnclosedStringLiteral",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_unclosed_single_quoted_string() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForUnclosedSingleQuotedString",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_nested_unmatched_brackets() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForNestedUnmatchedBrackets",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_multiple_unmatched_closing_brackets() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForMultipleUnmatchedClosingBrackets",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_invalid_filter_syntax() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForInvalidFilterSyntax",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_too_long_filter_expression() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForTooLongFilterExpression",
        &Context {
            large_strings: vec![format!("$[?{}]", vec!["@.a==1"; 20000].join("&&"))],
            ..Context::default()
        },
    );
}

#[test]
fn test_tokenize_accepts_filter_expression_of_maximum_length() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeAcceptsFilterExpressionOfMaximumLength",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_too_deeply_nested_filter_expression() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForTooDeeplyNestedFilterExpression",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_accepts_filter_expression_of_maximum_depth() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeAcceptsFilterExpressionOfMaximumDepth",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_long_filter_expression_under_low_backtrack_limit() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeLongFilterExpressionUnderLowBacktrackLimit",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_invalid_long_filter_expression_under_low_backtrack_limit() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForInvalidLongFilterExpressionUnderLowBacktrackLimit",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_consecutive_dots_without_recursive() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForConsecutiveDotsWithoutRecursive",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_throws_exception_for_non_singular_relative_query_function_argument() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForNonSingularRelativeQueryFunctionArgument",
        &Context::default(),
    );
}

#[test]
fn test_utf8_valid_chars() {
    replay(
        "JsonPathTokenizerTest",
        "testUtf8ValidChars",
        &Context::default(),
    );
}

/// The dataset "ending control char" (`"test\xFF\xFA"`) is not replayed:
/// a Rust query is a `str`, which cannot hold bytes that are not UTF-8.
#[test]
fn test_utf8_invalid_property_name() {
    replay(
        "JsonPathTokenizerTest",
        "testUtf8InvalidPropertyName",
        &Context {
            skipped_datasets: vec!["ending control char"],
            ..Context::default()
        },
    );
}

#[test]
fn test_tokenize_throws_exception_for_whitespace_after_dot() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeThrowsExceptionForWhitespaceAfterDot",
        &Context::default(),
    );
}

#[test]
fn test_quoted_true_false_null_should_not_throw() {
    replay(
        "JsonPathTokenizerTest",
        "testQuotedTrueFalseNullShouldNotThrow",
        &Context::default(),
    );
}

#[test]
fn test_invalid_escape_sequence_throws() {
    replay(
        "JsonPathTokenizerTest",
        "testInvalidEscapeSequenceThrows",
        &Context::default(),
    );
}

#[test]
fn test_valid_surrogate_pair_after_escaped_backslash() {
    replay(
        "JsonPathTokenizerTest",
        "testValidSurrogatePairAfterEscapedBackslash",
        &Context::default(),
    );
}

#[test]
fn test_tokenize_long_run_of_escaped_backslashes() {
    replay(
        "JsonPathTokenizerTest",
        "testTokenizeLongRunOfEscapedBackslashes",
        &Context::default(),
    );

    let start = std::time::Instant::now();
    let tokens =
        JsonPathTokenizer::tokenize(&JsonPath::new(format!("$[\"{}\"]", "\\\\".repeat(15000))))
            .unwrap();

    assert!(start.elapsed().as_secs_f64() < 1.0);
    assert_eq!(
        vec![format!("\"{}\"", "\\\\".repeat(15000))],
        tokens
            .into_iter()
            .map(|token| token.value)
            .collect::<Vec<_>>()
    );
}

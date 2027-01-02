//! Port of upstream's `JsonCrawlerTest`: each test replays the crawls PHP
//! made when running it (see `support.rs`).
//!
//! Upstream: symfony/json-path Tests/JsonCrawlerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_path::{Error, JsonCrawler, JsonCrawlerInterface, JsonPath};
use symfony_json_streamer::stream::Stream;

use crate::support::{Context, functions, json_list, replay, upper};

/// A PHP value written as JSON, objects as arrays.
fn php(json: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap()
}

fn list(nodes: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(nodes))
}

/// The time `find()` takes, as upstream measures the CPU time of it.
fn time_of_find(json: &str, query: &str) -> f64 {
    let mut crawler = JsonCrawler::new(json);
    let start = std::time::Instant::now();
    let _ = crawler.find(query);
    start.elapsed().as_secs_f64()
}

/// `provideTooLongQueries()`.
fn too_long_queries() -> Vec<String> {
    vec![
        format!("$.a{}", " ".repeat(1_000_000)),
        format!("$[{}]", vec!["?@.a"; 30_000].join(",")),
        format!("$.a{}", " ".repeat(99_998)),
        JsonPath::default().key(&"a".repeat(100_000)).to_string(),
    ]
}

#[test]
fn test_not_string_or_resource_throws() {
    let error: Error = JsonCrawler::from_value(&Value::Int(42)).expect_err("an int is no JSON");

    assert_eq!(
        error.class().name(),
        "Symfony\\Component\\JsonPath\\Exception\\InvalidArgumentException"
    );
    assert_eq!(error.message(), "Expected string or resource, got \"int\".");
}

#[test]
fn test_invalid_input_json() {
    replay(
        "JsonCrawlerTest",
        "testInvalidInputJson",
        &Context::default(),
    );
}

#[test]
fn test_json_path_crawler_creates_json_crawler() {
    replay(
        "JsonCrawlerTest",
        "testJsonPathCrawlerCreatesJsonCrawler",
        &Context {
            functions: functions([("upper", upper())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_all_authors() {
    replay("JsonCrawlerTest", "testAllAuthors", &Context::default());
}

#[test]
fn test_all_authors_with_brackets() {
    replay(
        "JsonCrawlerTest",
        "testAllAuthorsWithBrackets",
        &Context::default(),
    );
}

#[test]
fn test_all_things_in_store() {
    replay(
        "JsonCrawlerTest",
        "testAllThingsInStore",
        &Context::default(),
    );
}

#[test]
fn test_all_things_in_store_with_brackets() {
    replay(
        "JsonCrawlerTest",
        "testAllThingsInStoreWithBrackets",
        &Context::default(),
    );
}

#[test]
fn test_escaped_double_quotes_in_field_name() {
    replay(
        "JsonCrawlerTest",
        "testEscapedDoubleQuotesInFieldName",
        &Context::default(),
    );
}

#[test]
fn test_multiple_keys_at_once() {
    replay(
        "JsonCrawlerTest",
        "testMultipleKeysAtOnce",
        &Context::default(),
    );
}

#[test]
fn test_multiple_keys_at_once_on_array() {
    replay(
        "JsonCrawlerTest",
        "testMultipleKeysAtOnceOnArray",
        &Context::default(),
    );
}

#[test]
fn test_name_selectors_on_nested_arrays() {
    replay(
        "JsonCrawlerTest",
        "testNameSelectorsOnNestedArrays",
        &Context::default(),
    );
}

#[test]
fn test_basic_name_selector() {
    replay(
        "JsonCrawlerTest",
        "testBasicNameSelector",
        &Context::default(),
    );
}

#[test]
fn test_basic_name_selector_with_brackts() {
    replay(
        "JsonCrawlerTest",
        "testBasicNameSelectorWithBrackts",
        &Context::default(),
    );
}

#[test]
fn test_all_prices() {
    replay("JsonCrawlerTest", "testAllPrices", &Context::default());
}

#[test]
fn test_specific_book_by_index() {
    replay(
        "JsonCrawlerTest",
        "testSpecificBookByIndex",
        &Context::default(),
    );
}

#[test]
fn test_last_book_in_order() {
    replay(
        "JsonCrawlerTest",
        "testLastBookInOrder",
        &Context::default(),
    );
}

#[test]
fn test_first_two_books() {
    replay("JsonCrawlerTest", "testFirstTwoBooks", &Context::default());
}

#[test]
fn test_books_with_isbn() {
    replay("JsonCrawlerTest", "testBooksWithIsbn", &Context::default());
}

#[test]
fn test_books_with_publisher_address() {
    replay(
        "JsonCrawlerTest",
        "testBooksWithPublisherAddress",
        &Context::default(),
    );
}

#[test]
fn test_books_with_brackets_and_filter() {
    replay(
        "JsonCrawlerTest",
        "testBooksWithBracketsAndFilter",
        &Context::default(),
    );
}

#[test]
fn test_books_less_than_ten_dollars() {
    replay(
        "JsonCrawlerTest",
        "testBooksLessThanTenDollars",
        &Context::default(),
    );
}

#[test]
fn test_recursive_wildcard() {
    replay(
        "JsonCrawlerTest",
        "testRecursiveWildcard",
        &Context::default(),
    );
}

#[test]
fn test_descendant_filter_with_string_literal() {
    replay(
        "JsonCrawlerTest",
        "testDescendantFilterWithStringLiteral",
        &Context::default(),
    );
}

#[test]
fn test_descendant_selector_list_on_arrays() {
    replay(
        "JsonCrawlerTest",
        "testDescendantSelectorListOnArrays",
        &Context::default(),
    );
}

#[test]
fn test_slice_with_step() {
    replay("JsonCrawlerTest", "testSliceWithStep", &Context::default());
}

#[test]
fn test_negative_slice() {
    replay("JsonCrawlerTest", "testNegativeSlice", &Context::default());
}

#[test]
fn test_boolean_and_null_values() {
    replay(
        "JsonCrawlerTest",
        "testBooleanAndNullValues",
        &Context::default(),
    );
}

#[test]
fn test_null_array_elements_are_selected() {
    replay(
        "JsonCrawlerTest",
        "testNullArrayElementsAreSelected",
        &Context::default(),
    );
}

#[test]
fn test_full_array_slice() {
    replay("JsonCrawlerTest", "testFullArraySlice", &Context::default());
}

#[test]
fn test_reverse_array_slice() {
    replay(
        "JsonCrawlerTest",
        "testReverseArraySlice",
        &Context::default(),
    );
}

#[test]
fn test_last_two_elements_slice() {
    replay(
        "JsonCrawlerTest",
        "testLastTwoElementsSlice",
        &Context::default(),
    );
}

#[test]
fn test_all_but_last_two_elements_slice() {
    replay(
        "JsonCrawlerTest",
        "testAllButLastTwoElementsSlice",
        &Context::default(),
    );
}

#[test]
fn test_every_second_element_slice() {
    replay(
        "JsonCrawlerTest",
        "testEverySecondElementSlice",
        &Context::default(),
    );
}

#[test]
fn test_every_second_element_reverse_slice() {
    replay(
        "JsonCrawlerTest",
        "testEverySecondElementReverseSlice",
        &Context::default(),
    );
}

#[test]
fn test_every_second_element_reverse_slice_and_brackets() {
    replay(
        "JsonCrawlerTest",
        "testEverySecondElementReverseSliceAndBrackets",
        &Context::default(),
    );
}

#[test]
fn test_slice_in_selector_list() {
    replay(
        "JsonCrawlerTest",
        "testSliceInSelectorList",
        &Context::default(),
    );
}

#[test]
fn test_slice_with_a_sign_without_digits_throws() {
    replay(
        "JsonCrawlerTest",
        "testSliceWithASignWithoutDigitsThrows",
        &Context::default(),
    );
}

#[test]
fn test_empty_results() {
    replay("JsonCrawlerTest", "testEmptyResults", &Context::default());
}

#[test]
fn test_negative_indices_edge_cases() {
    replay(
        "JsonCrawlerTest",
        "testNegativeIndicesEdgeCases",
        &Context::default(),
    );
}

#[test]
fn test_negative_step_slice_starting_before_first_element() {
    replay(
        "JsonCrawlerTest",
        "testNegativeStepSliceStartingBeforeFirstElement",
        &Context::default(),
    );
}

#[test]
fn test_invalid_slice_selector_throws_on_object() {
    replay(
        "JsonCrawlerTest",
        "testInvalidSliceSelectorThrowsOnObject",
        &Context::default(),
    );
}

#[test]
fn test_empty_selectors_and_arguments_throw() {
    replay(
        "JsonCrawlerTest",
        "testEmptySelectorsAndArgumentsThrow",
        &Context::default(),
    );
}

#[test]
fn test_invalid_selector_in_selector_list_throws() {
    replay(
        "JsonCrawlerTest",
        "testInvalidSelectorInSelectorListThrows",
        &Context::default(),
    );
}

#[test]
fn test_adjacent_string_literals_are_not_one_name() {
    replay(
        "JsonCrawlerTest",
        "testAdjacentStringLiteralsAreNotOneName",
        &Context::default(),
    );
}

#[test]
fn test_control_character_that_is_not_whitespace_throws() {
    replay(
        "JsonCrawlerTest",
        "testControlCharacterThatIsNotWhitespaceThrows",
        &Context::default(),
    );
}

#[test]
fn test_error_message_ends_with_a_single_period() {
    replay(
        "JsonCrawlerTest",
        "testErrorMessageEndsWithASinglePeriod",
        &Context::default(),
    );
}

#[test]
fn test_filter_with_function_call_and_index_selectors() {
    replay(
        "JsonCrawlerTest",
        "testFilterWithFunctionCallAndIndexSelectors",
        &Context::default(),
    );
}

#[test]
fn test_invalid_escape_sequence_in_unevaluated_filter_throws() {
    replay(
        "JsonCrawlerTest",
        "testInvalidEscapeSequenceInUnevaluatedFilterThrows",
        &Context::default(),
    );
}

#[test]
fn test_filter_after_other_selectors() {
    replay(
        "JsonCrawlerTest",
        "testFilterAfterOtherSelectors",
        &Context::default(),
    );
}

#[test]
fn test_filter_with_question_mark_in_selector_list() {
    replay(
        "JsonCrawlerTest",
        "testFilterWithQuestionMarkInSelectorList",
        &Context::default(),
    );
}

#[test]
fn test_invalid_filter_after_other_selectors_throws() {
    replay(
        "JsonCrawlerTest",
        "testInvalidFilterAfterOtherSelectorsThrows",
        &Context::default(),
    );
}

#[test]
fn test_filter_in_selector_list_is_validated_without_nodes_to_filter() {
    replay(
        "JsonCrawlerTest",
        "testFilterInSelectorListIsValidatedWithoutNodesToFilter",
        &Context::default(),
    );
}

#[test]
fn test_every_function_call_is_validated() {
    replay(
        "JsonCrawlerTest",
        "testEveryFunctionCallIsValidated",
        &Context::default(),
    );
}

#[test]
fn test_function_calls_in_string_literals_are_not_validated() {
    replay(
        "JsonCrawlerTest",
        "testFunctionCallsInStringLiteralsAreNotValidated",
        &Context::default(),
    );
}

#[test]
fn test_boundary_conditions() {
    replay(
        "JsonCrawlerTest",
        "testBoundaryConditions",
        &Context::default(),
    );
}

#[test]
fn test_filter_by_value() {
    replay("JsonCrawlerTest", "testFilterByValue", &Context::default());
}

#[test]
fn test_multiple_conditions() {
    replay(
        "JsonCrawlerTest",
        "testMultipleConditions",
        &Context::default(),
    );
}

#[test]
fn test_nothing_is_not_equal_to_null() {
    replay(
        "JsonCrawlerTest",
        "testNothingIsNotEqualToNull",
        &Context::default(),
    );
}

#[test]
fn test_less_or_greater_than_or_equal_matches_equal_values() {
    replay(
        "JsonCrawlerTest",
        "testLessOrGreaterThanOrEqualMatchesEqualValues",
        &Context::default(),
    );
}

#[test]
fn test_booleans_are_not_ordered() {
    replay(
        "JsonCrawlerTest",
        "testBooleansAreNotOrdered",
        &Context::default(),
    );
}

#[test]
fn test_filter_with_nested_parentheses() {
    replay(
        "JsonCrawlerTest",
        "testFilterWithNestedParentheses",
        &Context::default(),
    );
}

#[test]
fn test_non_singular_query_is_rejected_whatever_the_nesting() {
    replay(
        "JsonCrawlerTest",
        "testNonSingularQueryIsRejectedWhateverTheNesting",
        &Context::default(),
    );
}

#[test]
fn test_invalid_dot_notation_segment_throws() {
    replay(
        "JsonCrawlerTest",
        "testInvalidDotNotationSegmentThrows",
        &Context::default(),
    );
}

#[test]
fn test_valid_dot_notation_segments() {
    replay(
        "JsonCrawlerTest",
        "testValidDotNotationSegments",
        &Context::default(),
    );
}

#[test]
fn test_parenthesized_comparison_operand_throws() {
    replay(
        "JsonCrawlerTest",
        "testParenthesizedComparisonOperandThrows",
        &Context::default(),
    );
}

#[test]
fn test_repeated_logical_not_operator_is_rejected() {
    replay(
        "JsonCrawlerTest",
        "testRepeatedLogicalNotOperatorIsRejected",
        &Context::default(),
    );
}

#[test]
fn test_chained_comparison_is_rejected() {
    replay(
        "JsonCrawlerTest",
        "testChainedComparisonIsRejected",
        &Context::default(),
    );
}

#[test]
fn test_operators_in_string_literals_are_not_evaluated() {
    replay(
        "JsonCrawlerTest",
        "testOperatorsInStringLiteralsAreNotEvaluated",
        &Context::default(),
    );
}

#[test]
fn test_missing_or_invalid_filter_operand_is_rejected() {
    replay(
        "JsonCrawlerTest",
        "testMissingOrInvalidFilterOperandIsRejected",
        &Context::default(),
    );
}

#[test]
fn test_valid_filter_operands() {
    replay(
        "JsonCrawlerTest",
        "testValidFilterOperands",
        &Context::default(),
    );
}

#[test]
fn test_operators_in_string_literals_are_not_split() {
    replay(
        "JsonCrawlerTest",
        "testOperatorsInStringLiteralsAreNotSplit",
        &Context::default(),
    );
}

#[test]
fn test_invalid_query_throws_whatever_the_document() {
    replay(
        "JsonCrawlerTest",
        "testInvalidQueryThrowsWhateverTheDocument",
        &Context::default(),
    );
}

#[test]
fn test_invalid_query_throws_whatever_the_streamed_document() {
    replay(
        "JsonCrawlerTest",
        "testInvalidQueryThrowsWhateverTheStreamedDocument",
        &Context::default(),
    );
}

#[test]
fn test_valid_query_is_evaluated_whatever_the_document() {
    replay(
        "JsonCrawlerTest",
        "testValidQueryIsEvaluatedWhateverTheDocument",
        &Context::default(),
    );
}

#[test]
fn test_empty_result() {
    replay("JsonCrawlerTest", "testEmptyResult", &Context::default());
}

#[test]
fn test_direct_recursion() {
    replay(
        "JsonCrawlerTest",
        "testDirectRecursion",
        &Context::default(),
    );
}

#[test]
fn test_combined_filters() {
    replay(
        "JsonCrawlerTest",
        "testCombinedFilters",
        &Context::default(),
    );
}

#[test]
fn test_match_function() {
    replay("JsonCrawlerTest", "testMatchFunction", &Context::default());
}

#[test]
fn test_match_function_does_not_match_substring() {
    replay(
        "JsonCrawlerTest",
        "testMatchFunctionDoesNotMatchSubstring",
        &Context::default(),
    );
}

#[test]
fn test_match_function_with_outer_parentheses() {
    replay(
        "JsonCrawlerTest",
        "testMatchFunctionWithOuterParentheses",
        &Context::default(),
    );
}

#[test]
fn test_search_function_match_substring() {
    replay(
        "JsonCrawlerTest",
        "testSearchFunctionMatchSubstring",
        &Context::default(),
    );
}

#[test]
fn test_search_function_with_outer_parentheses() {
    replay(
        "JsonCrawlerTest",
        "testSearchFunctionWithOuterParentheses",
        &Context::default(),
    );
}

#[test]
fn test_match_function_anchors_whole_alternation() {
    replay(
        "JsonCrawlerTest",
        "testMatchFunctionAnchorsWholeAlternation",
        &Context::default(),
    );
}

#[test]
fn test_match_function_does_not_match_before_trailing_newline() {
    replay(
        "JsonCrawlerTest",
        "testMatchFunctionDoesNotMatchBeforeTrailingNewline",
        &Context::default(),
    );
}

#[test]
fn test_match_and_search_functions_with_slash() {
    replay(
        "JsonCrawlerTest",
        "testMatchAndSearchFunctionsWithSlash",
        &Context::default(),
    );
}

#[test]
fn test_value_function() {
    replay("JsonCrawlerTest", "testValueFunction", &Context::default());
}

#[test]
fn test_function_argument_is_the_selected_node() {
    replay(
        "JsonCrawlerTest",
        "testFunctionArgumentIsTheSelectedNode",
        &Context::default(),
    );
}

#[test]
fn test_search_function_accepts_long_strings() {
    replay(
        "JsonCrawlerTest",
        "testSearchFunctionAcceptsLongStrings",
        &Context {
            large_strings: vec![format!(
                "{{\"items\":[\"{}\"]}}",
                "lorem ipsum ".repeat(600_000)
            )],
            ..Context::default()
        },
    );
}

#[test]
fn test_regex_budget_is_shared_by_all_the_calls_of_one_query() {
    replay(
        "JsonCrawlerTest",
        "testRegexBudgetIsSharedByAllTheCallsOfOneQuery",
        &Context {
            large_strings: vec![format!(
                "{{\"items\":{}}}",
                json_list((0..100).map(|_| format!("\"{}\"", "lorem ipsum ".repeat(2520))))
            )],
            ..Context::default()
        },
    );
}

#[test]
fn test_deeply_nested_filter_expression_is_rejected() {
    replay(
        "JsonCrawlerTest",
        "testDeeplyNestedFilterExpressionIsRejected",
        &Context::default(),
    );
}

#[test]
fn test_filter_with_too_deeply_nested_parentheses_is_rejected_while_parsing() {
    replay(
        "JsonCrawlerTest",
        "testFilterWithTooDeeplyNestedParenthesesIsRejectedWhileParsing",
        &Context::default(),
    );
}

#[test]
fn test_queries_in_filter_operands_are_tokenized_once_per_query() {
    replay(
        "JsonCrawlerTest",
        "testQueriesInFilterOperandsAreTokenizedOncePerQuery",
        &Context::default(),
    );

    // calls nested about as deeply as allowed, in a query that selects nothing
    let call = format!("{}@{} == 1", "value(".repeat(98), ")".repeat(98));
    let filter = format!("[?({})]", [call.as_str(); 6].join(" || "));
    for query in [
        format!("$[?@.x{filter}]"),
        format!("$[?count(@.x{filter}) > 0]"),
    ] {
        let time_of_find = |items: usize| {
            let json = json_list((0..items).map(|_| r#"{"a":1}"#.to_owned()));
            time_of_find(&json, &query)
        };
        let one_item_time = time_of_find(1);
        let time = time_of_find(20);

        assert!(
            time < 2.0 * one_item_time + 0.1,
            "Filtering 20 items took {time:.2}s, against {one_item_time:.2}s for 1 item."
        );
    }
}

#[test]
fn test_too_long_filter_expression_is_rejected_while_parsing() {
    replay(
        "JsonCrawlerTest",
        "testTooLongFilterExpressionIsRejectedWhileParsing",
        &Context::default(),
    );
}

#[test]
fn test_too_long_query_is_rejected_before_being_parsed() {
    replay(
        "JsonCrawlerTest",
        "testTooLongQueryIsRejectedBeforeBeingParsed",
        &Context {
            large_strings: too_long_queries(),
            ..Context::default()
        },
    );
}

#[test]
fn test_longest_query_is_accepted() {
    replay(
        "JsonCrawlerTest",
        "testLongestQueryIsAccepted",
        &Context {
            large_strings: vec![format!("${}.a", " ".repeat(99_997))],
            ..Context::default()
        },
    );
}

#[test]
fn test_long_filter_expressions_are_evaluated_correctly() {
    replay(
        "JsonCrawlerTest",
        "testLongFilterExpressionsAreEvaluatedCorrectly",
        &Context::default(),
    );
}

#[test]
fn test_many_distinct_filters_are_evaluated_correctly() {
    replay(
        "JsonCrawlerTest",
        "testManyDistinctFiltersAreEvaluatedCorrectly",
        &Context::default(),
    );
}

#[test]
fn test_filters_are_parsed_once_per_query_whatever_their_number() {
    replay(
        "JsonCrawlerTest",
        "testFiltersAreParsedOncePerQueryWhateverTheirNumber",
        &Context::default(),
    );

    let json = json_list((0..40).map(|_| "[]".to_owned()));
    // a filter about as slow to parse as a filter can be, next to 64 short ones
    let mut filters: Vec<String> = (1..=64).map(|i| format!("?@.b{i}")).collect();
    let slow = format!("@.{}", "a".repeat(85));
    filters.push(format!("?{}", vec![slow.as_str(); 99].join(" && ")));
    let query = format!("$[*][{}]", filters.join(","));
    filters[0] = filters[1].clone();

    let fewer_filters_time = time_of_find(&json, &format!("$[*][{}]", filters.join(",")));
    let time = time_of_find(&json, &query);

    assert!(
        time < 3.0 * fewer_filters_time + 0.1,
        "Evaluating 65 distinct filters took {time:.2}s, against {fewer_filters_time:.2}s for 64 of them."
    );
}

#[test]
fn test_deep_expression_in_filter() {
    replay(
        "JsonCrawlerTest",
        "testDeepExpressionInFilter",
        &Context::default(),
    );
}

#[test]
fn test_wildcard_in_filter_comparison_throws() {
    replay(
        "JsonCrawlerTest",
        "testWildcardInFilterComparisonThrows",
        &Context::default(),
    );
}

#[test]
fn test_wildcard_in_function_throws() {
    replay(
        "JsonCrawlerTest",
        "testWildcardInFunctionThrows",
        &Context::default(),
    );
}

#[test]
fn test_use_at_symbol_returns_all() {
    replay(
        "JsonCrawlerTest",
        "testUseAtSymbolReturnsAll",
        &Context::default(),
    );
}

#[test]
fn test_use_at_symbol_alone_returns_all() {
    replay(
        "JsonCrawlerTest",
        "testUseAtSymbolAloneReturnsAll",
        &Context::default(),
    );
}

#[test]
fn test_value_function_with_outer_parentheses() {
    replay(
        "JsonCrawlerTest",
        "testValueFunctionWithOuterParentheses",
        &Context::default(),
    );
}

#[test]
fn test_length_function() {
    replay("JsonCrawlerTest", "testLengthFunction", &Context::default());
}

#[test]
fn test_length_function_with_outer_parentheses() {
    replay(
        "JsonCrawlerTest",
        "testLengthFunctionWithOuterParentheses",
        &Context::default(),
    );
}

#[test]
fn test_match_function_with_multiple_spaces_trimmed() {
    replay(
        "JsonCrawlerTest",
        "testMatchFunctionWithMultipleSpacesTrimmed",
        &Context::default(),
    );
}

#[test]
fn test_filter_multiline() {
    replay(
        "JsonCrawlerTest",
        "testFilterMultiline",
        &Context::default(),
    );
}

#[test]
fn test_count_function() {
    replay("JsonCrawlerTest", "testCountFunction", &Context::default());
}

#[test]
fn test_count_function_with_outer_parentheses() {
    replay(
        "JsonCrawlerTest",
        "testCountFunctionWithOuterParentheses",
        &Context::default(),
    );
}

#[test]
fn test_non_singular_relative_query_function_argument() {
    replay(
        "JsonCrawlerTest",
        "testNonSingularRelativeQueryFunctionArgument",
        &Context::default(),
    );
}

#[test]
fn test_nested_filter_combining_conditions() {
    replay(
        "JsonCrawlerTest",
        "testNestedFilterCombiningConditions",
        &Context::default(),
    );
}

#[test]
fn test_unknown_function() {
    replay(
        "JsonCrawlerTest",
        "testUnknownFunction",
        &Context::default(),
    );
}

#[test]
fn test_literal_argument_of_function_expecting_nodes_throws() {
    replay(
        "JsonCrawlerTest",
        "testLiteralArgumentOfFunctionExpectingNodesThrows",
        &Context::default(),
    );
}

#[test]
fn test_filter_combining_comparisons() {
    replay(
        "JsonCrawlerTest",
        "testFilterCombiningComparisons",
        &Context::default(),
    );
}

#[test]
fn test_filter_with_unexpected_operand_throws() {
    replay(
        "JsonCrawlerTest",
        "testFilterWithUnexpectedOperandThrows",
        &Context::default(),
    );
}

#[test]
fn test_non_singular_query_in_comparison_throws() {
    replay(
        "JsonCrawlerTest",
        "testNonSingularQueryInComparisonThrows",
        &Context::default(),
    );
}

#[test]
fn test_singular_query_in_comparison_is_accepted() {
    replay(
        "JsonCrawlerTest",
        "testSingularQueryInComparisonIsAccepted",
        &Context::default(),
    );
}

#[test]
fn test_non_singular_query_as_function_argument_is_still_allowed() {
    replay(
        "JsonCrawlerTest",
        "testNonSingularQueryAsFunctionArgumentIsStillAllowed",
        &Context::default(),
    );
}

#[test]
fn test_relative_query_with_brackets_in_filter() {
    replay(
        "JsonCrawlerTest",
        "testRelativeQueryWithBracketsInFilter",
        &Context::default(),
    );
}

#[test]
fn test_absolute_query_in_filter() {
    replay(
        "JsonCrawlerTest",
        "testAbsoluteQueryInFilter",
        &Context::default(),
    );
}

#[test]
fn test_absolute_query_selecting_container_in_comparison() {
    replay(
        "JsonCrawlerTest",
        "testAbsoluteQuerySelectingContainerInComparison",
        &Context::default(),
    );
}

#[test]
fn test_objects_are_equal_when_they_have_the_same_members() {
    replay(
        "JsonCrawlerTest",
        "testObjectsAreEqualWhenTheyHaveTheSameMembers",
        &Context::default(),
    );
}

#[test]
fn test_comparing_objects_of_different_sizes_does_not_cost_the_size_of_the_largest_one() {
    replay(
        "JsonCrawlerTest",
        "testComparingObjectsOfDifferentSizesDoesNotCostTheSizeOfTheLargestOne",
        &Context::default(),
    );
}

#[test]
fn test_non_singular_absolute_query_in_comparison_throws() {
    replay(
        "JsonCrawlerTest",
        "testNonSingularAbsoluteQueryInComparisonThrows",
        &Context::default(),
    );
}

#[test]
fn test_non_singular_right_operand_is_named_in_error() {
    replay(
        "JsonCrawlerTest",
        "testNonSingularRightOperandIsNamedInError",
        &Context::default(),
    );
}

#[test]
fn test_non_singular_absolute_query_as_function_argument_throws() {
    replay(
        "JsonCrawlerTest",
        "testNonSingularAbsoluteQueryAsFunctionArgumentThrows",
        &Context::default(),
    );
}

#[test]
fn test_long_function_argument_under_low_backtrack_limit() {
    replay(
        "JsonCrawlerTest",
        "testLongFunctionArgumentUnderLowBacktrackLimit",
        &Context::default(),
    );
}

#[test]
fn test_absolute_query_in_filter_is_evaluated_by_each_find() {
    let resource =
        Stream::from_bytes(br#"{"target": 1, "items": [{"id": 1}, {"id": 2}]}"#.to_vec());
    let mut crawler = JsonCrawler::new(resource.clone());

    assert_eq!(
        php(r#"[{"id": 1}]"#),
        list(crawler.find("$.items[?@.id == $.target]").unwrap())
    );

    resource.rewind();
    resource.write(br#"{"target": 2, "items": [{"id": 1}, {"id": 2}]}"#);

    assert_eq!(
        php(r#"[{"id": 2}]"#),
        list(crawler.find("$.items[?@.id == $.target]").unwrap())
    );
}

#[test]
fn test_absolute_query_in_filter_does_not_read_the_stream_for_each_node() {
    replay(
        "JsonCrawlerTest",
        "testAbsoluteQueryInFilterDoesNotReadTheStreamForEachNode",
        &Context::default(),
    );

    let json = format!(
        r#"{{"target":1,"items":{}}}"#,
        json_list((0..100).map(|_| r#"{"id":1}"#.to_owned()))
    );
    let stream = Stream::from_bytes(json.clone().into_bytes());
    let result = JsonCrawler::new(stream.clone())
        .find("$.items[?@.id == $.target]")
        .unwrap();

    assert_eq!(100, result.len());
    assert!(
        stream.bytes_read() <= 5 * json.len(),
        "{} bytes read",
        stream.bytes_read()
    );
}

#[test]
fn test_selector_on_a_streamed_value_of_another_type() {
    replay(
        "JsonCrawlerTest",
        "testSelectorOnAStreamedValueOfAnotherType",
        &Context::default(),
    );
}

#[test]
fn test_stream_is_not_scanned_once_for_each_segment_of_the_query() {
    replay(
        "JsonCrawlerTest",
        "testStreamIsNotScannedOnceForEachSegmentOfTheQuery",
        &Context::default(),
    );

    let json = format!(
        "{}{}{}",
        r#"{"a":"#.repeat(200),
        json_list((0..1000).map(|_| "[]".to_owned())),
        "}".repeat(200)
    );
    let stream = Stream::from_bytes(json.clone().into_bytes());
    let result = JsonCrawler::new(stream.clone())
        .find(format!("${}[0]", ".a".repeat(200)))
        .unwrap();

    assert_eq!(list(result), php("[[]]"));
    assert!(
        stream.bytes_read() <= 40 * json.len(),
        "{} bytes read",
        stream.bytes_read()
    );
}

#[test]
fn test_absolute_queries_in_filter_keep_at_most_as_many_values_as_the_document() {
    replay(
        "JsonCrawlerTest",
        "testAbsoluteQueriesInFilterKeepAtMostAsManyValuesAsTheDocument",
        &Context {
            large_strings: vec![format!(
                "{{\"pad\":\"{}\",\"items\":{},\"x\":[1]}}",
                ",".repeat(200_000),
                json_list((0..1000).map(|_| "{\"a\":1}".to_owned()))
            )],
            ..Context::default()
        },
    );
}

#[test]
fn test_nodes_selected_several_times_are_converted_to_arrays_once() {
    replay(
        "JsonCrawlerTest",
        "testNodesSelectedSeveralTimesAreConvertedToArraysOnce",
        &Context::default(),
    );
}

#[test]
fn test_query_visiting_too_many_nodes_throws() {
    replay(
        "JsonCrawlerTest",
        "testQueryVisitingTooManyNodesThrows",
        &Context::default(),
    );
}

#[test]
fn test_conversion_of_the_nodes_to_arrays_is_bounded() {
    replay(
        "JsonCrawlerTest",
        "testConversionOfTheNodesToArraysIsBounded",
        &Context {
            large_strings: vec![format!(
                "[{}]",
                json_list((1..=100_000).map(|i| i.to_string()))
            )],
            ..Context::default()
        },
    );
}

#[test]
fn test_validation_of_nested_filters_is_bounded() {
    replay(
        "JsonCrawlerTest",
        "testValidationOfNestedFiltersIsBounded",
        &Context::default(),
    );
}

#[test]
fn test_lists_holding_no_object_are_not_copied() {
    replay(
        "JsonCrawlerTest",
        "testListsHoldingNoObjectAreNotCopied",
        &Context::default(),
    );
}

#[test]
fn test_lists_holding_objects_are_copied_once() {
    replay(
        "JsonCrawlerTest",
        "testListsHoldingObjectsAreCopiedOnce",
        &Context::default(),
    );
}

#[test]
fn test_lists_holding_objects_are_converted() {
    replay(
        "JsonCrawlerTest",
        "testListsHoldingObjectsAreConverted",
        &Context::default(),
    );
}

#[test]
fn test_regular_expressions_taken_from_the_document_are_bounded() {
    replay(
        "JsonCrawlerTest",
        "testRegularExpressionsTakenFromTheDocumentAreBounded",
        &Context {
            large_strings: vec![format!(
                "{{\"items\":{}}}",
                json_list(
                    (1..=1000)
                        .map(|i| format!("{{\"s\":\"a\",\"p\":\"{}{i}\"}}", "a".repeat(10_000)))
                )
            )],
            ..Context::default()
        },
    );
}

#[test]
fn test_query_repeating_work_for_each_node_throws() {
    replay(
        "JsonCrawlerTest",
        "testQueryRepeatingWorkForEachNodeThrows",
        &Context {
            large_strings: vec![json_list((0..16_000).map(|_| "{\"a\":1}".to_owned()))],
            ..Context::default()
        },
    );
}

#[test]
fn test_operands_that_do_not_depend_on_the_node_are_evaluated_once() {
    replay(
        "JsonCrawlerTest",
        "testOperandsThatDoNotDependOnTheNodeAreEvaluatedOnce",
        &Context::default(),
    );
}

#[test]
fn test_operand_compared_with_itself_is_not_compared_deeply() {
    replay(
        "JsonCrawlerTest",
        "testOperandComparedWithItselfIsNotComparedDeeply",
        &Context::default(),
    );
}

#[test]
fn test_regular_expression_is_transformed_once_per_query() {
    replay(
        "JsonCrawlerTest",
        "testRegularExpressionIsTransformedOncePerQuery",
        &Context {
            large_strings: [10_000, 100_000]
                .map(|n| {
                    format!(
                        "{{\"pattern\":\"{}\",\"items\":{}}}",
                        "a".repeat(n),
                        json_list((0..2000).map(|_| "\"b\"".to_owned()))
                    )
                })
                .to_vec(),
            ..Context::default()
        },
    );
}

#[test]
fn test_length_of_a_value_is_computed_once_per_query() {
    replay(
        "JsonCrawlerTest",
        "testLengthOfAValueIsComputedOncePerQuery",
        &Context {
            large_strings: vec![format!(
                "{{\"s\":{{\"text\":\"{}\",\"object\":{{{}}}}}}}",
                "\\u00e9".repeat(250_000),
                (b'a'..=b'z')
                    .map(|c| format!("\"{}\":1", char::from(c)))
                    .collect::<Vec<_>>()
                    .join(",")
            )],
            ..Context::default()
        },
    );
}

#[test]
fn test_query_visiting_too_many_nodes_of_a_stream_throws() {
    replay(
        "JsonCrawlerTest",
        "testQueryVisitingTooManyNodesOfAStreamThrows",
        &Context::default(),
    );
}

#[test]
fn test_node_budget_grows_with_the_document() {
    replay(
        "JsonCrawlerTest",
        "testNodeBudgetGrowsWithTheDocument",
        &Context {
            large_strings: vec![
                json_list((1..=300_000).map(|i| i.to_string())),
                format!(
                    "{{\"a\":{}}}",
                    json_list((1..=60_000).map(|i| i.to_string()))
                ),
            ],
            ..Context::default()
        },
    );
}

#[test]
fn test_queries_on_large_documents_stay_under_the_node_budget() {
    replay("JsonCrawlerTest", "testQueriesOnLargeDocumentsStayUnderTheNodeBudget", &Context { large_strings: vec![format!("{{\"store\":{{\"book\":{},\"bicycle\":{{\"color\":\"red\",\"price\":399}}}}}}", json_list((0..5000).map(|i| format!("{{\"title\":\"t{i}\",\"price\":{},\"tags\":[\"a\",\"b\"],\"author\":{{\"name\":\"a{i}\",\"born\":{}}}}}", i % 50, 1900 + i % 100))))], ..Context::default() });
}

#[test]
fn test_accepts_json_path() {
    replay(
        "JsonCrawlerTest",
        "testAcceptsJsonPath",
        &Context::default(),
    );
}

#[test]
fn test_star_as_key() {
    replay("JsonCrawlerTest", "testStarAsKey", &Context::default());
}

#[test]
fn test_unicode_escape_sequences() {
    replay(
        "JsonCrawlerTest",
        "testUnicodeEscapeSequences",
        &Context::default(),
    );
}

#[test]
fn test_single_quoted_strings() {
    replay(
        "JsonCrawlerTest",
        "testSingleQuotedStrings",
        &Context::default(),
    );
}

#[test]
fn test_filter_with_unicode_strings() {
    replay(
        "JsonCrawlerTest",
        "testFilterWithUnicodeStrings",
        &Context::default(),
    );
}

#[test]
fn test_complex_unicode_paths() {
    replay(
        "JsonCrawlerTest",
        "testComplexUnicodePaths",
        &Context::default(),
    );
}

#[test]
fn test_surrogate_pair_handling() {
    replay(
        "JsonCrawlerTest",
        "testSurrogatePairHandling",
        &Context::default(),
    );
}

#[test]
fn test_mixed_quote_types() {
    replay(
        "JsonCrawlerTest",
        "testMixedQuoteTypes",
        &Context::default(),
    );
}

#[test]
fn test_comparison_with_zero() {
    replay(
        "JsonCrawlerTest",
        "testComparisonWithZero",
        &Context::default(),
    );
}

#[test]
fn test_empty_length_function() {
    replay(
        "JsonCrawlerTest",
        "testEmptyLengthFunction",
        &Context::default(),
    );
}

/// `assertSame($expected, $crawler->find($query))`, two times.
#[track_caller]
fn assert_finds_twice(crawler: &mut JsonCrawler, query: &str, expected: &str) {
    for _ in 0..2 {
        let nodes = list(crawler.find(query).unwrap());
        assert!(php(expected).identical(&nodes), "{query}: {nodes:?}");
    }
}

#[test]
fn test_selectors_preserve_order_and_duplicates_across_nodes() {
    for (query, expected) in [
        ("$.items[*].id", "[0,null,false,0]"),
        ("$.items[*]['id','id']", "[0,0,null,null,false,false,0,0]"),
        (r#"$..["id","id"]"#, "[0,0,null,null,false,false,0,0]"),
        ("$.items[*].missing", "[]"),
    ] {
        let mut crawler = JsonCrawler::new(
            r#"{"items":[{"id":0},{"name":"missing"},{"id":null},{"id":false},{"id":0}]}"#,
        );
        assert_finds_twice(&mut crawler, query, expected);
    }
}

#[test]
fn test_recursive_queries_preserve_order_across_nodes_and_calls() {
    for query in ["$..id", "$[*]..id", r#"$[*]..["id"]"#] {
        let mut crawler = JsonCrawler::new(
            r#"[{"id":0,"children":[{"id":null}]},{"id":false,"children":[{"id":0}]}]"#,
        );
        assert_finds_twice(&mut crawler, query, "[0,null,false,0]");
        assert_eq!(crawler.find("$..missing").unwrap().len(), 0);
    }
}

#[test]
fn test_match_and_search_functions_have_no_anchors() {
    replay(
        "JsonCrawlerTest",
        "testMatchAndSearchFunctionsHaveNoAnchors",
        &Context::default(),
    );
}

#[test]
fn test_wildcard_on_stream_with_literal_asterisk_key() {
    replay(
        "JsonCrawlerTest",
        "testWildcardOnStreamWithLiteralAsteriskKey",
        &Context::default(),
    );
}

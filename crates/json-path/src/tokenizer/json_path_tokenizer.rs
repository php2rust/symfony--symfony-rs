//! `Tokenizer\JsonPathTokenizer`: splits a `JSONPath` query into tokens and
//! checks its syntax.
//!
//! Upstream: symfony/json-path Tokenizer/JsonPathTokenizer.php

use super::json_path_token::JsonPathToken;
use super::token_type::TokenType;
use crate::exception::{Error, Result};
use crate::json_path::JsonPath;
use crate::json_path_utils::{mask_string_literals, parse_comma_separated_values};
use crate::php::{is_space, is_word, ltrim_char, pcre, preg_match, trim};

const BARE_LITERAL_REGEX: &str =
    "(true|false|null|(?<!\\d)\\d+(\\.\\d+)?([eE][+-]?\\d+)?|'[^']*'|\"[^\"]*\")";
const MAX_FILTER_EXPRESSION_LENGTH: usize = 10000;
const MAX_FILTER_EXPRESSION_DEPTH: i64 = 100;

/// `JsonPathTokenizer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonPathTokenizer;

impl JsonPathTokenizer {
    /// `SINGULAR_ARGUMENT_FUNCTIONS`.
    pub const SINGULAR_ARGUMENT_FUNCTIONS: [&'static str; 3] = ["length", "match", "search"];

    /// `RFC9535_FUNCTION_ARITY`.
    pub const RFC9535_FUNCTION_ARITY: [(&'static str, usize); 5] = [
        ("length", 1),
        ("count", 1),
        ("value", 1),
        ("match", 2),
        ("search", 2),
    ];

    /// The arity of an RFC 9535 function, `None` for another name.
    pub fn rfc9535_function_arity(name: &str) -> Option<usize> {
        Self::RFC9535_FUNCTION_ARITY
            .iter()
            .find(|(function, _)| *function == name)
            .map(|(_, arity)| *arity)
    }

    /// `tokenize($query)`.
    ///
    /// # Errors
    ///
    /// An `InvalidJsonPathException` for a query that is not valid
    /// `JSONPath`.
    #[expect(
        clippy::too_many_lines,
        reason = "one state machine, as upstream's tokenize()"
    )]
    pub fn tokenize(query: &JsonPath) -> Result<Vec<JsonPathToken>> {
        let mut tokens = Vec::new();
        let mut current = String::new();
        let mut in_bracket = false;
        let mut bracket_depth: i64 = 0;
        let mut in_filter = false;
        let mut in_quote = false;
        let mut quote_char = '\0';
        let mut escaping = false;
        let mut filter_parenthesis_depth: i64 = 0;
        let mut filter_bracket_depth: i64 = 0;
        let mut has_content_after_root = false;

        let chars: Vec<char> = query.as_str().chars().collect();
        let length = chars.len();

        if length == 0 {
            return Err(Error::invalid_json_path("empty JSONPath expression.", None));
        }

        let i = skip_whitespace(&chars, 0);
        if i >= length || chars[i] != '$' {
            return Err(Error::invalid_json_path(
                "expression must start with $.",
                None,
            ));
        }

        let root_index = i;
        if root_index + 1 < length {
            has_content_after_root = true;
        }

        let mut i = 0;
        while i < length {
            let c = chars[i];
            let position = i;

            if in_filter && current.len() > MAX_FILTER_EXPRESSION_LENGTH {
                return Err(Error::invalid_json_path(
                    "filter expression is too long.",
                    Some(position),
                ));
            }

            if !in_quote && first_byte(c) < 0x20 && !is_whitespace(c) {
                return Err(Error::invalid_json_path(
                    &format!("control character U+{:04X} is not allowed.", first_byte(c)),
                    Some(position),
                ));
            }

            if !in_quote && !in_bracket && is_whitespace(c) {
                if i > 0 && chars[i - 1] == '.' {
                    return Err(Error::invalid_json_path(
                        "whitespace is not allowed after a dot.",
                        Some(position),
                    ));
                }

                if !current.is_empty() {
                    tokens.push(JsonPathToken::new(
                        TokenType::Name,
                        std::mem::take(&mut current),
                    ));
                }

                let next_non_whitespace_index = skip_whitespace(&chars, i);
                if next_non_whitespace_index >= length {
                    return Err(Error::invalid_json_path(
                        "whitespace is not allowed at the end of the query.",
                        Some(i),
                    ));
                }

                if chars[next_non_whitespace_index] != '['
                    && chars[next_non_whitespace_index] != '.'
                {
                    return Err(Error::invalid_json_path(
                        "whitespace is not allowed in property names.",
                        Some(i),
                    ));
                }

                i = next_non_whitespace_index;
                continue;
            }

            if (c == '"' || c == '\'') && !in_quote {
                in_quote = true;
                quote_char = c;
                current.push(c);
                i += 1;
                continue;
            }

            if in_quote {
                let is_escaped = escaping;
                escaping = !is_escaped && c == '\\';

                if in_bracket {
                    if is_escaped {
                        if c == '\n' {
                            return Err(Error::invalid_json_path(
                                "escaped newlines are not allowed in quoted strings.",
                                Some(position),
                            ));
                        }

                        if c == 'u' {
                            validate_unicode_escape(&chars, i, position)?;
                        } else if !['\\', '/', 'b', 'f', 'n', 'r', 't', quote_char].contains(&c) {
                            return Err(Error::invalid_json_path(
                                &format!(
                                    "Invalid escape sequence \"\\{c}\" in {}-quoted string.",
                                    if quote_char == '\'' {
                                        "single"
                                    } else {
                                        "double"
                                    }
                                ),
                                Some(position),
                            ));
                        }
                    } else if first_byte(c) <= 31 {
                        return Err(Error::invalid_json_path(
                            "control characters are not allowed in quoted strings.",
                            Some(position),
                        ));
                    }
                }

                current.push(c);
                if c == quote_char && !is_escaped {
                    in_quote = false;
                }

                if i == length - 1 && in_quote {
                    return Err(Error::invalid_json_path(
                        "unclosed string literal.",
                        Some(position),
                    ));
                }
                i += 1;
                continue;
            }

            if c == '$' && i == 0 {
                i += 1;
                continue;
            }

            if c == '[' && !in_filter {
                if !current.is_empty() {
                    tokens.push(JsonPathToken::new(
                        TokenType::Name,
                        std::mem::take(&mut current),
                    ));
                }

                in_bracket = true;
                bracket_depth += 1;
                i = skip_whitespace(&chars, i + 1);
                continue;
            }

            if c == '[' && in_filter {
                // inside filter expressions, brackets are part of the filter content
                filter_bracket_depth += 1;
                current.push(c);
                i += 1;
                continue;
            }

            if c == ']' {
                if in_filter && filter_bracket_depth > 0 {
                    // inside filter expressions, brackets are part of the filter content
                    filter_bracket_depth -= 1;
                    current.push(c);
                    i += 1;
                    continue;
                }

                bracket_depth -= 1;
                if bracket_depth < 0 {
                    return Err(Error::invalid_json_path(
                        "unmatched closing bracket.",
                        Some(position),
                    ));
                }

                if bracket_depth == 0 {
                    current = trim(&current).to_owned();
                    if current.is_empty() {
                        return Err(Error::invalid_json_path(
                            "empty brackets are not allowed.",
                            Some(position),
                        ));
                    }

                    // validate filter expressions
                    if in_filter {
                        let selectors = parse_comma_separated_values(&current);

                        if selectors.iter().any(|selector| selector == "?") {
                            return Err(Error::invalid_json_path(
                                "empty filter expressions are not allowed.",
                                Some(position),
                            ));
                        }

                        if filter_parenthesis_depth > 0 {
                            return Err(Error::invalid_json_path(
                                "unclosed parenthesis.",
                                Some(position),
                            ));
                        }

                        if filter_bracket_depth > 0 {
                            return Err(Error::invalid_json_path(
                                "unclosed bracket.",
                                Some(position),
                            ));
                        }

                        for selector in &selectors {
                            if selector.starts_with('?') {
                                validate_filter_expression(selector, position)?;
                            }
                        }
                    }

                    tokens.push(JsonPathToken::new(
                        TokenType::Bracket,
                        std::mem::take(&mut current),
                    ));
                    in_bracket = false;
                    in_filter = false;
                    filter_parenthesis_depth = 0;
                    filter_bracket_depth = 0;
                    i += 1;
                    continue;
                }
            }

            if c == '?' && in_bracket && !in_filter {
                current = trim(&current).to_owned();
                if !current.is_empty() && !current.ends_with(',') {
                    return Err(Error::invalid_json_path(
                        "unexpected characters before filter expression.",
                        Some(position),
                    ));
                }

                current.push('?');
                in_filter = true;
                filter_parenthesis_depth = 0;
                filter_bracket_depth = 0;
                i += 1;
                continue;
            }

            if in_filter {
                if c == '(' {
                    if ends_with_word_and_whitespace(&current) {
                        return Err(Error::invalid_json_path(
                            "whitespace is not allowed between function name and parenthesis.",
                            Some(position),
                        ));
                    }
                    filter_parenthesis_depth += 1;
                    if filter_parenthesis_depth > MAX_FILTER_EXPRESSION_DEPTH {
                        return Err(Error::invalid_json_path(
                            "filter expression is too deeply nested.",
                            Some(position),
                        ));
                    }
                } else if c == ')' {
                    filter_parenthesis_depth -= 1;
                    if filter_parenthesis_depth < 0 {
                        return Err(Error::invalid_json_path(
                            "unmatched closing parenthesis in filter.",
                            Some(position),
                        ));
                    }
                }
                current.push(c);
                i += 1;
                continue;
            }

            if in_bracket && is_whitespace(c) {
                current.push(c);
                i += 1;
                continue;
            }

            // recursive descent
            if c == '.' && !in_bracket {
                if !current.is_empty() {
                    tokens.push(JsonPathToken::new(
                        TokenType::Name,
                        std::mem::take(&mut current),
                    ));
                }

                if i + 1 < length && chars[i + 1] == '.' {
                    // more than two consecutive dots?
                    if i + 2 < length && chars[i + 2] == '.' {
                        return Err(Error::invalid_json_path(
                            "invalid character \".\" in property name.",
                            Some(i + 2),
                        ));
                    }

                    tokens.push(JsonPathToken::new(TokenType::Recursive, ".."));
                    i += 1;
                } else if i + 1 >= length {
                    return Err(Error::invalid_json_path(
                        "path cannot end with a dot.",
                        Some(position),
                    ));
                } else if chars[i + 1] == '[' {
                    return Err(Error::invalid_json_path(
                        "a dot must be followed by a member name or a wildcard.",
                        Some(i + 1),
                    ));
                }

                i += 1;
                continue;
            }

            if !in_bracket && current.is_empty() && (i == 0 || chars[i - 1] != '.') {
                return Err(Error::invalid_json_path(
                    "missing dot before selector.",
                    Some(position),
                ));
            }

            current.push(c);
            i += 1;
        }

        if in_bracket {
            return Err(Error::invalid_json_path(
                "unclosed bracket.",
                Some(length - 1),
            ));
        }

        if in_quote {
            return Err(Error::invalid_json_path(
                "unclosed string literal.",
                Some(length - 1),
            ));
        }

        let rest = trim(&current);
        if !rest.is_empty() {
            tokens.push(JsonPathToken::new(TokenType::Name, rest));
        }

        for token in &tokens {
            if token.r#type == TokenType::Name
                && !preg_match(
                    pcre!(
                        "/^(?:\\*|[a-zA-Z_\\x{0080}-\\x{D7FF}\\x{E000}-\\x{10FFFF}][a-zA-Z0-9_\\x{0080}-\\x{D7FF}\\x{E000}-\\x{10FFFF}]*)$/u"
                    ),
                    &token.value,
                )
            {
                return Err(Error::invalid_json_path(
                    &format!("invalid character in property name \"{}\"", token.value),
                    None,
                ));
            }
        }

        if has_content_after_root && tokens.is_empty() {
            return Err(Error::invalid_json_path(
                "invalid JSONPath expression.",
                None,
            ));
        }

        if tokens
            .last()
            .is_some_and(|token| token.r#type == TokenType::Recursive)
        {
            return Err(Error::invalid_json_path(
                "descendant segment must be followed by a selector.",
                None,
            ));
        }

        Ok(tokens)
    }

    /// `isNonSingularRelativeQuery($query)`.
    pub fn is_non_singular_relative_query(query: &str) -> bool {
        let query = trim(query);
        if !query.starts_with('@') {
            return false;
        }

        query == "@.*"
            || preg_match(
                pcre!("/@\\.\\.|^[^@\\n]*+@[^\\[\\n]*+\\[[^:,\\n]*+[:,][^\\]\\n]*+]/m"),
                query,
            )
    }
}

/// The first byte of a character's UTF-8 form (`\ord($char[0])`).
fn first_byte(c: char) -> u32 {
    let mut buffer = [0; 4];
    u32::from(c.encode_utf8(&mut buffer).as_bytes()[0])
}

fn is_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

fn ends_with_word_and_whitespace(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut i = bytes.len();
    while i > 0 && is_space(bytes[i - 1]) {
        i -= 1;
    }

    i > 0 && i < bytes.len() && is_word(bytes[i - 1])
}

fn is_escaped(chars: &[char], position: usize) -> bool {
    if position == 0 {
        return false;
    }

    let consecutive_backslashes = chars[..position]
        .iter()
        .rev()
        .take_while(|c| **c == '\\')
        .count();

    consecutive_backslashes % 2 == 1
}

fn skip_whitespace(chars: &[char], mut index: usize) -> usize {
    while index < chars.len() && is_whitespace(chars[index]) {
        index += 1;
    }

    index
}

/// Blanks out the brackets that hold a nested filter (upstream's
/// `preg_replace_callback('/\[(?:[^\[\]]|(?R))*+\]/', ...)`).
fn mask_nested_filters(expr: &str) -> String {
    let bytes = expr.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            let mut depth = 0;
            let mut end = None;
            for (j, b) in bytes.iter().enumerate().skip(i) {
                match b {
                    b'[' => depth += 1,
                    b']' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(j);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(end) = end {
                if bytes[i..=end].contains(&b'?') {
                    for b in &mut out[i + 1..end] {
                        *b = b'_';
                    }
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `explode($op, ...)` of every token by every operator.
fn explode_all(expr: &str, operators: &[&str]) -> Vec<String> {
    let mut tokens = vec![expr.to_owned()];
    for op in operators {
        tokens = tokens
            .iter()
            .flat_map(|token| token.split(op).map(str::to_owned).collect::<Vec<_>>())
            .collect();
    }
    tokens
}

fn validate_filter_expression(expr: &str, position: usize) -> Result<()> {
    let expr = mask_string_literals(expr);
    // nested filters are validated when the query they belong to is tokenized
    let expr = mask_nested_filters(&expr);
    validate_bare_literals(&expr, position)?;

    let filter_expr = trim(ltrim_char(&expr, '?'));

    let comparison_ops = ["==", "!=", ">=", "<=", ">", "<"];
    for operand in split_logical_operands(filter_expr) {
        for op in comparison_ops {
            if let Some((left, right)) = operand.split_once(op) {
                // check if either side contains non-singular queries
                if contains_non_singular_relative_comparison_query(trim(left))
                    || contains_non_singular_relative_comparison_query(trim(right))
                {
                    return Err(Error::invalid_json_path(
                        "Non-singular query is not comparable.",
                        Some(position),
                    ));
                }

                break;
            }
        }
    }

    // look for invalid number formats in filter expressions
    let operators = ["==", "!=", ">=", "<=", ">", "<", "&&", "||"];
    for token in explode_all(filter_expr, &operators) {
        let token = trim(&token);
        if token.is_empty()
            || ["true", "false", "null"].contains(&token)
            || token.starts_with(['@', '"', '\''])
            || token.contains(['(', ')', '[', ']', '$'])
            || (token.contains('.') && !preg_match(pcre!("/^[\\d+\\-.eE\\s]*\\./"), token))
        {
            continue;
        }

        // strict JSON number format validation
        if preg_match(pcre!("/^(?=[\\d+\\-.eE\\s]+$)(?=.*\\d)/"), token)
            && !preg_match(
                pcre!("/^-?(0|[1-9]\\d*)(\\.\\d+)?([eE][+-]?\\d+)?$/"),
                token,
            )
        {
            return Err(Error::invalid_json_path(
                &format!("Invalid number format \"{token}\" in filter expression."),
                Some(position),
            ));
        }
    }

    Ok(())
}

fn validate_bare_literals(expr: &str, position: usize) -> Result<()> {
    let filter_expr = trim(ltrim_char(expr, '?'));

    if preg_match(
        pcre!("/(?<![\"'.])\\b(True|False|Null)\\b(?![\"'])/u"),
        filter_expr,
    ) {
        return Err(Error::invalid_json_path(
            "Incorrectly capitalized literal in filter expression.",
            Some(position),
        ));
    }

    if preg_match(
        pcre!("/^(length|count|value)\\s*\\([^)]*\\)$/"),
        filter_expr,
    ) {
        return Err(Error::invalid_json_path(
            "Function result must be compared.",
            Some(position),
        ));
    }

    for (function_name, args) in parse_function_calls(filter_expr) {
        validate_function_arguments(&function_name, &args, position)?;
    }

    if preg_match(pcre!(format!("/^{BARE_LITERAL_REGEX}$/")), filter_expr) {
        return Err(Error::invalid_json_path(
            "Bare literal in filter expression - literals must be compared.",
            Some(position),
        ));
    }

    for operand in split_logical_operands(filter_expr) {
        if preg_match(
            pcre!(format!("/^[(!\\s]*{BARE_LITERAL_REGEX}[)\\s]*$/")),
            &operand,
        ) {
            return Err(Error::invalid_json_path(
                "Bare literals in logical expression - literals must be compared.",
                Some(position),
            ));
        }
    }

    Ok(())
}

/// `splitLogicalOperands($expr)` of an expression whose string literals
/// are masked.
fn split_logical_operands(expr: &str) -> Vec<String> {
    expr.replace("&&", "||")
        .split("||")
        .map(str::to_owned)
        .collect()
}

fn contains_non_singular_relative_comparison_query(query: &str) -> bool {
    let query = trim(query);
    if !query.starts_with('@') {
        return false;
    }

    preg_match(
        pcre!(
            "/@\\.\\.|^[^@\\n]*+@(?:[^\\[\\n]*+\\[[^:,\\n]*+[:,][^\\]\\n]*+]|.*(?:\\[\\*]|\\.\\*))/m"
        ),
        query,
    )
}

fn validate_function_arguments(function_name: &str, args: &str, position: usize) -> Result<()> {
    let Some(expected_arg_count) = JsonPathTokenizer::rfc9535_function_arity(function_name) else {
        return Ok(());
    };

    let args = trim(args);
    let arg_strings = if args.is_empty() {
        Vec::new()
    } else {
        parse_comma_separated_values(args)
    };

    if arg_strings.len() != expected_arg_count {
        return Err(Error::invalid_json_path(
            &format!(
                "the JsonPath function \"{function_name}\" requires exactly {expected_arg_count} argument(s)."
            ),
            Some(position),
        ));
    }

    if arg_strings.iter().any(String::is_empty) {
        return Err(Error::invalid_json_path(
            &format!("the JsonPath function \"{function_name}\" cannot have an empty argument."),
            Some(position),
        ));
    }

    if function_name == "count" || function_name == "value" {
        let arg = trim(&arg_strings[0]);
        if preg_match(
            pcre!("/^(true|false|null|\\d+(\\.\\d+)?([eE][+-]?\\d+)?|'[^']*'|\"[^\"]*\")$/"),
            arg,
        ) {
            return Err(Error::invalid_json_path(
                &format!(
                    "the JsonPath function \"{function_name}\" requires a query argument, not a literal."
                ),
                Some(position),
            ));
        }
    }

    if JsonPathTokenizer::SINGULAR_ARGUMENT_FUNCTIONS.contains(&function_name) {
        let arg = trim(&arg_strings[0]);
        if JsonPathTokenizer::is_non_singular_relative_query(arg) {
            return Err(Error::invalid_json_path(
                &format!(
                    "the JsonPath function \"{function_name}\" argument must be a singular query."
                ),
                Some(position),
            ));
        }
    }

    Ok(())
}

/// `parseFunctionCalls($expr)`: the function names and their argument
/// lists, nested calls included.
fn parse_function_calls(expr: &str) -> Vec<(String, String)> {
    let bytes = expr.as_bytes();
    let mut calls = Vec::new();
    let length = bytes.len();
    let mut in_quote = false;
    let mut quote_char = 0;
    let mut i = 0;

    while i < length {
        let c = bytes[i];

        if c == b'\\' && in_quote && i + 1 < length {
            i += 2;
            continue;
        }

        if c == b'"' || c == b'\'' {
            if !in_quote {
                in_quote = true;
                quote_char = c;
            } else if quote_char == c {
                in_quote = false;
                quote_char = 0;
            }

            i += 1;
            continue;
        }

        if in_quote || !is_word(c) {
            i += 1;
            continue;
        }

        let start = i;
        while i + 1 < length && is_word(bytes[i + 1]) {
            i += 1;
        }

        let function_name = &expr[start..=i];

        if ["true", "false", "null"].contains(&function_name) {
            i += 1;
            continue;
        }

        let mut open_paren_pos = i + 1;
        while open_paren_pos < length && is_space(bytes[open_paren_pos]) {
            open_paren_pos += 1;
        }

        if open_paren_pos >= length || bytes[open_paren_pos] != b'(' {
            i += 1;
            continue;
        }

        let Some(args) = extract_parenthesized_expression(expr, open_paren_pos) else {
            i += 1;
            continue;
        };

        calls.push((function_name.to_owned(), trim(args).to_owned()));
        calls.extend(parse_function_calls(args));
        i = open_paren_pos + args.len() + 1;
        i += 1;
    }

    calls
}

fn extract_parenthesized_expression(expr: &str, open_paren_pos: usize) -> Option<&str> {
    let bytes = expr.as_bytes();
    if bytes.get(open_paren_pos) != Some(&b'(') {
        return None;
    }

    let mut depth = 0;
    let mut in_quote = false;
    let mut quote_char = 0;
    let mut i = open_paren_pos;

    while i < bytes.len() {
        let c = bytes[i];

        if c == b'\\' && in_quote && i + 1 < bytes.len() {
            i += 2;
            continue;
        }

        if c == b'"' || c == b'\'' {
            if !in_quote {
                in_quote = true;
                quote_char = c;
            } else if quote_char == c {
                in_quote = false;
                quote_char = 0;
            }

            i += 1;
            continue;
        }

        if !in_quote {
            if c == b'(' {
                depth += 1;
            } else if c == b')' {
                depth -= 1;
                if depth == 0 {
                    return expr.get(open_paren_pos + 1..i);
                }
            }
        }
        i += 1;
    }

    None
}

fn hex_digits(chars: &[char], start: usize) -> Option<u32> {
    let digits: String = chars.get(start..start + 4)?.iter().collect();
    (digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(&digits, 16).ok())
        .flatten()
}

fn validate_unicode_escape(chars: &[char], index: usize, position: usize) -> Result<()> {
    let invalid = || Error::invalid_json_path("Invalid unicode escape sequence.", Some(position));
    let surrogate = || Error::invalid_json_path("Invalid Unicode surrogate pair.", Some(position));

    if index + 4 >= chars.len() {
        return Err(invalid());
    }
    let code_point = hex_digits(chars, index + 1).ok_or_else(invalid)?;

    if (0xd800..=0xdbff).contains(&code_point) {
        let next_index = index + 5;

        let valid = next_index + 5 < chars.len()
            && chars[next_index] == '\\'
            && chars[next_index + 1] == 'u'
            && hex_digits(chars, next_index + 2)
                .is_some_and(|next| (0xdc00..=0xdfff).contains(&next));
        if !valid {
            return Err(surrogate());
        }
    } else if (0xdc00..=0xdfff).contains(&code_point) {
        // position of \ in previous \uXXXX (7 positions back: u+4hex+\+u)
        let valid = index.checked_sub(7).is_some_and(|prev_index| {
            chars[prev_index] == '\\'
                && chars[prev_index + 1] == 'u'
                && is_escaped(chars, prev_index + 1)
                && hex_digits(chars, prev_index + 2)
                    .is_some_and(|prev| (0xd800..=0xdbff).contains(&prev))
        });
        if !valid {
            return Err(surrogate());
        }
    }

    Ok(())
}

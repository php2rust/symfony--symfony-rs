//! `JsonCrawler`: crawls a JSON document using a JSON Path as described
//! in RFC 9535.
//!
//! The decoded document is made of PHP values, as `json_decode($json,
//! false)` gives them: a JSON object is a `stdClass`, a JSON array a list.
//! The nodes [`JsonCrawler::find`] returns have their objects converted to
//! arrays, as upstream does.
//!
//! Upstream: symfony/json-path JsonCrawler.php

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Value};
use symfony_json_streamer::stream::Stream;

use crate::exception::{Class, Error, Result};
use crate::function_return_type::FunctionReturnType;
use crate::functions::{FunctionMetadata, FunctionsProvider, Nothing};
use crate::json_crawler_interface::JsonCrawlerInterface;
use crate::json_path::JsonPath;
use crate::json_path_utils::{
    find_smallest_deserializable_string_and_path, has_leading_zero, is_integer_overflow,
    is_json_number, mask_string_literals, normalize_whitespace, parse_comma_separated_values,
    unescape_string,
};
use crate::php::{pcre, preg_captures, preg_match, substr, trim};
use crate::tokenizer::{JsonPathToken, JsonPathTokenizer, TokenType};

const REGEX_BACKTRACK_LIMIT: i64 = 10000;
const REGEX_WORK_BUDGET: i64 = 300_000_000;
const REGEX_WORK_PER_CALL: i64 = 1000;
const REGEX_WORK_PER_BYTE: i64 = 16;
const REGEX_WORK_ESCALATION: i64 = 8;

const NODE_BUDGET: i64 = 100_000;
const NODE_BUDGET_PER_VALUE: i64 = 32;
const QUERY_BYTES_PER_NODE: usize = 4;
const NODES_PER_ARRAY_COPY: i64 = 8;

const MAX_QUERY_LENGTH: usize = 100_000;
const MAX_FILTER_EXPRESSION_LENGTH: usize = 10000;
const MAX_FILTER_EXPRESSION_DEPTH: usize = 100;
const MAX_PARSED_FILTER_EXPRESSIONS: usize = 64;

/// Comparison operators and their corresponding lengths.
const COMPARISON_OPERATORS: [(&str, usize); 6] = [
    ("!=", 2),
    ("==", 2),
    (">=", 2),
    ("<=", 2),
    (">", 1),
    ("<", 1),
];

/// What the crawler reads: `resource|string $raw`.
#[derive(Debug, Clone)]
pub enum Raw {
    /// A JSON string.
    String(Vec<u8>),
    /// A stream holding the JSON.
    Resource(Stream),
}

impl From<&str> for Raw {
    fn from(json: &str) -> Self {
        Self::String(json.as_bytes().to_vec())
    }
}

impl From<String> for Raw {
    fn from(json: String) -> Self {
        Self::String(json.into_bytes())
    }
}

impl From<&[u8]> for Raw {
    fn from(json: &[u8]) -> Self {
        Self::String(json.to_vec())
    }
}

impl From<Vec<u8>> for Raw {
    fn from(json: Vec<u8>) -> Self {
        Self::String(json)
    }
}

impl From<Stream> for Raw {
    fn from(stream: Stream) -> Self {
        Self::Resource(stream)
    }
}

/// A filter expression split into a tree of logical operations
/// (`parseFilterExpression()`).
#[derive(Debug)]
enum FilterExpr {
    /// `too-complex`: reported when the node is reached.
    TooComplex(String),
    Or(Box<Self>, Box<Self>),
    And(Box<Self>, Box<Self>),
    Not(Box<Self>),
    Operand(String),
}

/// `$valueResults`.
#[derive(Default)]
struct ValueResults {
    lengths: HashMap<Vec<u8>, i64>,
    sizes: HashMap<usize, i64>,
    r#match: HashMap<String, String>,
    search: HashMap<String, String>,
    invalid: HashSet<String>,
    /// The patterns compiled so far, `None` for one that does not compile.
    compiled: HashMap<String, Option<Arc<Pcre>>>,
}

/// `JsonCrawler`.
pub struct JsonCrawler {
    raw: Raw,
    functions_provider: Option<Arc<dyn FunctionsProvider>>,
    functions_metadata: HashMap<String, FunctionMetadata>,
    regex_budget: i64,
    /// How many more nodes the current `find()` call may visit, see
    /// [`Self::charge_node_budget`].
    node_budget: i64,
    /// The data decoded by the current `find()` call whose values do not
    /// count in `node_budget` yet.
    uncounted_data: Vec<Value>,
    query: String,
    /// Filter expressions parsed so far, so that a filter applied to many
    /// nodes is parsed once.
    parsed_filter_expressions: HashMap<String, Arc<FilterExpr>>,
    /// The whole input, decoded at most once per `find()` call.
    document: Option<Value>,
    /// The first node and the number of nodes each absolute query of a
    /// filter selects, or the error it raised.
    absolute_queries: HashMap<String, Result<(Value, usize)>>,
    /// The tokens of the queries relative to the node being filtered.
    relative_queries: HashMap<String, Arc<Vec<JsonPathToken>>>,
    /// The results of the filter operands that do not refer to the node
    /// being filtered.
    operand_results: HashMap<String, bool>,
    /// The values of the parts of filter operands that do not refer to the
    /// node being filtered, except arrays.
    scalar_results: HashMap<String, Value>,
    value_results: ValueResults,
}

impl std::fmt::Debug for JsonCrawler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JsonCrawler")
            .field("raw", &self.raw)
            .field("functions_metadata", &self.functions_metadata)
            .finish_non_exhaustive()
    }
}

impl JsonCrawler {
    /// `new JsonCrawler($raw)`.
    pub fn new(raw: impl Into<Raw>) -> Self {
        Self::with_functions(raw, None, HashMap::new())
    }

    /// `new JsonCrawler($raw, $functionsProvider, $functionsMetadata)`.
    pub fn with_functions(
        raw: impl Into<Raw>,
        functions_provider: Option<Arc<dyn FunctionsProvider>>,
        functions_metadata: HashMap<String, FunctionMetadata>,
    ) -> Self {
        Self {
            raw: raw.into(),
            functions_provider,
            functions_metadata,
            regex_budget: REGEX_WORK_BUDGET,
            node_budget: NODE_BUDGET,
            uncounted_data: Vec::new(),
            query: String::new(),
            parsed_filter_expressions: HashMap::new(),
            document: None,
            absolute_queries: HashMap::new(),
            relative_queries: HashMap::new(),
            operand_results: HashMap::new(),
            scalar_results: HashMap::new(),
            value_results: ValueResults::default(),
        }
    }

    /// `new JsonCrawler($raw)` with a PHP value, which must be a string.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a value of another type.
    pub fn from_value(raw: &Value) -> Result<Self> {
        match raw {
            Value::String(json) => Ok(Self::new(json.as_bytes().to_vec())),
            other => Err(Error::invalid_argument(format!(
                "Expected string or resource, got \"{}\".",
                other.debug_type()
            ))),
        }
    }

    fn has_function(&self, name: &str) -> bool {
        self.functions_provider
            .as_ref()
            .is_some_and(|provider| provider.has(name))
    }

    fn is_known_function(&self, name: &str) -> bool {
        JsonPathTokenizer::rfc9535_function_arity(name).is_some() || self.has_function(name)
    }

    fn return_type(&self, name: &str) -> Option<FunctionReturnType> {
        self.functions_metadata
            .get(name)
            .and_then(|metadata| metadata.return_type)
    }

    /// `find($query)`.
    fn find_query(&mut self, query: &JsonPath) -> Result<Vec<Value>> {
        self.regex_budget = REGEX_WORK_BUDGET;
        self.node_budget = NODE_BUDGET;
        query.as_str().clone_into(&mut self.query);

        if self.query.len() > MAX_QUERY_LENGTH {
            return Err(Error::json_crawler(
                &self.query,
                &format!("the query is longer than {MAX_QUERY_LENGTH} bytes"),
            ));
        }

        let result = self.evaluate(query, false).and_then(|nodes| {
            let mut normalized = HashMap::new();
            let mut lists = HashMap::new();
            let mut first_object = None;
            let result = self.normalize_storage(
                &Value::Array(PhpArray::list(nodes)),
                &mut normalized,
                &mut lists,
                &mut first_object,
                false,
            )?;
            Ok(result.values().cloned().collect())
        });

        self.document = None;
        self.absolute_queries.clear();
        self.relative_queries.clear();
        self.uncounted_data.clear();
        self.operand_results.clear();
        self.scalar_results.clear();
        self.value_results = ValueResults::default();

        if MAX_PARSED_FILTER_EXPRESSIONS < self.parsed_filter_expressions.len() {
            self.parsed_filter_expressions.clear();
        }

        result
    }

    /// `evaluate($query, $wholeDocument)`: `$wholeDocument` tells whether
    /// to evaluate the query on the whole decoded document instead of
    /// reading the smallest part of a stream it needs.
    fn evaluate(&mut self, query: &JsonPath, whole_document: bool) -> Result<Vec<Value>> {
        self.evaluate_inner(query, whole_document)
            .map_err(|error| match error.class() {
                Class::InvalidJsonPath => {
                    Error::json_crawler(query.as_str(), error.message().trim_end_matches('.'))
                        .with_previous(error)
                }
                _ => error,
            })
    }

    fn evaluate_inner(&mut self, query: &JsonPath, whole_document: bool) -> Result<Vec<Value>> {
        let tokens = JsonPathTokenizer::tokenize(query)?;
        self.validate_brackets(&tokens)?;

        let stream = match &self.raw {
            Raw::Resource(stream) if !whole_document => stream.clone(),
            _ => {
                let document = self.get_document()?;
                return self.evaluate_tokens_on_decoded_data(&tokens, &document);
            }
        };

        let simplified = match find_smallest_deserializable_string_and_path(&tokens, &stream) {
            // "0" is falsy as well: fall back to reading the entire stream
            Ok(simplified) if !simplified.json.is_empty() && simplified.json != b"0" => simplified,
            _ => {
                let document = self.get_document()?;
                return self.evaluate_tokens_on_decoded_data(&tokens, &document);
            }
        };

        let Ok(data) =
            php2rs_compatibility_tools::value::json::decode_object(&simplified.json, 512, false)
        else {
            // either the document is invalid, or JsonStreamer < 8.2 split an object as a list
            let document = self.get_document()?;
            return self.evaluate_tokens_on_decoded_data(&tokens, &document);
        };

        self.uncounted_data.push(data.clone());

        self.evaluate_tokens_on_decoded_data(&simplified.tokens, &data)
    }

    fn get_document(&mut self) -> Result<Value> {
        if let Some(document) = &self.document {
            return Ok(document.clone());
        }

        let json = match &self.raw {
            Raw::String(json) => json.clone(),
            Raw::Resource(stream) => {
                if stream.tell() != 0 {
                    stream.rewind();
                }
                stream.get_contents(None, None).unwrap_or_default()
            }
        };

        let document = php2rs_compatibility_tools::value::json::decode_object(&json, 512, false)
            .map_err(|error| Error::invalid_json_string_input(&error.to_string()))?;

        self.document = Some(document.clone());
        self.uncounted_data.push(document.clone());

        Ok(document)
    }

    /// `evaluateAbsoluteQuery($expr)`: the first node the query selects,
    /// or null, and the number of nodes it selects.
    fn evaluate_absolute_query(&mut self, expr: &str) -> Result<(Value, usize)> {
        if let Some(result) = self.absolute_queries.get(expr) {
            return result.clone();
        }

        let result = self.evaluate(&JsonPath::new(expr), true).map(|nodes| {
            let count = nodes.len();
            (nodes.into_iter().next().unwrap_or_default(), count)
        });

        match result {
            Err(error) if error.class() != Class::JsonCrawler => Err(error),
            result => {
                self.absolute_queries
                    .insert(expr.to_owned(), result.clone());
                result
            }
        }
    }

    /// `evaluateRelativeQuery($expr, $context)` for a query starting with
    /// "@".
    fn evaluate_relative_query(&mut self, expr: &str, context: &Value) -> Result<Vec<Value>> {
        if !is_array_or_object(context) {
            return Ok(Vec::new());
        }

        let tokens = if let Some(tokens) = self.relative_queries.get(expr) {
            Arc::clone(tokens)
        } else {
            let tokens = Arc::new(JsonPathTokenizer::tokenize(&JsonPath::new(format!(
                "${}",
                substr(expr, 1, None)
            )))?);
            self.relative_queries
                .insert(expr.to_owned(), Arc::clone(&tokens));
            tokens
        };

        self.evaluate_tokens_on_decoded_data(&tokens, context)
    }

    fn evaluate_tokens_on_decoded_data(
        &mut self,
        tokens: &[JsonPathToken],
        data: &Value,
    ) -> Result<Vec<Value>> {
        let mut current = vec![data.clone()];

        for token in tokens {
            let mut next = Vec::new();

            for value in &current {
                next.extend(self.evaluate_token(token, value)?);
            }

            current = next;
        }

        Ok(current)
    }

    fn evaluate_token(&mut self, token: &JsonPathToken, value: &Value) -> Result<Vec<Value>> {
        let nodes = match token.r#type {
            TokenType::Name => evaluate_name(&token.value, value),
            TokenType::Bracket => self.evaluate_bracket(&token.value, value)?,
            TokenType::Recursive => {
                let mut result = Vec::new();
                self.evaluate_recursive(value, &mut result)?;
                result
            }
        };

        self.charge_node_budget(to_i64(
            nodes.len() + token.value.len() / QUERY_BYTES_PER_NODE,
        ))?;

        Ok(nodes)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one selector parser, as upstream's evaluateBracket()"
    )]
    fn evaluate_bracket(&mut self, expr: &str, value: &Value) -> Result<Vec<Value>> {
        let Some(children) = container_values(value) else {
            return Ok(Vec::new());
        };

        self.charge_node_budget(to_i64(children.len()))?;

        if expr.contains(',') {
            let trimmed = trim(expr);
            if trimmed.starts_with(',') || trimmed.ends_with(',') {
                return Err(Error::json_crawler(
                    expr,
                    "Expression cannot have leading or trailing commas",
                ));
            }
        }

        let expr = normalize_whitespace(expr);
        let expr = expr.as_str();

        if expr == "*" {
            return Ok(children);
        }

        let list = match value {
            Value::Array(list) => Some(list),
            _ => None,
        };

        // single negative index
        if preg_match(pcre!(r"/^-\d+$/"), expr) {
            if has_leading_zero(expr) || is_integer_overflow(expr) || expr == "-0" {
                return Err(Error::json_crawler(expr, "invalid index selector"));
            }

            // numeric indices only work on lists
            let Some(list) = list else {
                return Ok(Vec::new());
            };

            let index = to_i64(list.len()) + php_int(expr);

            return Ok(list.get(&Key::Int(index)).cloned().into_iter().collect());
        }

        // single positive index
        if preg_match(pcre!(r"/^\d+$/"), expr) {
            if has_leading_zero(expr) || is_integer_overflow(expr) {
                return Err(Error::json_crawler(expr, "invalid index selector"));
            }

            // numeric indices only work on lists
            let Some(list) = list else {
                return Ok(Vec::new());
            };

            return Ok(list
                .get(&Key::Int(php_int(expr)))
                .cloned()
                .into_iter()
                .collect());
        }

        // start and end index
        if preg_match(pcre!(r"/^-?\d+(?:\s*,\s*-?\d+)*$/"), expr) {
            for expr_part in expr.split(',') {
                let expr_part = trim(expr_part);
                if has_leading_zero(expr_part)
                    || is_integer_overflow(expr_part)
                    || expr_part == "-0"
                {
                    return Err(Error::json_crawler(expr, "invalid index selector"));
                }
            }

            // numeric indices only work on lists
            let Some(list) = list else {
                return Ok(Vec::new());
            };

            let mut result = Vec::new();
            for index in expr.split(',') {
                let mut index = php_int(trim(index));
                if index < 0 {
                    index += to_i64(list.len());
                }
                if let Some(value) = list.get(&Key::Int(index)) {
                    result.push(value.clone());
                }
            }

            return Ok(result);
        }

        if let Some(matches) = preg_captures(
            pcre!(r"/^((?:-?\d++)?)\s*+:\s*+((?:-?\d++)?)(?:\s*+:\s*+((?:-?\d++)?))?$/"),
            expr,
        ) {
            let start_str = trim(&matches[1]);
            let end_str = trim(&matches[2]);
            let step_str = matches.get(3).map_or("1", |step| trim(step));

            if has_leading_zero(start_str)
                || has_leading_zero(end_str)
                || has_leading_zero(step_str)
            {
                return Err(Error::json_crawler(
                    expr,
                    "slice selector numbers cannot have leading zeros",
                ));
            }

            if start_str == "-0" || end_str == "-0" || step_str == "-0" {
                return Err(Error::json_crawler(
                    expr,
                    "slice selector cannot contain negative zero",
                ));
            }

            if is_integer_overflow(start_str)
                || is_integer_overflow(end_str)
                || is_integer_overflow(step_str)
            {
                return Err(Error::json_crawler(expr, "slice selector integer overflow"));
            }

            let Some(list) = list.filter(|list| list.is_list()) else {
                return Ok(Vec::new());
            };

            return Ok(slice(list, start_str, end_str, step_str));
        }

        // comma-separated expressions with at least one filter (e.g. "?@.a,?@.b", "?@.a,1", "1,?@.a=='b',1:")
        if expr.contains(',') && expr.contains('?') && is_valid_mixed_bracket_expression(expr)? {
            let mut result = Vec::new();
            for part in parse_comma_separated_values(expr) {
                let part = trim(&part);

                if let Some(filter) = part.strip_prefix('?') {
                    let parsed = self.get_parsed_filter_expression(trim(filter))?;
                    result.extend(self.evaluate_filter(&parsed, value)?);

                    continue;
                }

                result.extend(self.evaluate_bracket(part, value)?);
            }

            return Ok(result);
        }

        // filter expressions
        if let Some(filter) = expr.strip_prefix('?') {
            let mut filter_expr = trim(filter).to_owned();

            // is it a function call?
            if preg_match(
                pcre!(r"/^(\w+)\s*\([^()]*\)\s*([<>=!]+.*)?$/"),
                &filter_expr,
            ) {
                filter_expr = format!("({filter_expr})");
            }

            let mut needs_parentheses = true;
            if let Some(unwrapped) = unwrap_parentheses(&filter_expr) {
                needs_parentheses = false;
                filter_expr = unwrapped.to_owned();
            }

            if filter_expr.is_empty() {
                return Err(Error::json_crawler(
                    expr,
                    "empty expressions are not allowed",
                ));
            }

            if needs_parentheses && !filter_expr.starts_with('(') {
                filter_expr = format!("({filter_expr})");
            }

            let parsed = self.get_parsed_filter_expression(&filter_expr)?;

            return self.evaluate_filter(&parsed, value);
        }

        // comma-separated values, e.g. `['key1', 'key2', 123]` or `[0, 1, 'key']`
        if expr.contains(',') {
            let parts = parse_comma_separated_values(expr);

            if parts.iter().any(String::is_empty) {
                return Err(Error::json_crawler(
                    expr,
                    "Expression cannot have empty selectors",
                ));
            }

            let mut result = Vec::new();

            for part in &parts {
                let part = trim(part);

                if part == "*" {
                    self.charge_node_budget(to_i64(children.len()))?;
                    result.extend(children.iter().cloned());
                } else if let Some(matches) =
                    preg_captures(pcre!(r#"/^(['"])((?:(?!\1)[^\\]|\\.)*+)\1$/"#), part)
                {
                    let key = unescape_string(&matches[2], quote_of(&matches[1]))?;

                    if is_std_class(value) {
                        result.extend(get_value_if_key_exists(value, &key));
                    }
                } else if preg_match(pcre!(r"/^-?\d+$/"), part) {
                    if has_leading_zero(part) || is_integer_overflow(part) || part == "-0" {
                        return Err(Error::json_crawler(part, "invalid index selector"));
                    }

                    let Some(list) = list else {
                        continue;
                    };

                    let mut index = php_int(part);
                    if index < 0 {
                        index += to_i64(list.len());
                    }

                    if let Some(value) = list.get(&Key::Int(index)) {
                        result.push(value.clone());
                    }
                } else if part.starts_with('?')
                    || preg_match(
                        pcre!(r"/^(-?\d*+)\s*+:\s*+(-?\d*+)(?:\s*+:\s*+(-?\d*+))?$/"),
                        part,
                    )
                {
                    // slices, and filters listed next to an invalid selector
                    result.extend(self.evaluate_bracket(part, value)?);
                } else {
                    return Err(Error::invalid_json_path(
                        &format!("Unsupported bracket expression \"{part}\"."),
                        None,
                    ));
                }
            }

            return Ok(result);
        }

        if let Some(matches) = preg_captures(pcre!(r#"/^(['"])((?:(?!\1)[^\\]|\\.)*+)\1$/"#), expr)
        {
            let key = unescape_string(&matches[2], quote_of(&matches[1]))?;

            if list.is_some() {
                return Ok(Vec::new());
            }

            return Ok(get_value_if_key_exists(value, &key));
        }

        Err(Error::invalid_json_path(
            &format!("Unsupported bracket expression \"{expr}\"."),
            None,
        ))
    }

    /// `evaluateFilter($expr, $value)` for an expression parsed by
    /// [`Self::parse_filter_expression`].
    fn evaluate_filter(&mut self, expr: &FilterExpr, value: &Value) -> Result<Vec<Value>> {
        let Some(children) = container_values(value) else {
            return Ok(Vec::new());
        };

        let mut result = Vec::new();
        for item in children {
            if self.evaluate_filter_expression(expr, &item)? {
                result.push(item);
            }
        }

        Ok(result)
    }

    fn get_parsed_filter_expression(&mut self, expr: &str) -> Result<Arc<FilterExpr>> {
        if let Some(parsed) = self.parsed_filter_expressions.get(expr) {
            return Ok(Arc::clone(parsed));
        }

        self.validate_filter_expression(expr, 0)?;
        let parsed = Arc::new(parse_filter_expression(expr, 0));
        self.parsed_filter_expressions
            .insert(expr.to_owned(), Arc::clone(&parsed));

        Ok(parsed)
    }

    fn evaluate_filter_expression(&mut self, expr: &FilterExpr, context: &Value) -> Result<bool> {
        self.charge_node_budget(1)?;

        Ok(match expr {
            FilterExpr::And(left, right) => {
                self.evaluate_filter_expression(left, context)?
                    && self.evaluate_filter_expression(right, context)?
            }
            FilterExpr::Or(left, right) => {
                self.evaluate_filter_expression(left, context)?
                    || self.evaluate_filter_expression(right, context)?
            }
            FilterExpr::Not(operand) => !self.evaluate_filter_expression(operand, context)?,
            FilterExpr::TooComplex(operand) => {
                return Err(Error::json_crawler(
                    operand,
                    "filter expression is too long or too deeply nested",
                ));
            }
            FilterExpr::Operand(operand) if operand.contains('@') => {
                self.evaluate_filter_operand(operand, context)?
            }
            FilterExpr::Operand(operand) => {
                if let Some(result) = self.operand_results.get(operand) {
                    *result
                } else {
                    let result = self.evaluate_filter_operand(operand, context)?;
                    self.operand_results.insert(operand.clone(), result);
                    result
                }
            }
        })
    }

    fn evaluate_filter_operand(&mut self, expr: &str, context: &Value) -> Result<bool> {
        self.charge_node_budget(to_i64(1 + expr.len() / QUERY_BYTES_PER_NODE))?;

        for (op, len) in COMPARISON_OPERATORS {
            if expr.contains(op) {
                let Some(op_pos) = find_operator_position(expr, op) else {
                    continue;
                };

                let left = trim(substr(expr, 0, Some(op_pos)));
                let right = trim(substr(expr, op_pos + len, None));
                let left_value = self.evaluate_scalar(left, context)?;

                // a value equals itself, however large it is
                if left == right && (op == "==" || op == "!=") {
                    return Ok(op == "==");
                }

                let right_value = self.evaluate_scalar(right, context)?;

                return self.compare(&left_value, &right_value, op);
            }
        }

        if expr == "@" || expr == "$" {
            return Ok(true);
        }

        if expr.starts_with('$') {
            return match self.evaluate_absolute_query(expr) {
                Ok((_, count)) => Ok(0 < count),
                Err(error) if error.class() == Class::JsonCrawler => {
                    if 0 > self.regex_budget || 0 > self.node_budget {
                        return Err(error);
                    }

                    Ok(false)
                }
                Err(error) => Err(error),
            };
        }

        if expr.starts_with('@') {
            return Ok(!self.evaluate_relative_query(expr, context)?.is_empty());
        }

        // function calls
        if let Some(matches) = preg_captures(pcre!(r"/^(\w++)\s*+\((.*)\)$/"), expr) {
            let function_name = trim(&matches[1]);
            if !self.is_known_function(function_name) {
                return Err(Error::json_crawler(
                    expr,
                    &format!("invalid function \"{function_name}\""),
                ));
            }

            self.validate_function_test_return_type(expr)?;

            let function_result = self.evaluate_function(
                function_name,
                matches.get(2).map_or("", String::as_str),
                context,
            )?;

            return Ok(match &function_result {
                Value::Int(i) => *i > 0,
                Value::Float(f) => *f > 0.0,
                Value::String(s)
                    if php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()) =>
                {
                    php2rs_compatibility_tools::value::ops::to_float(&function_result) > 0.0
                }
                other => other.is_truthy(),
            });
        }

        Ok(false)
    }

    fn evaluate_scalar(&mut self, expr: &str, context: &Value) -> Result<Value> {
        if expr.contains('@') {
            return self.compute_scalar(expr, context);
        }

        if let Some(value) = self.scalar_results.get(expr) {
            return Ok(value.clone());
        }

        let value = self.compute_scalar(expr, context)?;
        if !matches!(value, Value::Array(_)) {
            self.scalar_results.insert(expr.to_owned(), value.clone());
        }

        Ok(value)
    }

    fn compute_scalar(&mut self, expr: &str, context: &Value) -> Result<Value> {
        let expr = normalize_whitespace(expr);
        let expr = expr.as_str();
        self.charge_node_budget(to_i64(expr.len() / QUERY_BYTES_PER_NODE))?;

        if is_json_number(expr) {
            return Ok(
                if expr.contains('.') || expr.to_ascii_lowercase().contains('e') {
                    Value::Float(expr.parse().unwrap_or(0.0))
                } else {
                    Value::Int(php_int(expr))
                },
            );
        }

        // only validate tokens that look like standalone numbers
        if preg_match(pcre!(r"/^[\d+\-.eE]+$/"), expr) && preg_match(pcre!(r"/\d/"), expr) {
            return Err(Error::json_crawler(
                expr,
                &format!("Invalid number format \"{expr}\""),
            ));
        }

        match expr {
            "@" => return Ok(context.clone()),
            "true" => return Ok(Value::Bool(true)),
            "false" => return Ok(Value::Bool(false)),
            "null" => return Ok(Value::Null),
            _ => {}
        }

        // string literals
        if let Some(matches) = preg_captures(pcre!(r#"/^(['"])(.*)\1$/"#), expr) {
            return Ok(Value::from(unescape_string(
                &matches[2],
                quote_of(&matches[1]),
            )?));
        }

        // absolute path references
        if expr.starts_with('$') {
            let (node, nodelist_size) = self.evaluate_absolute_query(expr)?;

            return Ok(if nodelist_size > 0 {
                node
            } else {
                Nothing::value()
            });
        }

        // current node references
        if expr.starts_with('@') {
            let results = self.evaluate_relative_query(expr, context)?;

            return Ok(results.into_iter().next().unwrap_or_else(Nothing::value));
        }

        // function calls
        if let Some(matches) = preg_captures(pcre!(r"/^(\w++)\((.*)\)$/"), expr) {
            let function_name = trim(&matches[1]);
            if !self.is_known_function(function_name) {
                return Err(Error::json_crawler(
                    expr,
                    &format!("invalid function \"{function_name}\""),
                ));
            }

            return self.evaluate_function(
                function_name,
                matches.get(2).map_or("", String::as_str),
                context,
            );
        }

        Ok(Value::Null)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "argument evaluation and the built-in functions, as upstream's evaluateFunction()"
    )]
    fn evaluate_function(&mut self, name: &str, args: &str, context: &Value) -> Result<Value> {
        let args = trim(args);
        let arg_strings = if args.is_empty() {
            Vec::new()
        } else {
            parse_comma_separated_values(args)
        };
        let expected_arg_count = JsonPathTokenizer::rfc9535_function_arity(name).or_else(|| {
            self.functions_metadata
                .get(name)
                .and_then(|metadata| metadata.arity)
        });

        if let Some(expected) = expected_arg_count
            && arg_strings.len() != expected
        {
            return Err(Error::json_crawler(
                args,
                &format!(
                    "the JsonPath function \"{name}\" requires exactly {expected} argument(s)"
                ),
            ));
        }

        if arg_strings.iter().any(String::is_empty) {
            return Err(Error::json_crawler(
                args,
                &format!("the JsonPath function \"{name}\" cannot have an empty argument"),
            ));
        }

        // Parse and evaluate arguments
        let mut arg_list = Vec::new();
        let mut nodelist_sizes = Vec::new();
        for arg in &arg_strings {
            let arg = trim(arg);
            if arg.starts_with('$') {
                // special handling for absolute paths
                let (node, size) = self.evaluate_absolute_query(arg)?;
                arg_list.push(node);
                nodelist_sizes.push(size);
            } else if !arg.starts_with('@') {
                // special handling for @ to track nodelist size
                arg_list.push(self.evaluate_scalar(arg, context)?);
                nodelist_sizes.push(1);
            } else if arg == "@" {
                arg_list.push(context.clone());
                nodelist_sizes.push(1);
            } else {
                let results = self.evaluate_relative_query(arg, context)?;
                nodelist_sizes.push(results.len());
                arg_list.push(results.into_iter().next().unwrap_or_default());
            }
        }

        let value = arg_list.first().cloned().unwrap_or_default();
        let nodelist_size = nodelist_sizes.first().copied().unwrap_or(0);

        if nodelist_size > 1 && JsonPathTokenizer::SINGULAR_ARGUMENT_FUNCTIONS.contains(&name) {
            return Err(Error::json_crawler(
                args,
                &format!("non-singular query is not allowed as argument to \"{name}\" function"),
            ));
        }

        if let Some(function) = self
            .functions_provider
            .as_ref()
            .filter(|provider| provider.has(name))
            .and_then(|provider| provider.get(name))
        {
            return function(&arg_list).map_err(|message| {
                Error::invalid_json_path(
                    &format!(
                        "An error occurred while executing the custom JsonPath function \"{name}\": {message}"
                    ),
                    None,
                )
            });
        }

        Ok(match name {
            "length" => match &value {
                Value::String(s) => {
                    let length = if let Some(length) = self.value_results.lengths.get(s.as_bytes())
                    {
                        *length
                    } else {
                        let length = mb_strlen(s);
                        self.value_results
                            .lengths
                            .insert(s.as_bytes().to_vec(), length);
                        length
                    };
                    Value::Int(length)
                }
                Value::Array(array) => Value::Int(to_i64(array.len())),
                Value::Object(object) if is_std_class_object(object) => {
                    let id = object_id(object);
                    let size = *self
                        .value_results
                        .sizes
                        .entry(id)
                        .or_insert_with(|| to_i64(object.properties().len()));
                    Value::Int(size)
                }
                _ => Nothing::value(),
            },
            "count" => Value::Int(to_i64(nodelist_size)),
            "match" | "search" => match (&value, arg_list.get(1)) {
                (Value::String(subject), Some(Value::String(regex))) => {
                    let regex = String::from_utf8_lossy(regex.as_bytes()).into_owned();
                    let cached = if name == "match" {
                        self.value_results.r#match.get(&regex)
                    } else {
                        self.value_results.search.get(&regex)
                    };
                    let pattern = if let Some(pattern) = cached {
                        pattern.clone()
                    } else {
                        let transformed = self.transform_json_path_regex(&regex)?;
                        let pattern = if name == "match" {
                            format!("/\\A(?:{transformed})\\z/u")
                        } else {
                            format!("/{transformed}/u")
                        };
                        let cache = if name == "match" {
                            &mut self.value_results.r#match
                        } else {
                            &mut self.value_results.search
                        };
                        cache.insert(regex.clone(), pattern.clone());
                        pattern
                    };
                    Value::Bool(self.safe_regex_match(&pattern, subject.as_bytes(), &regex)?)
                }
                _ => Value::Bool(false),
            },
            "value" => {
                if nodelist_size == 1 {
                    value
                } else {
                    Nothing::value()
                }
            }
            _ => Value::Null,
        })
    }

    fn evaluate_recursive(&mut self, value: &Value, result: &mut Vec<Value>) -> Result<()> {
        let Some(children) = container_values(value) else {
            return Ok(());
        };

        result.push(value.clone());
        self.charge_node_budget(to_i64(children.len()))?;

        for item in &children {
            if is_array_or_object(item) {
                self.evaluate_recursive(item, result)?;
            }
        }

        Ok(())
    }

    fn compare(&mut self, left: &Value, right: &Value, operator: &str) -> Result<bool> {
        Ok(match operator {
            "==" => self.compare_equality(left, right)?,
            "!=" => !self.compare_equality(left, right)?,
            "<" => compare_less_than(left, right),
            ">" => compare_less_than(right, left),
            "<=" => compare_less_than(left, right) || self.compare_equality(left, right)?,
            ">=" => compare_less_than(right, left) || self.compare_equality(left, right)?,
            _ => false,
        })
    }

    fn compare_equality(&mut self, left: &Value, right: &Value) -> Result<bool> {
        let left_is_nothing = Nothing::is(left);
        let right_is_nothing = Nothing::is(right);

        if left_is_nothing && right_is_nothing {
            return Ok(true);
        }

        if left_is_nothing || right_is_nothing {
            return Ok(false);
        }

        Ok(match (left, right) {
            (Value::Int(l), Value::Int(r)) => l == r,
            (Value::Int(l), Value::Float(r)) => float_eq(int_to_float(*l), *r),
            (Value::Float(l), Value::Int(r)) => float_eq(*l, int_to_float(*r)),
            (Value::Float(l), Value::Float(r)) => float_eq(*l, *r),
            (Value::String(l), Value::String(r)) => l.as_bytes() == r.as_bytes(),
            (Value::Bool(l), Value::Bool(r)) => l == r,
            (Value::Null, Value::Null) => true,
            // arrays must have equal length and equal corresponding elements
            (Value::Array(l), Value::Array(r)) => self.compare_arrays_deep(l, r)?,
            // objects must have identical names and equal corresponding values
            (Value::Object(l), Value::Object(r))
                if is_std_class_object(l) && is_std_class_object(r) =>
            {
                self.compare_objects_deep(&l.properties(), &r.properties())?
            }
            // different types are not equal
            _ => false,
        })
    }

    fn compare_arrays_deep(&mut self, left: &PhpArray, right: &PhpArray) -> Result<bool> {
        if left.is_list() != right.is_list() || left.len() != right.len() {
            return Ok(false);
        }

        self.charge_node_budget(to_i64(left.len()))?;

        for (key, value) in left.iter() {
            match right.get(key) {
                Some(other) if self.compare_equality(value, other)? => {}
                _ => return Ok(false),
            }
        }

        Ok(true)
    }

    fn compare_objects_deep(&mut self, left: &PhpArray, right: &PhpArray) -> Result<bool> {
        for (key, value) in left.iter() {
            self.charge_node_budget(1)?;

            match right.get(key) {
                Some(other) if self.compare_equality(value, other)? => {}
                _ => return Ok(false),
            }
        }

        Ok(right.keys().all(|key| left.contains_key(key)))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one validator, as upstream's validateFilterExpression()"
    )]
    fn validate_filter_expression(&mut self, expr: &str, depth: usize) -> Result<()> {
        let expr = trim(expr);

        if depth > MAX_FILTER_EXPRESSION_DEPTH || expr.len() > MAX_FILTER_EXPRESSION_LENGTH {
            return Err(Error::json_crawler(
                expr,
                "filter expression is too long or too deeply nested",
            ));
        }

        let inner = strip_wrapping_parentheses(expr);
        if inner.is_empty() {
            return Err(Error::json_crawler(
                expr,
                "empty expressions are not allowed",
            ));
        }

        let expr = inner;

        if let Some((operator, position)) = find_rightmost_logical_operator(expr) {
            let left = trim(substr(expr, 0, Some(position)));
            let right = trim(substr(expr, position + operator.len(), None));

            if left.is_empty() || right.is_empty() {
                return Err(Error::json_crawler(
                    expr,
                    "empty expressions are not allowed",
                ));
            }

            self.validate_filter_expression(left, depth + 1)?;
            self.validate_filter_expression(right, depth + 1)?;

            return Ok(());
        }

        if expr.starts_with('!') && !expr.starts_with("!=") {
            let operand = trim(substr(expr, 1, None));

            if operand.is_empty() {
                return Err(Error::json_crawler(
                    expr,
                    "empty expressions are not allowed",
                ));
            }

            if operand.starts_with('!') {
                return Err(Error::json_crawler(
                    expr,
                    "logical NOT operator cannot be repeated",
                ));
            }

            self.validate_filter_expression(operand, depth + 1)?;

            for (op, _) in COMPARISON_OPERATORS {
                if find_operator_position(operand, op).is_some() {
                    return Err(Error::json_crawler(
                        expr,
                        "logical NOT operator cannot apply to a comparison",
                    ));
                }
            }

            return Ok(());
        }

        for (op, len) in COMPARISON_OPERATORS {
            if expr.contains(op) {
                let Some(op_pos) = find_operator_position(expr, op) else {
                    continue;
                };

                let left = trim(substr(expr, 0, Some(op_pos)));
                let right = trim(substr(expr, op_pos + len, None));

                if left.is_empty() || right.is_empty() {
                    return Err(Error::json_crawler(expr, "comparison operand is missing"));
                }

                if left.starts_with('(') || right.starts_with('(') {
                    return Err(Error::json_crawler(
                        expr,
                        "parenthesized expression is not comparable",
                    ));
                }

                for (chained_op, _) in COMPARISON_OPERATORS {
                    if find_operator_position(left, chained_op).is_some()
                        || find_operator_position(right, chained_op).is_some()
                    {
                        return Err(Error::json_crawler(
                            expr,
                            "comparison operator cannot be chained",
                        ));
                    }
                }

                if !is_comparable(left) || !is_comparable(right) {
                    return Err(Error::json_crawler(expr, "operand is not comparable"));
                }

                for operand in [left, right] {
                    if (operand.starts_with('@') || operand.starts_with('$'))
                        && !is_singular_query(operand, true)
                    {
                        return Err(Error::json_crawler(
                            operand,
                            "non-singular query is not comparable",
                        ));
                    }

                    if preg_match(pcre!(r"/^(?:match|search)\(/"), operand) {
                        return Err(Error::json_crawler(
                            operand,
                            "the result of match() and search() is not comparable",
                        ));
                    }

                    self.validate_operand(operand)?;
                }

                self.validate_function_return_type(left)?;
                self.validate_function_return_type(right)?;

                return Ok(());
            }
        }

        self.validate_operand(expr)?;
        self.validate_function_test_return_type(expr)?;

        if !expr.starts_with('@')
            && !expr.starts_with('$')
            && !preg_match(pcre!(r"/^(?!(?:length|count|value)\()\w+\(.*\)$/s"), expr)
        {
            return Err(Error::json_crawler(
                expr,
                "literals and function results must be compared",
            ));
        }

        Ok(())
    }

    fn validate_operand(&mut self, expr: &str) -> Result<()> {
        let expr = trim(expr);
        self.charge_node_budget(to_i64(1 + expr.len() / QUERY_BYTES_PER_NODE))?;

        if expr.starts_with('@') || expr.starts_with('$') {
            let tokens =
                JsonPathTokenizer::tokenize(&JsonPath::new(format!("${}", substr(expr, 1, None))))?;
            return self.validate_brackets(&tokens);
        }

        // is there a function call?
        let Some(matches) = preg_captures(pcre!(r"/^(\w+)\((.*)\)$/"), expr) else {
            return Ok(());
        };

        let function_name = matches[1].as_str();
        if !self.is_known_function(function_name) {
            return Err(Error::json_crawler(
                expr,
                &format!("invalid function \"{function_name}\""),
            ));
        }

        for arg in parse_comma_separated_values(matches.get(2).map_or("", String::as_str)) {
            if JsonPathTokenizer::SINGULAR_ARGUMENT_FUNCTIONS.contains(&function_name)
                && (arg.starts_with('@') || arg.starts_with('$'))
                && !is_singular_query(&arg, false)
            {
                return Err(Error::json_crawler(
                    &arg,
                    &format!(
                        "non-singular query is not allowed as argument to \"{function_name}\" function"
                    ),
                ));
            }

            self.validate_operand(&arg)?;
        }

        Ok(())
    }

    fn validate_brackets(&mut self, tokens: &[JsonPathToken]) -> Result<()> {
        // RFC 9535 requires the selectors to be checked whatever the value they would be applied to
        let empty = Value::Array(PhpArray::new());
        for token in tokens {
            if token.r#type == TokenType::Bracket {
                self.evaluate_bracket(&token.value, &empty)?;
            }
        }

        Ok(())
    }

    fn validate_function_return_type(&self, expr: &str) -> Result<()> {
        let Some(matches) = preg_captures(pcre!(r"/^(\w+)\s*\(/"), trim(expr)) else {
            return Ok(());
        };

        let function_name = matches[1].as_str();
        match self.return_type(function_name) {
            None | Some(FunctionReturnType::Value) => Ok(()),
            Some(return_type) => Err(Error::json_crawler(
                expr,
                &format!(
                    "the result of the custom JsonPath function \"{function_name}\" ({}Type) cannot be used in comparisons",
                    return_type.name()
                ),
            )),
        }
    }

    fn validate_function_test_return_type(&self, expr: &str) -> Result<()> {
        let Some(matches) = preg_captures(pcre!(r"/^(\w+)\s*\(/"), trim(expr)) else {
            return Ok(());
        };

        let function_name = matches[1].as_str();
        match self.return_type(function_name) {
            Some(FunctionReturnType::Value) => Err(Error::json_crawler(
                expr,
                &format!(
                    "the result of the custom JsonPath function \"{function_name}\" (ValueType) cannot be used in test expressions"
                ),
            )),
            _ => Ok(()),
        }
    }

    /// `safeRegexMatch($pattern, $subject, $regex)`: matches a pattern
    /// taken from the query, spending a bounded amount of work.
    ///
    /// Upstream sets `pcre.backtrack_limit` from the work the call may do,
    /// and takes that work from a budget shared by every regex a single
    /// `find()` evaluates. The same work is charged here; the engine has
    /// its own fixed backtracking limit, and a match that hits it gets a
    /// larger share of the budget, as upstream escalates.
    fn safe_regex_match(&mut self, pattern: &str, subject: &[u8], regex: &str) -> Result<bool> {
        if self.value_results.invalid.contains(pattern) {
            return Ok(false);
        }

        let compiled = self
            .value_results
            .compiled
            .entry(pattern.to_owned())
            .or_insert_with(|| Pcre::new(pattern.as_bytes()).ok().map(Arc::new))
            .clone();

        let starting_positions = 1 + to_i64(subject.len());
        let mut limit = REGEX_BACKTRACK_LIMIT.min(
            (REGEX_WORK_PER_CALL + REGEX_WORK_PER_BYTE * to_i64(subject.len()))
                / starting_positions,
        );

        loop {
            let work = limit * starting_positions;
            if work > self.regex_budget {
                break;
            }
            self.regex_budget -= work;

            let Some(compiled) = &compiled else {
                // a pattern that does not compile is not compiled again for each node
                self.value_results.invalid.insert(pattern.to_owned());

                return Ok(false);
            };

            match compiled.is_match(subject) {
                Ok(result) => return Ok(result),
                Err(error) if !error.0.contains("acktrack") => return Ok(false),
                Err(_) => {}
            }

            if limit == REGEX_BACKTRACK_LIMIT {
                break;
            }

            limit = REGEX_BACKTRACK_LIMIT.min(limit * REGEX_WORK_ESCALATION);
        }

        self.regex_budget = -1;

        Err(Error::json_crawler(
            regex,
            "the regular expression needs more backtracking than allowed",
        ))
    }

    /// `chargeNodeBudget($nodes)`: takes nodes from the budget of the
    /// current `find()` call.
    ///
    /// The budget starts at a floor and, once that is spent, grows with
    /// the number of values decoded by the call, which are counted only
    /// then.
    fn charge_node_budget(&mut self, nodes: i64) -> Result<()> {
        self.node_budget -= nodes;
        if 0 <= self.node_budget {
            return Ok(());
        }

        for data in std::mem::take(&mut self.uncounted_data) {
            let values = match container_values(&data) {
                Some(_) => count_nested_values(&data),
                None => 1,
            };
            self.node_budget += NODE_BUDGET_PER_VALUE * values;
        }

        if 0 > self.node_budget {
            return Err(Error::json_crawler(
                &self.query,
                "the query visits more nodes than allowed",
            ));
        }

        Ok(())
    }

    /// `transformJsonPathRegex($pattern)`: transforms `JSONPath` regex
    /// patterns to comply with RFC 9485.
    fn transform_json_path_regex(&mut self, pattern: &str) -> Result<String> {
        self.charge_node_budget(to_i64(pattern.len() / QUERY_BYTES_PER_NODE))?;

        let bytes = pattern.as_bytes();
        let mut result = Vec::with_capacity(bytes.len());
        let mut in_char_class = false;
        let mut i = 0;

        while let Some(&char) = bytes.get(i) {
            match char {
                b'\\' => {
                    result.push(char);
                    if let Some(&next) = bytes.get(i + 1) {
                        result.push(next);
                        i += 1;
                    }
                }
                b'[' => {
                    in_char_class = true;
                    result.push(char);
                }
                b']' => {
                    in_char_class = false;
                    result.push(char);
                }
                b'.' if !in_char_class => result.extend_from_slice(br"[^\r\n]"),
                // I-Regexp has no anchors
                b'^' | b'$' if !in_char_class => result.extend_from_slice(&[b'\\', char]),
                b'/' => result.extend_from_slice(br"\/"),
                _ => result.push(char),
            }
            i += 1;
        }

        Ok(String::from_utf8_lossy(&result).into_owned())
    }

    /// `normalizeStorage()`: converts the objects a node holds to arrays,
    /// sharing the conversion of the objects, and of the arrays that hold
    /// them, between the nodes that hold them. As the document is a tree,
    /// the first object an array holds and the depth of this object tell
    /// which array of the document it is.
    fn normalize_storage(
        &mut self,
        data: &Value,
        normalized: &mut HashMap<usize, PhpArray>,
        lists: &mut HashMap<(usize, usize), PhpArray>,
        first_object: &mut Option<(usize, usize)>,
        shared: bool,
    ) -> Result<PhpArray> {
        let mut result = match data {
            Value::Array(array) => array.clone(),
            Value::Object(object) => object.properties(),
            _ => PhpArray::new(),
        };
        *first_object = None;
        self.charge_node_budget(to_i64(result.len()))?;

        let entries: Vec<(Key, Value)> = result
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();

        for (key, value) in entries {
            let mut value_first_object = None;
            let value = match &value {
                Value::Object(object) if is_std_class_object(object) => {
                    let id = object_id(object);
                    let converted = if let Some(converted) = normalized.get(&id) {
                        converted.clone()
                    } else {
                        let mut ignored = None;
                        let converted =
                            self.normalize_storage(&value, normalized, lists, &mut ignored, false)?;
                        normalized.insert(id, converted.clone());
                        converted
                    };
                    value_first_object = Some((id, 0));
                    converted
                }
                Value::Array(array) if !array.is_empty() => self.normalize_storage(
                    &value,
                    normalized,
                    lists,
                    &mut value_first_object,
                    true,
                )?,
                _ => continue,
            };

            let Some((object, depth)) = value_first_object else {
                continue;
            };

            if first_object.is_none() {
                let first = (object, 1 + depth);
                *first_object = Some(first);

                if shared && let Some(list) = lists.get(&first) {
                    return Ok(list.clone());
                }

                // a copy takes the room of 8 values at least
                self.charge_node_budget(NODES_PER_ARRAY_COPY)?;
            }

            result.insert(key, Value::Array(value));
        }

        if shared && let Some(first) = *first_object {
            lists.insert(first, result.clone());
        }

        Ok(result)
    }
}

impl JsonCrawlerInterface for JsonCrawler {
    fn find(&mut self, query: impl Into<JsonPath>) -> Result<Vec<Value>> {
        self.find_query(&query.into())
    }
}

/// `parseFilterExpression($expr, $depth)`: splits a filter expression
/// into a tree of logical operations, leaving the operands as they are.
fn parse_filter_expression(expr: &str, depth: usize) -> FilterExpr {
    let expr = normalize_whitespace(expr);

    if depth > MAX_FILTER_EXPRESSION_DEPTH || expr.len() > MAX_FILTER_EXPRESSION_LENGTH {
        // reported when the node is reached, so that a branch that is never evaluated stays silent
        return FilterExpr::TooComplex(expr);
    }

    let expr = strip_wrapping_parentheses(&expr);

    // logical operators bind less tightly than the negation
    if let Some((operator, position)) = find_rightmost_logical_operator(expr) {
        let left = Box::new(parse_filter_expression(
            trim(substr(expr, 0, Some(position))),
            depth + 1,
        ));
        let right = Box::new(parse_filter_expression(
            trim(substr(expr, position + operator.len(), None)),
            depth + 1,
        ));
        return if operator == "||" {
            FilterExpr::Or(left, right)
        } else {
            FilterExpr::And(left, right)
        };
    }

    if let Some(operand) = expr.strip_prefix('!') {
        return FilterExpr::Not(Box::new(parse_filter_expression(trim(operand), depth + 1)));
    }

    FilterExpr::Operand(expr.to_owned())
}

/// `stripWrappingParentheses($expr)`: removes the outer parentheses as
/// long as they wrap the whole expression.
fn strip_wrapping_parentheses(mut expr: &str) -> &str {
    while let Some(unwrapped) = unwrap_parentheses(expr) {
        expr = unwrapped;
    }

    expr
}

/// `findRightmostLogicalOperator($expr)`: the operator and its position.
fn find_rightmost_logical_operator(expr: &str) -> Option<(&'static str, usize)> {
    let masked = mask_string_literals(expr);
    let bytes = masked.as_bytes();

    for operator in ["||", "&&"] {
        let mut rightmost = None;
        let mut depth: i64 = 0;
        let mut i = 0;

        while i < bytes.len() {
            match bytes[i] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                _ if depth == 0 && bytes[i..].starts_with(operator.as_bytes()) => {
                    rightmost = Some(i);
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }

        if let Some(position) = rightmost {
            return Some((operator, position));
        }
    }

    None
}

/// `findOperatorPosition($expr, $op)`.
fn find_operator_position(expr: &str, op: &str) -> Option<usize> {
    let masked = mask_string_literals(expr);
    let bytes = masked.as_bytes();
    let mut bracket_depth: i64 = 0;
    let mut parenthesis_depth: i64 = 0;
    let last = bytes.len().checked_sub(op.len())?;

    for i in 0..=last {
        match bytes[i] {
            b'[' => bracket_depth += 1,
            b']' => bracket_depth -= 1,
            b'(' => parenthesis_depth += 1,
            b')' => parenthesis_depth -= 1,
            _ if bracket_depth == 0
                && parenthesis_depth == 0
                && bytes[i..].starts_with(op.as_bytes()) =>
            {
                return Some(i);
            }
            _ => {}
        }
    }

    None
}

/// `isSingularQuery($expr)`: a leading "@" or "$" followed by name and
/// index selectors only (RFC 9535, section 2.3.5.1).
fn is_singular_query(expr: &str, is_operand: bool) -> bool {
    let expr = trim(expr);
    let bytes = expr.as_bytes();
    let length = bytes.len();

    if length == 0 || (bytes[0] != b'@' && bytes[0] != b'$') {
        return false;
    }

    let is_blank = |b: u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r');
    let mut i = 1;
    while i < length {
        if is_blank(bytes[i]) {
            i += 1;
            continue;
        }

        if bytes[i] == b'.' {
            if bytes.get(i + 1) == Some(&b'.') {
                return false;
            }

            i += 1;
            let start = i;
            while i < length && !matches!(bytes[i], b'.' | b'[') && !is_blank(bytes[i]) {
                i += 1;
            }

            if !is_member_name(&expr[start..i]) {
                return false;
            }

            continue;
        }

        if bytes[i] != b'[' {
            return false;
        }

        i += 1;
        let start = i;
        let mut quote = None;
        while i < length {
            let char = bytes[i];
            if let Some(q) = quote {
                if char == b'\\' {
                    i += 1;
                } else if char == q {
                    quote = None;
                }
            } else if char == b'"' || char == b'\'' {
                quote = Some(char);
            } else if char == b']' {
                break;
            }

            i += 1;
        }

        if i >= length {
            return false;
        }

        let mut selector = substr(expr, start, Some(i - start));
        if !is_operand {
            selector = trim(selector);
        }
        i += 1;

        if !preg_match(pcre!(r"/^-?+\d++$/D"), selector)
            && !preg_match(pcre!(r"/^'(?:[^'\\]|\\.)*+'$/sD"), selector)
            && !preg_match(pcre!(r#"/^"(?:[^"\\]|\\.)*+"$/sD"#), selector)
        {
            return false;
        }
    }

    true
}

/// `/^[A-Za-z_\x{80}-\x{10FFFF}][A-Za-z0-9_\x{80}-\x{10FFFF}]*+$/u`.
fn is_member_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || !c.is_ascii())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || !c.is_ascii())
}

/// `isComparable($operand)` (RFC 9535, section 2.3.5).
fn is_comparable(operand: &str) -> bool {
    is_json_number(operand)
        || matches!(operand, "true" | "false" | "null")
        || preg_match(
            pcre!(r#"/^(?:'(?:[^'\\]|\\.)*+'|"(?:[^"\\]|\\.)*+"|[@$].*|[a-z][a-z\d_]*\(.*\))$/s"#),
            operand,
        )
}

/// `unwrapParentheses($expr)`.
fn unwrap_parentheses(expr: &str) -> Option<&str> {
    if !expr.starts_with('(') || !expr.ends_with(')') {
        return None;
    }

    let masked = mask_string_literals(expr);
    let bytes = masked.as_bytes();
    let mut depth: i64 = 0;

    for (i, &char) in bytes.iter().enumerate() {
        if char == b'(' {
            depth += 1;
        } else if char == b')' {
            depth -= 1;
            if depth == 0 && i + 1 < bytes.len() {
                return None;
            }
        }
    }

    Some(trim(&expr[1..expr.len() - 1]))
}

/// `isValidMixedBracketExpression($expr)`.
fn is_valid_mixed_bracket_expression(expr: &str) -> Result<bool> {
    let parts = parse_comma_separated_values(expr);
    let mut has_filter = false;
    let mut valid_mixed = true;

    for part in &parts {
        let part = trim(part);
        if part.is_empty() {
            return Err(Error::json_crawler(
                expr,
                "Expression cannot have empty selectors",
            ));
        }

        if part.starts_with('?') {
            has_filter = true;
        } else if !preg_match(
            pcre!(r#"/^(\*|-?\d+|-?\d*\s*:\s*-?\d*(?:\s*:\s*-?\d*)?|['"].*['"])$/"#),
            part,
        ) {
            // is it a valid non-filter selector (index, wildcard, slice)?
            valid_mixed = false;
            break;
        }
    }

    Ok(has_filter && valid_mixed && 1 < parts.len())
}

/// `evaluateName($name, $value)`.
fn evaluate_name(name: &str, value: &Value) -> Vec<Value> {
    let Some(children) = container_values(value) else {
        return Vec::new();
    };

    if name == "*" {
        return children;
    }

    get_value_if_key_exists(value, name)
}

/// `getValueIfKeyExists($value, $key)`.
fn get_value_if_key_exists(value: &Value, key: &str) -> Vec<Value> {
    let key = Key::from(key);
    match value {
        Value::Object(object) if is_std_class_object(object) => {
            object.properties().get(&key).cloned().into_iter().collect()
        }
        Value::Array(array) => array.get(&key).cloned().into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The slice `[start:end:step]` of a list, the parts validated.
fn slice(list: &PhpArray, start_str: &str, end_str: &str, step_str: &str) -> Vec<Value> {
    let length = to_i64(list.len());
    let start = (!start_str.is_empty()).then(|| php_int(start_str));
    let end = (!end_str.is_empty()).then(|| php_int(end_str));
    let step = if step_str.is_empty() {
        1
    } else {
        php_int(step_str)
    };

    if step == 0 {
        return Vec::new();
    }

    let start = match start {
        None if step > 0 => 0,
        None => length - 1,
        Some(mut start) => {
            if start < 0 {
                start += length;
            }

            if 0 < step && start >= length {
                return Vec::new();
            }

            start.min(length - 1).max(if 0 < step { 0 } else { -1 })
        }
    };

    let end = match end {
        None if step > 0 => length,
        None => -1,
        Some(mut end) => {
            if end < 0 {
                end += length;
            }
            if step > 0 {
                end.min(length).max(0)
            } else {
                end.min(length - 1).max(-1)
            }
        }
    };

    let mut result = Vec::new();
    let mut i = start;
    while if step > 0 { i < end } else { i > end } {
        if let Some(value) = list.get(&Key::Int(i)) {
            result.push(value.clone());
        }
        i += step;
    }

    result
}

/// `compareLessThan($left, $right)`.
fn compare_less_than(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Int(l), Value::Int(r)) => l < r,
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            php2rs_compatibility_tools::value::ops::to_float(left)
                < php2rs_compatibility_tools::value::ops::to_float(right)
        }
        (Value::String(l), Value::String(r)) => l.as_bytes() < r.as_bytes(),
        _ => false,
    }
}

/// `countNestedValues($container)`: counts the values in a decoded
/// container and in its descendants, like `count()` does with
/// `COUNT_RECURSIVE`.
fn count_nested_values(container: &Value) -> i64 {
    container_values(container).map_or(0, |values| {
        values
            .iter()
            .map(|value| {
                if is_array_or_object(value) {
                    1 + count_nested_values(value)
                } else {
                    1
                }
            })
            .sum()
    })
}

/// `isArrayOrObject($value)`.
fn is_array_or_object(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(object) => is_std_class_object(object),
        _ => false,
    }
}

fn is_std_class(value: &Value) -> bool {
    matches!(value, Value::Object(object) if is_std_class_object(object))
}

fn is_std_class_object(object: &Object) -> bool {
    object.downcast_ref::<StdClass>().is_some()
}

/// `spl_object_id($object)`.
fn object_id(object: &Object) -> usize {
    Arc::as_ptr(object).cast::<()>() as usize
}

/// `array_values((array) $value)` of an array or a `stdClass`, `None` for
/// another value.
fn container_values(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::Array(array) => Some(array.values().cloned().collect()),
        Value::Object(object) if is_std_class_object(object) => {
            Some(object.properties().values().cloned().collect())
        }
        _ => None,
    }
}

/// `(int) $s` of a string of digits, saturated as PHP does.
fn php_int(s: &str) -> i64 {
    s.parse().unwrap_or_else(|_| {
        if s.starts_with('-') {
            i64::MIN
        } else if s.bytes().any(|b| b.is_ascii_digit()) {
            i64::MAX
        } else {
            0
        }
    })
}

/// `mb_strlen($s)`.
fn mb_strlen(s: &PhpString) -> i64 {
    to_i64(std::str::from_utf8(s.as_bytes()).map_or(s.as_bytes().len(), |s| s.chars().count()))
}

/// PHP's `==` on floats.
fn float_eq(left: f64, right: f64) -> bool {
    left == right
}

/// An int compared with a float, as PHP converts it.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP compares an int and a float as floats"
)]
const fn int_to_float(i: i64) -> f64 {
    i as f64
}

fn quote_of(quote: &str) -> char {
    if quote == "'" { '\'' } else { '"' }
}

fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

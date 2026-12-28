//! Replays the crawls recorded from upstream's `JsonCrawlerTest` and
//! `CustomFunctionTest`, and the `tokenize()` calls of `JsonPathTokenizerTest` (`tests/data/crawls.json`, made by
//! `oracle/recorders/json_path_crawler.php`): each crawler the PHP test
//! made is made again with the same input, and each `find()` must return
//! what PHP returned, or throw the same exception with the same message.
//!
//! Upstream: none

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::hash_context::HashContext;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_json_path::tokenizer::JsonPathTokenizer;
use php2rs_rustfony_json_path::{
    FunctionMetadata, FunctionReturnType, FunctionsLocator, FunctionsProvider, JsonCrawler,
    JsonCrawlerInterface, JsonPath, JsonPathFunction,
};
use symfony_json_streamer::stream::Stream;

static CRAWLS: LazyLock<Value> = LazyLock::new(|| {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/crawls.json");
    let json = std::fs::read(&path).expect("tests/data/crawls.json is readable");
    php2rs_compatibility_tools::value::json::decode_assoc(&json, 100_000, false)
        .expect("tests/data/crawls.json is JSON")
});

/// Where a replay gets what upstream's test gave the crawler beyond the
/// recorded data.
#[derive(Default)]
pub struct Context {
    /// The custom functions, by name.
    pub functions: HashMap<String, JsonPathFunction>,
    /// The inputs and queries too long to be recorded, matched by MD5.
    pub large_strings: Vec<String>,
    /// The datasets that cannot be replayed, by name.
    pub skipped_datasets: Vec<&'static str>,
}

fn get<'a>(array: &'a Value, key: &str) -> &'a Value {
    match array {
        Value::Array(array) => array.get(&Key::from(key)).unwrap_or(&Value::Null),
        _ => &Value::Null,
    }
}

fn as_array(value: &Value) -> PhpArray {
    match value {
        Value::Array(array) => array.clone(),
        _ => PhpArray::new(),
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        _ => String::new(),
    }
}

pub fn md5(bytes: &[u8]) -> String {
    let context = HashContext::init("md5").expect("md5 is ported");
    context.update(bytes).expect("a new context takes data");
    context.finalize().expect("a new context finalizes")
}

/// A recorded string, or the large string with the recorded MD5.
fn string(recorded: &Value, context: &Context) -> String {
    match recorded {
        Value::String(_) => text(recorded),
        Value::Array(_) => {
            let md5_of = text(get(recorded, "md5"));
            context
                .large_strings
                .iter()
                .find(|candidate| md5(candidate.as_bytes()) == md5_of)
                .unwrap_or_else(|| {
                    panic!(
                        "no large string of {} bytes with MD5 {md5_of}",
                        php2rs_compatibility_tools::value::ops::to_int(get(recorded, "length"))
                    )
                })
                .clone()
        }
        _ => panic!("not a recorded string: {recorded:?}"),
    }
}

/// The PHP value a recorded value stands for.
fn value(recorded: &Value, context: &Context) -> Value {
    match recorded {
        Value::Array(array) => {
            if let Some(list) = array.get(&Key::from("list")) {
                Value::Array(PhpArray::list(
                    as_array(list).values().map(|v| value(v, context)),
                ))
            } else if let Some(map) = array.get(&Key::from("map")) {
                let mut result = PhpArray::new();
                for pair in as_array(map).values() {
                    let key = match get(pair, "0") {
                        Value::Int(i) => Key::Int(*i),
                        other => Key::Str(text(other).into()),
                    };
                    result.insert(key, value(get(pair, "1"), context));
                }
                Value::Array(result)
            } else if let Some(float) = array.get(&Key::from("float")) {
                Value::Float(match text(float).as_str() {
                    "INF" => f64::INFINITY,
                    "-INF" => f64::NEG_INFINITY,
                    other => other.parse().expect("a recorded float"),
                })
            } else if let Some(string) = array.get(&Key::from("string")) {
                Value::from(self::string(string, context))
            } else {
                panic!("not a recorded value: {recorded:?}")
            }
        }
        other => other.clone(),
    }
}

/// The JSON upstream's recorder hashes a large result with.
fn json_of(result: &[Value]) -> String {
    use php2rs_compatibility_tools::value::json::{
        JSON_PRESERVE_ZERO_FRACTION, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, encode,
    };
    encode(
        &Value::Array(PhpArray::list(result.iter().cloned())),
        JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
        100_000,
    )
    .ok()
    .and_then(|encoded| encoded.json)
    .expect("a result encodes as JSON")
}

fn metadata(recorded: &Value) -> HashMap<String, FunctionMetadata> {
    let mut metadata = HashMap::new();
    for (name, entry) in as_array(recorded).iter() {
        let arity = match get(entry, "arity") {
            Value::Int(i) => usize::try_from(*i).ok(),
            _ => None,
        };
        let return_type = match text(get(entry, "return_type")).as_str() {
            "Value" => Some(FunctionReturnType::Value),
            "Logical" => Some(FunctionReturnType::Logical),
            "Nodes" => Some(FunctionReturnType::Nodes),
            _ => None,
        };
        let name = match name {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        };
        metadata.insert(name, FunctionMetadata { arity, return_type });
    }
    metadata
}

/// Replays every dataset of `class::method`.
#[expect(clippy::too_many_lines, reason = "one loop over the recorded calls")]
pub fn replay(class: &str, method: &str, context: &Context) {
    let tests: Vec<Value> = as_array(&CRAWLS)
        .values()
        .filter(|test| text(get(test, "class")) == class && text(get(test, "method")) == method)
        .cloned()
        .collect();
    assert!(!tests.is_empty(), "{class}::{method} is recorded");

    for test in &tests {
        let dataset = text(get(test, "dataset"));
        if context.skipped_datasets.contains(&dataset.as_str()) {
            continue;
        }
        let mut crawlers: HashMap<i64, JsonCrawler> = HashMap::new();
        let mut finds = 0;

        for crawl in as_array(get(test, "crawls")).values() {
            if let Value::Int(id) = get(crawl, "new") {
                let raw = get(crawl, "raw");
                let functions: Option<Arc<dyn FunctionsProvider>> = match get(crawl, "functions") {
                    Value::Array(names) => Some(Arc::new(FunctionsLocator::new(
                        names.values().map(|name| {
                            let name = text(name);
                            let function = context
                                .functions
                                .get(&name)
                                .unwrap_or_else(|| panic!("{method}: no function {name}"))
                                .clone();
                            (name, function)
                        }),
                    ))),
                    _ => None,
                };
                let metadata = metadata(get(crawl, "metadata"));
                let crawler = match get(raw, "stream") {
                    Value::Null => {
                        JsonCrawler::with_functions(string(raw, context), functions, metadata)
                    }
                    stream => JsonCrawler::with_functions(
                        Stream::from_bytes(string(stream, context).into_bytes()),
                        functions,
                        metadata,
                    ),
                };
                crawlers.insert(*id, crawler);
                continue;
            }

            if !matches!(get(crawl, "tokenize"), Value::Null) {
                finds += 1;
                replay_tokenize(
                    crawl,
                    context,
                    &format!("{class}::{method} {dataset:?} tokenize #{finds}"),
                );
                continue;
            }

            let Value::Int(id) = get(crawl, "find") else {
                panic!("{method} {dataset}: not a crawl: {crawl:?}");
            };
            let query = string(get(crawl, "query"), context);
            let crawler = crawlers.get_mut(id).expect("the crawler is made first");
            let actual = crawler.find(query.as_str());
            finds += 1;
            let at = format!(
                "{class}::{method} {dataset:?} find #{finds} ({})",
                short(&query)
            );

            match get(crawl, "error") {
                Value::Null => {
                    let actual = actual.unwrap_or_else(|error| panic!("{at}: {error}"));
                    let expected = get(crawl, "result");
                    if let Value::Int(count) = get(expected, "count") {
                        assert_eq!(
                            usize::try_from(*count).ok(),
                            Some(actual.len()),
                            "{at}: count"
                        );
                        assert_eq!(
                            md5(json_of(&actual).as_bytes()),
                            text(get(expected, "md5")),
                            "{at}: md5 of the JSON"
                        );
                    } else {
                        let expected = value(expected, context);
                        assert!(
                            expected == Value::Array(PhpArray::list(actual.iter().cloned())),
                            "{at}:\n expected {expected:?}\n actual {actual:?}"
                        );
                    }
                }
                error => {
                    let actual = match actual {
                        Ok(result) => panic!(
                            "{at}: expected {}, got {result:?}",
                            text(get(error, "message"))
                        ),
                        Err(actual) => actual,
                    };
                    assert_eq!(
                        actual.class().name(),
                        text(get(error, "class")),
                        "{at}: class"
                    );
                    match get(error, "message") {
                        Value::String(_) => assert_eq!(
                            actual.message(),
                            text(get(error, "message")),
                            "{at}: message"
                        ),
                        large => assert_eq!(
                            md5(actual.message().as_bytes()),
                            text(get(large, "md5")),
                            "{at}: MD5 of the message"
                        ),
                    }
                }
            }
        }
    }
}

/// Checks a recorded `JsonPathTokenizer::tokenize()` call.
fn replay_tokenize(call: &Value, context: &Context, at: &str) {
    let path = string(get(call, "tokenize"), context);
    let at = format!("{at} ({})", short(&path));
    let actual = JsonPathTokenizer::tokenize(&JsonPath::new(path.as_str()));

    match get(call, "error") {
        Value::Null => {
            let tokens = actual.unwrap_or_else(|error| panic!("{at}: {error}"));
            let expected: Vec<(String, String)> = as_array(get(call, "tokens"))
                .values()
                .map(|token| (text(get(token, "0")), string(get(token, "1"), context)))
                .collect();
            let actual: Vec<(String, String)> = tokens
                .into_iter()
                .map(|token| (format!("{:?}", token.r#type), token.value))
                .collect();
            assert_eq!(expected, actual, "{at}");
        }
        error => {
            let actual = match actual {
                Ok(tokens) => panic!(
                    "{at}: expected {}, got {tokens:?}",
                    text(get(error, "message"))
                ),
                Err(actual) => actual,
            };
            assert_eq!(
                actual.class().name(),
                text(get(error, "class")),
                "{at}: class"
            );
            match get(error, "message") {
                Value::String(_) => assert_eq!(
                    actual.message(),
                    text(get(error, "message")),
                    "{at}: message"
                ),
                large => assert_eq!(
                    md5(actual.message().as_bytes()),
                    text(get(large, "md5")),
                    "{at}: MD5 of the message"
                ),
            }
        }
    }
}

fn short(query: &str) -> String {
    if query.len() <= 120 {
        return query.to_owned();
    }
    let mut end = 120;
    while !query.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}... ({} bytes)", &query[..end], query.len())
}

/// The functions of a test, by name.
pub fn functions<const N: usize>(
    functions: [(&str, JsonPathFunction); N],
) -> HashMap<String, JsonPathFunction> {
    functions
        .into_iter()
        .map(|(name, function)| (name.to_owned(), function))
        .collect()
}

fn function(
    f: impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
) -> JsonPathFunction {
    Arc::new(f)
}

fn arg(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or_default()
}

fn php_string(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()),
        _ => false,
    }
}

/// `static fn (mixed $value): ?string => \is_string($value) ? strtoupper($value) : null`.
pub fn upper() -> JsonPathFunction {
    function(|arguments| {
        Ok(match arg(arguments, 0) {
            Value::String(s) => Value::String(s.as_bytes().to_ascii_uppercase().into()),
            _ => Value::Null,
        })
    })
}

/// `static fn (mixed $first, mixed $second): string => \sprintf('%s%s', $first, $second)`.
pub fn concat() -> JsonPathFunction {
    function(|arguments| {
        Ok(Value::from(format!(
            "{}{}",
            php_string(&arg(arguments, 0)),
            php_string(&arg(arguments, 1))
        )))
    })
}

/// `static fn (mixed $value): bool => is_numeric($value) && $value > 0`.
pub fn is_positive() -> JsonPathFunction {
    function(|arguments| {
        let value = arg(arguments, 0);
        Ok(Value::Bool(
            is_numeric(&value) && php2rs_compatibility_tools::value::ops::to_float(&value) > 0.0,
        ))
    })
}

/// `static fn (mixed $value): int|float => is_numeric($value) ? $value * 2 : 0`.
pub fn double() -> JsonPathFunction {
    function(|arguments| {
        let value = arg(arguments, 0);
        if !is_numeric(&value) {
            return Ok(Value::Int(0));
        }
        php2rs_compatibility_tools::value::ops::mul(&value, &Value::Int(2))
            .map_err(|thrown| format!("{thrown:?}"))
    })
}

/// `static fn (mixed $prefix, mixed $value, mixed $suffix): string => $prefix.$value.$suffix`.
pub fn surround() -> JsonPathFunction {
    function(|arguments| {
        Ok(Value::from(format!(
            "{}{}{}",
            php_string(&arg(arguments, 0)),
            php_string(&arg(arguments, 1)),
            php_string(&arg(arguments, 2))
        )))
    })
}

/// A function throwing `new \RuntimeException('Something went wrong inside the function')`.
pub fn failing() -> JsonPathFunction {
    function(|_| Err("Something went wrong inside the function".to_owned()))
}

/// `static fn (mixed $value): int => 9999`.
pub fn length() -> JsonPathFunction {
    function(|_| Ok(Value::Int(9999)))
}

/// `static fn (mixed $value): bool => null !== $value`.
pub fn exists() -> JsonPathFunction {
    function(|arguments| Ok(Value::Bool(!matches!(arg(arguments, 0), Value::Null))))
}

/// `static fn (mixed $value): string => (string) $value`.
pub fn stringify() -> JsonPathFunction {
    function(|arguments| Ok(Value::from(php_string(&arg(arguments, 0)))))
}

/// `static fn (mixed $value): array => [$value]`.
pub fn nodes_of_value() -> JsonPathFunction {
    function(|arguments| Ok(Value::Array(PhpArray::list([arg(arguments, 0)]))))
}

/// `static fn (mixed $value): array => null === $value ? [] : [$value]`.
pub fn nodes_of_non_null() -> JsonPathFunction {
    function(|arguments| {
        Ok(Value::Array(match arg(arguments, 0) {
            Value::Null => PhpArray::new(),
            value => PhpArray::list([value]),
        }))
    })
}

/// `json_encode()` of a list whose items are already JSON.
pub fn json_list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(","))
}

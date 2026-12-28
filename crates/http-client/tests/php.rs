//! PHP values for the tests: arrays written as Rust literals.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// A PHP string.
pub fn s(text: impl AsRef<[u8]>) -> Value {
    Value::String(PhpString::from(text.as_ref()))
}

/// An array with these keys and values, in order.
pub fn assoc<K: Into<Key>, const N: usize>(entries: [(K, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in entries {
        array.insert(k, v);
    }
    array
}

/// A list.
pub fn list<const N: usize>(values: [Value; N]) -> PhpArray {
    PhpArray::list(values)
}

/// The strings of a list, as text.
pub fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Array(array) => array
            .values()
            .map(|v| v.as_string().map_or_else(String::new, ToString::to_string))
            .collect(),
        other => panic!("not an array: {}", other.debug_type()),
    }
}

/// `$array[$name]`.
pub fn at<'a>(array: &'a PhpArray, name: &str) -> &'a Value {
    array
        .get(&Key::from(name))
        .unwrap_or_else(|| panic!("no key {name}"))
}

/// `__DIR__.'/'.$name` in the upstream Tests directory, or `None` (with a
/// note on stderr) when `upstream/` is not fetched.
pub fn upstream_fixture(name: &str) -> Option<String> {
    let path = format!(
        "{}/../../upstream/symfony/http-client/Tests/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::path::Path::new(&path).exists() {
        Some(path)
    } else {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

/// `$h = fopen('php://temp', 'r+'); fwrite($h, $data); fseek($h, $offset);`
pub fn php_temp(
    data: impl AsRef<[u8]>,
    offset: i64,
) -> php2rs_compatibility_tools::value::stream::Resource {
    let h = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"r+")
        .unwrap()
        .unwrap();
    php2rs_compatibility_tools::value::stream::fwrite(&h, data.as_ref()).unwrap();
    php2rs_compatibility_tools::value::stream::fseek(&h, offset, 0).unwrap();
    h
}

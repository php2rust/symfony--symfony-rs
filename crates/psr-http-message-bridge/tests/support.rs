//! Helpers of the tests: temporary files and PHP arrays.
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, process};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// `tempnam(sys_get_temp_dir(), $prefix)` with `$content`, deleted on
/// drop.
pub struct TempFile(pub PathBuf);

impl TempFile {
    pub fn new(prefix: &str, content: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = env::temp_dir().join(format!(
            "{prefix}{}-{}",
            process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&path, content).unwrap();
        Self(path)
    }

    pub fn path(&self) -> Vec<u8> {
        self.0.to_string_lossy().into_owned().into_bytes()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// A PHP array of string pairs.
pub fn strings(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    array
}

/// A PHP array of pairs.
pub fn array(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}

/// `$array[$key]`.
pub fn at<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

/// `$value[$key]` of a nested array.
pub fn nested<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    match value {
        Some(Value::Array(array)) => at(array, key),
        _ => None,
    }
}

/// A string value, as `$bag->get()` returns it.
#[expect(
    clippy::unnecessary_wraps,
    reason = "compared with the optional values of the bags"
)]
pub fn text(s: &str) -> Option<Value> {
    Some(Value::String(PhpString::from(s)))
}

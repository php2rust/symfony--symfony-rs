//! `Twig\Source` as a PHP object, which a loader written as a PHP class
//! makes and gets.
//!
//! Upstream: twig/twig src/Source.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::Source;

/// `Source::class`.
pub const CLASS: &str = "Twig\\Source";

/// A `Source` object.
#[derive(Debug)]
pub struct SourceObject {
    code: PhpString,
    name: PhpString,
    path: PhpString,
}

impl SourceObject {
    /// `new Source($code, $name, $path)`.
    #[must_use]
    pub fn construct(arguments: &[Value]) -> Value {
        let text = |index: usize| {
            arguments
                .get(index)
                .and_then(Value::to_php_string)
                .unwrap_or_default()
        };
        Value::new_object(Self {
            code: text(0),
            name: text(1),
            path: text(2),
        })
    }

    /// The object of `source`.
    #[must_use]
    pub fn value(source: &Source) -> Value {
        Value::new_object(Self {
            code: PhpString::from(source.code()),
            name: PhpString::from(source.name()),
            path: PhpString::from(source.path()),
        })
    }

    /// The source that `value` holds.
    #[must_use]
    pub fn source(value: &Value) -> Option<Source> {
        let object = value.as_object()?;
        let read = |method: &str| object.call_method(method, &[])?.ok()?.to_php_string();
        Some(Source::with_path(
            read("getCode")?.as_bytes().to_vec(),
            read("getName")?.to_string_lossy().into_owned(),
            read("getPath")?.as_bytes().to_vec(),
        ))
    }
}

impl PhpObject for SourceObject {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getCode", "getName", "getPath"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        let text = match name.to_ascii_lowercase().as_str() {
            "getcode" => &self.code,
            "getname" => &self.name,
            "getpath" => &self.path,
            _ => return None,
        };
        Some(Ok(text.clone().into()))
    }
}

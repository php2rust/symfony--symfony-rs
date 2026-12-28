//! Port of EnvConfigurator.php: `env('NAME')` and its processors,
//! `%env(processor:NAME)%` once cast to a string.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/EnvConfigurator.php

use std::fmt;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::object::object_value;

/// `EnvConfigurator extends ParamConfigurator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvConfigurator {
    stack: Vec<String>,
}

macro_rules! processors {
    ($($(#[$doc:meta])* $method:ident => $name:literal,)*) => {
        $(
            $(#[$doc])*
            #[must_use]
            pub fn $method(mut self) -> Self {
                self.stack.insert(0, $name.to_string());
                self
            }
        )*
    };
}

impl EnvConfigurator {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\EnvConfigurator";

    /// `new EnvConfigurator($name)`: the stack is `explode(':', $name)`.
    pub fn new(name: &str) -> Self {
        Self {
            stack: name.split(':').map(str::to_string).collect(),
        }
    }

    /// `__call($name, $arguments)`: a processor by its method name,
    /// `myProcessor` as `my_processor`.
    #[must_use]
    pub fn call(self, name: &str, arguments: &[&str]) -> Self {
        self.custom(&snake_case(name), arguments)
    }

    /// `custom($processor, ...$args)`.
    #[must_use]
    pub fn custom(mut self, processor: &str, args: &[&str]) -> Self {
        let mut head = vec![processor.to_string()];
        head.extend(args.iter().map(|a| (*a).to_string()));
        head.append(&mut self.stack);
        self.stack = head;
        self
    }

    processors! {
        /// `base64()`.
        base64 => "base64",
        /// `bool()`.
        bool => "bool",
        /// `const()`.
        r#const => "const",
        /// `csv()`.
        csv => "csv",
        /// `file()`.
        file => "file",
        /// `float()`.
        float => "float",
        /// `int()`.
        int => "int",
        /// `json()`.
        json => "json",
        /// `url()`.
        url => "url",
        /// `queryString()`.
        query_string => "query_string",
        /// `resolve()`.
        resolve => "resolve",
        /// `string()`.
        string => "string",
        /// `trim()`.
        trim => "trim",
        /// `require()`.
        require => "require",
    }

    /// `not()`.
    #[must_use]
    #[expect(clippy::should_implement_trait, reason = "upstream's method name")]
    pub fn not(mut self) -> Self {
        self.stack.insert(0, "not".to_string());
        self
    }

    /// `key($key)`.
    #[must_use]
    pub fn key(self, key: &str) -> Self {
        self.custom("key", &[key])
    }

    /// `default($fallbackParam)`.
    #[must_use]
    pub fn default(self, fallback_param: &str) -> Self {
        self.custom("default", &[fallback_param])
    }

    /// `enum($backedEnumClassName)`.
    #[must_use]
    pub fn r#enum(self, backed_enum_class_name: &str) -> Self {
        self.custom("enum", &[backed_enum_class_name])
    }
}

/// `__toString()`: `%env(...)%`.
impl fmt::Display for EnvConfigurator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "%env({})%", self.stack.join(":"))
    }
}

/// `strtolower(preg_replace(['/([A-Z]+)([A-Z][a-z])/',
/// '/([a-z\d])([A-Z])/'], '\1_\2', $name))`.
fn snake_case(name: &str) -> String {
    let b = name.as_bytes();
    // /([A-Z]+)([A-Z][a-z])/: an underscore before an upper-case letter
    // that ends a run of upper-case letters and starts a word.
    let mut first = Vec::with_capacity(b.len() + 4);
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_uppercase() {
            let start = i;
            while i < b.len() && b[i].is_ascii_uppercase() {
                i += 1;
            }
            // The run is b[start..i]; greedy `[A-Z]+` backs off one
            // letter when a lower-case one follows.
            if i - start >= 2 && i < b.len() && b[i].is_ascii_lowercase() {
                first.extend_from_slice(&b[start..i - 1]);
                first.push(b'_');
                first.push(b[i - 1]);
            } else {
                first.extend_from_slice(&b[start..i]);
            }
        } else {
            first.push(b[i]);
            i += 1;
        }
    }
    // /([a-z\d])([A-Z])/
    let mut out = Vec::with_capacity(first.len() + 4);
    for (i, &c) in first.iter().enumerate() {
        if i > 0
            && c.is_ascii_uppercase()
            && (first[i - 1].is_ascii_lowercase() || first[i - 1].is_ascii_digit())
        {
            out.push(b'_');
        }
        out.push(c.to_ascii_lowercase());
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl PhpObject for EnvConfigurator {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "stack",
            Value::Array(PhpArray::list(
                self.stack.iter().map(|s| Value::from(s.as_str())),
            )),
        );
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.to_string()))
    }

    fn instance_of(&self, class: &str) -> bool {
        class == super::parameters_configurator::PARAM_CONFIGURATOR
    }
}

impl From<EnvConfigurator> for Value {
    fn from(env: EnvConfigurator) -> Self {
        object_value(env)
    }
}

#[cfg(test)]
mod tests {
    use super::snake_case;

    #[test]
    fn snake_case_matches_the_regular_expressions() {
        assert_eq!(snake_case("myProcessor"), "my_processor");
        assert_eq!(snake_case("queryString"), "query_string");
        assert_eq!(snake_case("HTMLParser"), "html_parser");
        assert_eq!(snake_case("foo2Bar"), "foo2_bar");
        assert_eq!(snake_case("ABC"), "abc");
    }
}

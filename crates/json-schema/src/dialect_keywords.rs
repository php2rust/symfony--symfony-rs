//! Port of Symfony\Component\JsonSchema\DialectKeywords.php: writes the
//! keywords that do not depend on the dialect, on schemas that may allow
//! null with any null syntax.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema DialectKeywords.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use crate::array::{array, has, has_type, is_text, non_null, types, with};

/// `DialectKeywords`.
#[derive(Debug, Clone, Copy)]
pub struct DialectKeywords;

/// The keywords that apply to values of any type, null included.
const CONSTRAINTS: [&str; 10] = [
    "type",
    "enum",
    "const",
    "not",
    "allOf",
    "anyOf",
    "oneOf",
    "if",
    "$ref",
    "$dynamicRef",
];

/// `['enum' => []]`: a schema that no value matches.
fn nothing() -> PhpArray {
    php_array!["enum" => PhpArray::new()]
}

impl DialectKeywords {
    /// `enum($schema, $values)`: restricts a schema to the given values,
    /// null included when the schema allows it.
    pub fn enum_(schema: &PhpArray, mut values: Vec<Value>) -> PhpArray {
        if Self::allows_null(schema) && !values.iter().any(Value::is_null) {
            values.push(Value::Null);
        }
        with(schema, "enum", PhpArray::list(values))
    }

    /// `allowsNull($schema)`: whether a schema allows null, either because
    /// no keyword applies to null or with a type union, the nullable flag
    /// or an `anyOf` branch.
    pub fn allows_null(schema: &PhpArray) -> bool {
        !Self::constrains_null(schema)
            || matches!(non_null(schema, "nullable"), Some(Value::Bool(true)))
            || has_type(schema, "null")
            || array(schema, "anyOf").is_some_and(|branches| {
                branches.values().any(|branch| match branch {
                    Value::Bool(branch) => *branch,
                    Value::Array(branch) => Self::allows_null(branch),
                    _ => false,
                })
            })
    }

    /// `withoutNull($schema)`: restricts a schema so that it no longer
    /// allows null.
    pub fn without_null(schema: &PhpArray) -> PhpArray {
        let mut schema = schema.clone();
        schema.remove(&"nullable".into());

        if !Self::constrains_null(&schema) {
            return with(
                &schema,
                "not",
                php_array!["enum" => PhpArray::list([Value::Null])],
            );
        }

        if non_null(&schema, "type").is_some() {
            let mut kept = types(&schema);
            kept.retain(|ty| !is_text(ty, "null"));
            let ty = match kept.len() {
                0 => return nothing(),
                1 => kept.swap_remove(0),
                _ => Value::Array(PhpArray::list(kept)),
            };
            schema.insert("type", ty);
        }

        if let Some(values) = array(&schema, "enum") {
            let values = PhpArray::list(values.values().filter(|v| !v.is_null()).cloned());
            if values.is_empty() {
                return nothing();
            }
            schema.insert("enum", values.into());
        }

        if has(&schema, "const") && non_null(&schema, "const").is_none() {
            return nothing();
        }

        if let Some(any_of) = array(&schema, "anyOf") {
            let branches = PhpArray::list(any_of.values().filter_map(|branch| {
                let branch = match branch {
                    Value::Bool(true) => return Some(Self::without_null(&PhpArray::new()).into()),
                    Value::Array(branch) => Self::without_null(branch),
                    _ => return None,
                };
                let empty = array(&branch, "enum").is_some_and(PhpArray::is_empty);
                (!empty).then(|| branch.into())
            }));
            if branches.is_empty() {
                return nothing();
            }
            schema.insert("anyOf", branches.into());
        }

        schema
    }

    /// `constrainsNull($schema)`: whether a schema has a keyword that
    /// applies to values of any type. Other keywords are annotations or
    /// apply to some types only, so they accept null.
    fn constrains_null(schema: &PhpArray) -> bool {
        CONSTRAINTS.iter().any(|keyword| has(schema, keyword))
    }
}

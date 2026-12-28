//! Port of Symfony\Component\JsonSchema\Dialect.php and NullSyntax.php: the
//! keywords that differ between JSON Schema and the `OpenAPI` versions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema Dialect.php NullSyntax.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

/// `NullSyntax`: how a schema says that a value can be null.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullSyntax {
    Union,
    NullableFlag,
    Unsupported,
}

/// `Dialect`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the public properties of the PHP class"
)]
pub struct Dialect {
    pub ref_path: String,
    pub null_syntax: NullSyntax,
    pub supports_const: bool,
    pub supports_numeric_exclusive_bounds: bool,
    pub supports_examples: bool,
    pub supports_ref_siblings: bool,
    pub schema_uri: Option<String>,
}

impl Dialect {
    /// `new Dialect($refPath, $nullSyntax)`: a dialect that supports
    /// everything and has no schema URI. The other constructor arguments
    /// are the public fields.
    pub fn new(ref_path: &str, null_syntax: NullSyntax) -> Self {
        Self {
            ref_path: ref_path.to_owned(),
            null_syntax,
            supports_const: true,
            supports_numeric_exclusive_bounds: true,
            supports_examples: true,
            supports_ref_siblings: true,
            schema_uri: None,
        }
    }

    /// `jsonSchema202012()`.
    pub fn json_schema_202012() -> Self {
        Self {
            schema_uri: Some("https://json-schema.org/draft/2020-12/schema".to_owned()),
            ..Self::new("#/$defs/", NullSyntax::Union)
        }
    }

    /// `openApi31()`.
    pub fn open_api_31() -> Self {
        Self::new("#/components/schemas/", NullSyntax::Union)
    }

    /// `openApi30()`.
    pub fn open_api_30() -> Self {
        Self {
            supports_const: false,
            supports_numeric_exclusive_bounds: false,
            supports_examples: false,
            supports_ref_siblings: false,
            ..Self::new("#/components/schemas/", NullSyntax::NullableFlag)
        }
    }

    /// `const($value)`.
    pub fn const_(&self, value: Value) -> PhpArray {
        if self.supports_const {
            php_array!["const" => value]
        } else {
            php_array!["enum" => PhpArray::list([value])]
        }
    }

    /// `exclusiveMinimum($value)`.
    pub fn exclusive_minimum(&self, value: Value) -> PhpArray {
        if self.supports_numeric_exclusive_bounds {
            php_array!["exclusiveMinimum" => value]
        } else {
            php_array!["minimum" => value, "exclusiveMinimum" => true]
        }
    }

    /// `exclusiveMaximum($value)`.
    pub fn exclusive_maximum(&self, value: Value) -> PhpArray {
        if self.supports_numeric_exclusive_bounds {
            php_array!["exclusiveMaximum" => value]
        } else {
            php_array!["maximum" => value, "exclusiveMaximum" => true]
        }
    }

    /// `example($value)`.
    pub fn example(&self, value: Value) -> PhpArray {
        if self.supports_examples {
            php_array!["examples" => PhpArray::list([value])]
        } else {
            php_array!["example" => value]
        }
    }
}

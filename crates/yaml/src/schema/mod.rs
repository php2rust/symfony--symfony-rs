//! The `Symfony\Component\Yaml\Schema` namespace: the JSON Schema a YAML
//! document must validate against, and the validation.
//!
//! A location is bytes, as a PHP string: a decoded path is any bytes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/yaml Schema/SchemaResolverInterface.php Schema/SchemaValidatorInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};

pub mod embedded;
pub mod file_header_schema_resolver;
pub mod file_uri;
pub mod schema_validator;

pub use file_header_schema_resolver::FileHeaderSchemaResolver;
pub use schema_validator::SchemaValidator;

use crate::exception::SchemaError;

/// `SchemaResolverInterface::NONE`: turns the validation off for the
/// document, even when another resolver would find a schema.
pub const NONE: &str = "none";

/// Determines the JSON Schema a YAML document must validate against
/// (`SchemaResolverInterface`).
pub trait SchemaResolverInterface {
    /// `resolve($content, $file)`: the schema location, [`NONE`] when the
    /// document must not be validated, or `None` when no schema is found.
    ///
    /// As for editors, a location that starts with `file:`, `http://` or
    /// `https://` is a URI, which can have a fragment. Any other location
    /// is a path, even when it contains `#` or `://`.
    ///
    /// `file` is `None` when the content comes from STDIN.
    fn resolve(&self, content: &[u8], file: Option<&PhpString>) -> Option<PhpString>;
}

/// A validation error: `array{message: string, line: int}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub message: String,
    /// 1-based, 0 when it is not known.
    pub line: i64,
}

/// Validates data, typically parsed from a YAML document, against a JSON
/// Schema (`SchemaValidatorInterface`).
pub trait SchemaValidatorInterface {
    /// `isSupported()`: whether this validator can run, for example when
    /// the library it relies on is installed.
    fn is_supported(&self) -> bool;

    /// `validate($data, $schema, $content)`: the validation errors, empty
    /// when the data is valid.
    ///
    /// `data` is typically parsed with [`crate::Flags::PARSE_OBJECT_FOR_MAP`],
    /// so that empty mappings are objects; `schema` is a location as a
    /// [`SchemaResolverInterface`] gives it; the raw YAML `content` locates
    /// the errors in the document.
    ///
    /// # Errors
    ///
    /// `LogicException` when this validator cannot run, `RuntimeException`
    /// when the schema cannot be loaded or is not a valid JSON Schema.
    fn validate(
        &self,
        data: &Value,
        schema: &PhpString,
        content: Option<&[u8]>,
    ) -> Result<Vec<Violation>, SchemaError>;
}

impl<T: SchemaResolverInterface + ?Sized> SchemaResolverInterface for Arc<T> {
    fn resolve(&self, content: &[u8], file: Option<&PhpString>) -> Option<PhpString> {
        (**self).resolve(content, file)
    }
}

impl<T: SchemaValidatorInterface + ?Sized> SchemaValidatorInterface for Arc<T> {
    fn is_supported(&self) -> bool {
        (**self).is_supported()
    }

    fn validate(
        &self,
        data: &Value,
        schema: &PhpString,
        content: Option<&[u8]>,
    ) -> Result<Vec<Violation>, SchemaError> {
        (**self).validate(data, schema, content)
    }
}

/// `str_starts_with($schema, 'http://') || str_starts_with($schema, 'https://')`.
#[must_use]
pub(crate) fn is_remote(schema: &[u8]) -> bool {
    schema.starts_with(b"http://") || schema.starts_with(b"https://")
}

//! Port of Symfony\Component\HttpKernel\Attribute\MapQueryString.php,
//! MapRequestPayload.php and MapUploadedFile.php: the attributes that
//! `RequestPayloadValueResolver` maps a controller argument from.
//!
//! Each is a `ValueResolver` (its `resolver` and `disabled` properties);
//! `$metadata` is set by `RequestPayloadValueResolver::resolve()` on the
//! copy it returns. A value PHP declares as
//! `string|Expression|GroupSequence|\Closure|array|null` or as a
//! constraint stays a PHP [`Value`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/MapQueryString.php Attribute/MapRequestPayload.php Attribute/MapUploadedFile.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value, php_array};

use crate::argument_resolver::VALUE_RESOLVER_CLASS;
use crate::controller_metadata::ArgumentMetadata;

/// `RequestPayloadValueResolver::class`.
pub const REQUEST_PAYLOAD_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestPayloadValueResolver";

fn is_class(class: &str, own: &str) -> bool {
    let class = class.trim_start_matches('\\');
    class.eq_ignore_ascii_case(own) || class.eq_ignore_ascii_case(VALUE_RESOLVER_CLASS)
}

fn string_or_null(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::string)
}

/// `#[MapQueryString]`.
#[derive(Debug, Clone)]
pub struct MapQueryString {
    /// The serialization context to use when deserializing the query
    /// string.
    pub serialization_context: PhpArray,
    /// The validation groups to use when validating the query string
    /// mapping.
    pub validation_groups: Value,
    /// The class name of the resolver to use.
    pub resolver: String,
    /// The HTTP code to return if the validation fails.
    pub validation_failed_status_code: i64,
    /// The query key to map (all the query when `None`).
    pub key: Option<String>,
    /// Whether an empty query string is mapped.
    pub map_when_empty: bool,
    /// `$metadata`.
    pub metadata: Option<ArgumentMetadata>,
}

impl Default for MapQueryString {
    fn default() -> Self {
        Self {
            serialization_context: PhpArray::new(),
            validation_groups: Value::Null,
            resolver: REQUEST_PAYLOAD_VALUE_RESOLVER.to_owned(),
            validation_failed_status_code: 404,
            key: None,
            map_when_empty: false,
            metadata: None,
        }
    }
}

impl MapQueryString {
    /// `Symfony\Component\HttpKernel\Attribute\MapQueryString`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\MapQueryString";

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl PhpObject for MapQueryString {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        php_array! {
            "resolver" => Value::string(self.resolver.as_str()),
            "disabled" => Value::Bool(false),
            "serializationContext" => Value::Array(self.serialization_context.clone()),
            "validationGroups" => self.validation_groups.clone(),
            "validationFailedStatusCode" => Value::Int(self.validation_failed_status_code),
            "key" => string_or_null(self.key.as_deref()),
            "mapWhenEmpty" => Value::Bool(self.map_when_empty),
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        is_class(class, Self::CLASS)
    }
}

/// `#[MapRequestPayload]`.
#[derive(Debug, Clone)]
pub struct MapRequestPayload {
    /// The payload formats to accept (i.e. "json", "xml"); formats other
    /// than "form", "json" and "xml" are accepted only when listed here:
    /// `array<string>|string|null`.
    pub accept_format: Value,
    /// The serialization context to use when deserializing the payload.
    pub serialization_context: PhpArray,
    /// The validation groups to use when validating the payload.
    pub validation_groups: Value,
    /// The class name of the resolver to use.
    pub resolver: String,
    /// The HTTP code to return if the validation fails.
    pub validation_failed_status_code: i64,
    /// The element type for array deserialization.
    pub type_: Option<String>,
    /// Whether an empty payload is mapped.
    pub map_when_empty: bool,
    /// `$metadata`.
    pub metadata: Option<ArgumentMetadata>,
}

impl Default for MapRequestPayload {
    fn default() -> Self {
        Self {
            accept_format: Value::Null,
            serialization_context: PhpArray::new(),
            validation_groups: Value::Null,
            resolver: REQUEST_PAYLOAD_VALUE_RESOLVER.to_owned(),
            validation_failed_status_code: 422,
            type_: None,
            map_when_empty: false,
            metadata: None,
        }
    }
}

impl MapRequestPayload {
    /// `Symfony\Component\HttpKernel\Attribute\MapRequestPayload`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload";

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// `(array) $this->acceptFormat`: the formats, empty for `null`.
    pub fn accept_formats(&self) -> Vec<Value> {
        match &self.accept_format {
            Value::Null => Vec::new(),
            Value::Array(formats) => formats.values().cloned().collect(),
            other => vec![other.clone()],
        }
    }
}

impl PhpObject for MapRequestPayload {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        php_array! {
            "resolver" => Value::string(self.resolver.as_str()),
            "disabled" => Value::Bool(false),
            "acceptFormat" => self.accept_format.clone(),
            "serializationContext" => Value::Array(self.serialization_context.clone()),
            "validationGroups" => self.validation_groups.clone(),
            "validationFailedStatusCode" => Value::Int(self.validation_failed_status_code),
            "type" => string_or_null(self.type_.as_deref()),
            "mapWhenEmpty" => Value::Bool(self.map_when_empty),
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        is_class(class, Self::CLASS)
    }
}

/// `#[MapUploadedFile]`.
#[derive(Debug, Clone)]
pub struct MapUploadedFile {
    /// `Constraint|array<Constraint>|null`.
    pub constraints: Value,
    /// The name of the file field (the argument's name when `None`).
    pub name: Option<String>,
    /// The class name of the resolver to use.
    pub resolver: String,
    /// The HTTP code to return if the validation fails.
    pub validation_failed_status_code: i64,
    /// `$metadata`.
    pub metadata: Option<ArgumentMetadata>,
}

impl Default for MapUploadedFile {
    fn default() -> Self {
        Self {
            constraints: Value::Null,
            name: None,
            resolver: REQUEST_PAYLOAD_VALUE_RESOLVER.to_owned(),
            validation_failed_status_code: 422,
            metadata: None,
        }
    }
}

impl MapUploadedFile {
    /// `Symfony\Component\HttpKernel\Attribute\MapUploadedFile`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\MapUploadedFile";

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl PhpObject for MapUploadedFile {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        php_array! {
            "resolver" => Value::string(self.resolver.as_str()),
            "disabled" => Value::Bool(false),
            "constraints" => self.constraints.clone(),
            "name" => string_or_null(self.name.as_deref()),
            "validationFailedStatusCode" => Value::Int(self.validation_failed_status_code),
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        is_class(class, Self::CLASS)
    }
}

/// One of the three attributes.
#[derive(Debug, Clone)]
pub enum MapPayloadAttribute {
    QueryString(MapQueryString),
    RequestPayload(MapRequestPayload),
    UploadedFile(MapUploadedFile),
}

impl MapPayloadAttribute {
    /// The attribute an object is, if it is one of the three.
    pub fn of(value: &Value) -> Option<Self> {
        let Value::Object(object) = value else {
            return None;
        };
        if let Some(a) = object.downcast_ref::<MapQueryString>() {
            return Some(Self::QueryString(a.clone()));
        }
        if let Some(a) = object.downcast_ref::<MapRequestPayload>() {
            return Some(Self::RequestPayload(a.clone()));
        }
        object
            .downcast_ref::<MapUploadedFile>()
            .map(|a| Self::UploadedFile(a.clone()))
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        match self {
            Self::QueryString(a) => a.object(),
            Self::RequestPayload(a) => a.object(),
            Self::UploadedFile(a) => a.object(),
        }
    }

    /// `$attribute->metadata`.
    pub fn metadata(&self) -> Option<&ArgumentMetadata> {
        match self {
            Self::QueryString(a) => a.metadata.as_ref(),
            Self::RequestPayload(a) => a.metadata.as_ref(),
            Self::UploadedFile(a) => a.metadata.as_ref(),
        }
    }

    /// `$attribute->metadata = $metadata`.
    pub fn set_metadata(&mut self, metadata: ArgumentMetadata) {
        match self {
            Self::QueryString(a) => a.metadata = Some(metadata),
            Self::RequestPayload(a) => a.metadata = Some(metadata),
            Self::UploadedFile(a) => a.metadata = Some(metadata),
        }
    }

    /// `$attribute->validationFailedStatusCode`.
    pub fn validation_failed_status_code(&self) -> i64 {
        match self {
            Self::QueryString(a) => a.validation_failed_status_code,
            Self::RequestPayload(a) => a.validation_failed_status_code,
            Self::UploadedFile(a) => a.validation_failed_status_code,
        }
    }

    /// `$attribute->validationGroups ?? null` (`MapUploadedFile` has none).
    pub fn validation_groups(&self) -> Value {
        match self {
            Self::QueryString(a) => a.validation_groups.clone(),
            Self::RequestPayload(a) => a.validation_groups.clone(),
            Self::UploadedFile(_) => Value::Null,
        }
    }

    /// `$attribute->constraints ?? null` (only `MapUploadedFile` has them).
    pub fn constraints(&self) -> Value {
        match self {
            Self::UploadedFile(a) => a.constraints.clone(),
            _ => Value::Null,
        }
    }
}

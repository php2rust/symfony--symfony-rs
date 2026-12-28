//! Port of
//! Symfony\Component\JsonSchema\PropertySchemaEnricher\{PropertySchema,PropertySchemaEnricherInterface}.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema PropertySchemaEnricher/PropertySchema.php PropertySchemaEnricher/PropertySchemaEnricherInterface.php

pub mod attribute_property_schema_enricher;
#[cfg(feature = "validator")]
pub mod validator_property_schema_enricher;

pub use attribute_property_schema_enricher::AttributePropertySchemaEnricher;
use php2rs_compatibility_tools::value::PhpArray;
use symfony_type_info::Type;
#[cfg(feature = "validator")]
pub use validator_property_schema_enricher::ValidatorPropertySchemaEnricher;

use crate::{Configuration, Result, SchemaDocument};

/// `PropertySchema`: the schema of a property while it goes through the
/// enrichers. (PHP's `withSchema()` and `withRequired()` change a field of
/// the owned value here.)
#[derive(Debug, Clone, PartialEq)]
pub struct PropertySchema {
    pub class: String,
    pub property: String,
    pub ty: Option<Type>,
    pub schema: PhpArray,
    pub required: bool,
}

impl PropertySchema {
    /// `withSchema($schema)`.
    #[must_use]
    pub fn with_schema(self, schema: PhpArray) -> Self {
        Self { schema, ..self }
    }

    /// `withRequired($required)`.
    #[must_use]
    pub fn with_required(self, required: bool) -> Self {
        Self { required, ..self }
    }
}

/// `PropertySchemaEnricherInterface`: refines the schema of a property once
/// it is generated (descriptions, validation constraints, examples...).
///
/// Enrichers run in order on every property of a definition, each one
/// receiving the result of the previous one. The schema already holds the
/// type schema (or the provided one), the default value and
/// readOnly/writeOnly. It may be a reference or wrapped for null
/// (`{"anyOf": [..., {"type": "null"}]}`, `nullable`, or `allOf` around a
/// reference depending on the dialect), keywords that only make sense on
/// the value type must account for it.
///
/// [`PropertySchema::required`] starts as true for a public constructor
/// argument that has no default value and does not accept null (the
/// serializer cannot instantiate the class without it) and false otherwise;
/// enrichers can override it. A nullable property can still be required.
/// For the output direction, it starts as true for the properties that are
/// always initialized instead.
///
/// The configuration is the one of the class owning the property. Since a
/// definition is built once per name, an enricher depending on something
/// not encoded in the name sees the first occurrence only.
pub trait PropertySchemaEnricherInterface: Send + Sync {
    /// `enrich($property, $config, $document)`.
    ///
    /// # Errors
    ///
    /// What the enricher throws.
    fn enrich(
        &self,
        property: PropertySchema,
        config: &Configuration,
        document: &SchemaDocument,
    ) -> Result<PropertySchema>;
}

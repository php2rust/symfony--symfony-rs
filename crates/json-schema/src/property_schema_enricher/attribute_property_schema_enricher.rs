//! Port of
//! Symfony\Component\JsonSchema\PropertySchemaEnricher\AttributePropertySchemaEnricher.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema PropertySchemaEnricher/AttributePropertySchemaEnricher.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::class_table;

use crate::array::{spread, with};
use crate::attribute::JsonSchemaConstraint;
use crate::property_schema_enricher::{PropertySchema, PropertySchemaEnricherInterface};
use crate::{Configuration, Dialect, DialectKeywords, Result, SchemaDocument};

/// `AttributePropertySchemaEnricher`: sets the keywords of
/// `#[JsonSchemaConstraint]`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AttributePropertySchemaEnricher;

impl AttributePropertySchemaEnricher {
    /// `applyConstraint($constraint, $schema, $dialect)`.
    pub(crate) fn apply_constraint(
        constraint: &JsonSchemaConstraint,
        mut schema: PhpArray,
        dialect: &Dialect,
    ) -> PhpArray {
        for (keyword, value) in constraint.keywords() {
            let value = value.clone();
            schema = match (keyword, value) {
                ("enum", Value::Array(values)) => {
                    DialectKeywords::enum_(&schema, values.values().cloned().collect())
                }
                ("const", value) => spread(&schema, &dialect.const_(value)),
                ("exclusiveMinimum", value) => spread(&schema, &dialect.exclusive_minimum(value)),
                ("exclusiveMaximum", value) => spread(&schema, &dialect.exclusive_maximum(value)),
                ("example", value) => spread(&schema, &dialect.example(value)),
                (_, value) => with(&schema, keyword, value),
            };
        }

        schema
    }
}

impl PropertySchemaEnricherInterface for AttributePropertySchemaEnricher {
    fn enrich(
        &self,
        mut property: PropertySchema,
        config: &Configuration,
        _document: &SchemaDocument,
    ) -> Result<PropertySchema> {
        let Some(class) = class_table::get(&property.class) else {
            return Ok(property);
        };
        let Some(info) = class.info.get_property(&property.property) else {
            return Ok(property);
        };

        for constraint in JsonSchemaConstraint::of_property(info)? {
            property.schema = Self::apply_constraint(&constraint, property.schema, &config.dialect);
            if let Some(required) = constraint.required() {
                property.required = required;
            }
        }

        Ok(property)
    }
}

//! Port of
//! Symfony\Component\JsonSchema\PropertySchemaEnricher\ValidatorPropertySchemaEnricher.php:
//! translates the validator constraints of a property into JSON Schema
//! keywords.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema PropertySchemaEnricher/ValidatorPropertySchemaEnricher.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, ops, php_array};
use symfony_type_info::{Identifier, Type, TypeIdentifier};
use symfony_validator::constraint::{Constraint, ConstraintRef};
use symfony_validator::constraints::choice::Choice;
use symfony_validator::constraints::comparisons::{
    GreaterThan, GreaterThanOrEqual, LessThan, LessThanOrEqual,
};
use symfony_validator::constraints::compound::Compound;
use symfony_validator::constraints::count::Count;
use symfony_validator::constraints::date::Date;
use symfony_validator::constraints::date_time::DateTime;
use symfony_validator::constraints::divisible_by::DivisibleBy;
use symfony_validator::constraints::email::Email;
use symfony_validator::constraints::hostname::Hostname;
use symfony_validator::constraints::ip::Ip;
use symfony_validator::constraints::length::{CountUnit, Length};
use symfony_validator::constraints::not_blank::NotBlank;
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::constraints::range::Range;
use symfony_validator::constraints::regex::Regex;
use symfony_validator::constraints::sequentially::Sequentially;
use symfony_validator::constraints::time::Time;
use symfony_validator::constraints::ulid::Ulid;
use symfony_validator::constraints::unique::Unique;
use symfony_validator::constraints::url::Url;
use symfony_validator::constraints::uuid::Uuid;
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use symfony_validator::mapping::factory::MetadataFactoryInterface;

use crate::array::{contains, has, has_type, non_null, spread, with};
use crate::class_schema_resolver::native_class_schema_resolver::enum_value;
use crate::property_schema_enricher::{PropertySchema, PropertySchemaEnricherInterface};
use crate::{Configuration, Dialect, DialectKeywords, Result, SchemaDocument, ValidationGroup};

/// `ValidatorPropertySchemaEnricher`.
#[derive(Clone)]
pub struct ValidatorPropertySchemaEnricher {
    metadata_factory: Arc<dyn MetadataFactoryInterface>,
}

impl std::fmt::Debug for ValidatorPropertySchemaEnricher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValidatorPropertySchemaEnricher")
            .finish_non_exhaustive()
    }
}

impl ValidatorPropertySchemaEnricher {
    /// `new ValidatorPropertySchemaEnricher($metadataFactory)`.
    pub fn new(metadata_factory: Arc<dyn MetadataFactoryInterface>) -> Self {
        Self { metadata_factory }
    }
}

impl PropertySchemaEnricherInterface for ValidatorPropertySchemaEnricher {
    fn enrich(
        &self,
        property: PropertySchema,
        config: &Configuration,
        _document: &SchemaDocument,
    ) -> Result<PropertySchema> {
        let class = Value::from(property.class.as_str());
        if !self.metadata_factory.has_metadata_for(&class) {
            return Ok(property);
        }
        let metadata = self.metadata_factory.get_metadata_for(&class)?;
        let Some(metadata) = metadata.downcast_ref::<SharedClassMetadata>() else {
            return Ok(property);
        };

        let constraints = {
            let metadata = metadata.read();
            get_constraints(&metadata, &property.property, &groups(&metadata, config))
        };
        let rejects_null = constraints.iter().any(|constraint| {
            constraint
                .downcast_ref::<NotBlank>()
                .is_some_and(|constraint| !constraint.allow_null)
                || constraint.is_a(NotNull::CLASS)
        });
        let rejects_empty_string = constraints.iter().any(|constraint| {
            constraint
                .downcast_ref::<NotBlank>()
                .is_some_and(|constraint| constraint.normalizer.is_none())
                || constraint
                    .downcast_ref::<Length>()
                    .is_some_and(|constraint| {
                        constraint.min.is_some_and(|min| min > 0) && constraint.normalizer.is_none()
                    })
        });
        let base = if rejects_null {
            DialectKeywords::without_null(&property.schema)
        } else {
            property.schema.clone()
        };

        let mut schema = base.clone();
        for constraint in &constraints {
            let other = apply(
                constraint.as_ref(),
                &base,
                &config.dialect,
                property.ty.as_ref(),
                rejects_empty_string,
            );
            schema = intersect(schema, other);
        }

        let required = property.required || rejects_null;
        Ok(property.with_schema(schema).with_required(required))
    }
}

/// `getGroups($metadata, $config)`.
fn groups(metadata: &ClassMetadata, config: &Configuration) -> Vec<String> {
    if let Some(groups) = config.get_validation_group_names() {
        return groups;
    }
    match metadata.get_group_sequence() {
        Some(sequence) if metadata.has_group_sequence() => {
            crate::configuration::flatten_groups(&[ValidationGroup::from(sequence)])
        }
        _ => vec!["Default".to_owned()],
    }
}

/// `getConstraints($metadata, $property, $groups)`.
fn get_constraints(
    metadata: &ClassMetadata,
    property: &str,
    groups: &[String],
) -> Vec<ConstraintRef> {
    let mut constraints = Vec::new();

    for property_metadata in metadata.get_property_metadata(property) {
        for group in groups {
            for constraint in property_metadata.find_constraints(group) {
                collect_constraints(constraint, group, &mut constraints);
            }
        }
    }

    constraints
}

/// `collectConstraints($constraint, $group, $constraints)`.
fn collect_constraints(
    constraint: ConstraintRef,
    group: &str,
    constraints: &mut Vec<ConstraintRef>,
) {
    if constraint.is_a(Sequentially::CLASS) || constraint.is_a(Compound::CLASS) {
        for nested in constraint.nested_constraints() {
            let in_group = nested
                .base()
                .explicit_groups()
                .is_none_or(|groups| groups.iter().any(|g| g == group));
            if in_group {
                collect_constraints(nested, group, constraints);
            }
        }

        return;
    }

    if !constraints
        .iter()
        .any(|known| Arc::ptr_eq(known, &constraint))
    {
        constraints.push(constraint);
    }
}

/// The keywords for the values and their count, which differ between
/// objects and arrays.
struct CountKeywords {
    values: &'static str,
    min: &'static str,
    max: &'static str,
}

impl CountKeywords {
    fn of(schema: &PhpArray) -> Self {
        if has_type(schema, "object") {
            Self {
                values: "additionalProperties",
                min: "minProperties",
                max: "maxProperties",
            }
        } else {
            Self {
                values: "items",
                min: "minItems",
                max: "maxItems",
            }
        }
    }
}

/// `[...$schema, ...array_filter([$min => ..., $max => ...], isSet(...))]`.
fn with_bounds(
    schema: &PhpArray,
    (min_keyword, min): (&str, Option<i64>),
    (max_keyword, max): (&str, Option<i64>),
) -> PhpArray {
    let mut schema = spread(schema, &PhpArray::new());
    if let Some(min) = min {
        schema.insert(min_keyword, min.into());
    }
    if let Some(max) = max {
        schema.insert(max_keyword, max.into());
    }
    schema
}

/// `apply($constraint, $schema, $dialect, $type)`.
fn apply(
    constraint: &dyn Constraint,
    schema: &PhpArray,
    dialect: &Dialect,
    ty: Option<&Type>,
    rejects_empty_string: bool,
) -> PhpArray {
    if has_normalizer(constraint) {
        return schema.clone();
    }
    if let Some(schema) = apply_comparison(constraint, schema, dialect) {
        return schema;
    }

    let keywords = CountKeywords::of(schema);
    if let Some(constraint) = constraint.downcast_ref::<NotBlank>() {
        return apply_not_blank(constraint, schema, dialect, ty, &keywords);
    }
    if let Some(constraint) = constraint.downcast_ref::<Length>() {
        return if constraint.count_unit == CountUnit::Codepoints
            && constraint.charset.eq_ignore_ascii_case("UTF-8")
        {
            with_bounds(
                schema,
                ("minLength", constraint.min),
                ("maxLength", constraint.max),
            )
        } else {
            schema.clone()
        };
    }
    if let Some(constraint) = constraint.downcast_ref::<Count>() {
        return with_bounds(
            schema,
            (keywords.min, constraint.min),
            (keywords.max, constraint.max),
        );
    }
    if let Some(constraint) = constraint.downcast_ref::<Range>() {
        let mut schema = spread(schema, &PhpArray::new());
        for (keyword, bound) in [("minimum", &constraint.min), ("maximum", &constraint.max)] {
            if is_number(bound) {
                schema.insert(keyword, bound.clone());
            }
        }
        return schema;
    }
    if let Some(constraint) = constraint.downcast_ref::<Regex>() {
        return match constraint.get_html_pattern().filter(|_| constraint.r#match) {
            Some(pattern) => with(schema, "pattern", format!("^({pattern})?$")),
            None => schema.clone(),
        };
    }
    if let Some(constraint) = constraint.downcast_ref::<Choice>() {
        return apply_choice(constraint, schema, &keywords);
    }
    if constraint.is_a(Unique::CLASS) {
        return with(schema, "uniqueItems", true);
    }
    if let Some(constraint) = constraint.downcast_ref::<Time>() {
        let pattern = if constraint.with_seconds {
            r"^(\d{2}:\d{2}:\d{2})?$"
        } else {
            r"^(\d{2}:\d{2})?$"
        };
        return with(schema, "pattern", pattern);
    }

    format_of(constraint).map_or_else(
        || schema.clone(),
        |name| format(schema, name, dialect, rejects_empty_string),
    )
}

/// `format($schema, $format, $dialect, $rejectsEmptyString)`: adds a
/// format, which the validators only check on non-empty strings.
fn format(
    schema: &PhpArray,
    format: &str,
    dialect: &Dialect,
    rejects_empty_string: bool,
) -> PhpArray {
    if rejects_empty_string {
        with(schema, "format", format)
    } else {
        with(
            schema,
            "anyOf",
            php_array![php_array!["format" => format], dialect.const_("".into())],
        )
    }
}

/// The `format` that a constraint checks.
fn format_of(constraint: &dyn Constraint) -> Option<&'static str> {
    if constraint.is_a(Email::CLASS) {
        Some("email")
    } else if let Some(constraint) = constraint.downcast_ref::<Url>() {
        Some(if constraint.relative_protocol {
            "uri-reference"
        } else {
            "uri"
        })
    } else if constraint.is_a(Uuid::CLASS) {
        Some("uuid")
    } else if constraint.is_a(Ulid::CLASS) {
        Some("ulid")
    } else if constraint.is_a(Hostname::CLASS) {
        Some("hostname")
    } else if let Some(constraint) = constraint.downcast_ref::<Ip>() {
        match constraint.version.as_bytes().first() {
            Some(b'4') => Some("ipv4"),
            Some(b'6') => Some("ipv6"),
            _ => None,
        }
    } else if constraint.is_a(Date::CLASS) {
        Some("date")
    } else if let Some(constraint) = constraint.downcast_ref::<DateTime>() {
        match constraint.format.as_str() {
            "Y-m-d\\TH:i:sP" | "Y-m-d\\TH:i:s.vP" => Some("date-time"),
            "Y-m-d" => Some("date"),
            _ => None,
        }
    } else {
        None
    }
}

/// `apply()` of `NotBlank` (without a normalizer it is as for a string).
fn apply_not_blank(
    constraint: &NotBlank,
    schema: &PhpArray,
    dialect: &Dialect,
    ty: Option<&Type>,
    keywords: &CountKeywords,
) -> PhpArray {
    let is = |identifiers: &[Identifier<'_>]| ty.is_some_and(|ty| ty.is_identified_by(identifiers));

    if constraint.normalizer.is_none() && is(&[TypeIdentifier::String.into()]) {
        with(schema, "minLength", 1)
    } else if is(&[
        TypeIdentifier::Array.into(),
        TypeIdentifier::Iterable.into(),
    ]) {
        with(schema, keywords.min, 1)
    } else if is(&[TypeIdentifier::Bool.into()]) {
        with(schema, "not", dialect.const_(false.into()))
    } else {
        schema.clone()
    }
}

/// `apply()` of the constraints that compare with a value; `None` for
/// other constraints.
fn apply_comparison(
    constraint: &dyn Constraint,
    schema: &PhpArray,
    dialect: &Dialect,
) -> Option<PhpArray> {
    let comparison = constraint.abstract_comparison()?;
    let value = Some(comparison.value)
        .filter(|value| is_number(value) && comparison.property_path.is_none());

    let keywords = if constraint.is_a(GreaterThan::CLASS) {
        value.map(|value| dialect.exclusive_minimum(value.clone()))
    } else if constraint.is_a(GreaterThanOrEqual::CLASS) {
        value.map(|value| php_array!["minimum" => value.clone()])
    } else if constraint.is_a(LessThan::CLASS) {
        value.map(|value| dialect.exclusive_maximum(value.clone()))
    } else if constraint.is_a(LessThanOrEqual::CLASS) {
        value.map(|value| php_array!["maximum" => value.clone()])
    } else if constraint.is_a(DivisibleBy::CLASS) {
        value
            .filter(|value| value.is_truthy())
            .map(|value| php_array!["multipleOf" => absolute(value)])
    } else {
        None
    };

    Some(keywords.map_or_else(|| schema.clone(), |keywords| spread(schema, &keywords)))
}

/// `abs($value)`.
fn absolute(value: &Value) -> Value {
    match value {
        #[expect(clippy::cast_precision_loss, reason = "abs(PHP_INT_MIN) is a float")]
        Value::Int(int) => int
            .checked_abs()
            .map_or_else(|| Value::Float((*int as f64).abs()), Value::Int),
        Value::Float(float) => Value::Float(float.abs()),
        value => value.clone(),
    }
}

/// `hasNormalizer($constraint)`: whether the constraint validates a value
/// transformed by its normalizer.
fn has_normalizer(constraint: &dyn Constraint) -> bool {
    macro_rules! normalizes {
        ($($class:ty),*) => {
            $(constraint.downcast_ref::<$class>().is_some_and(|c| c.normalizer.is_some()))||*
        };
    }
    normalizes!(Length, Regex, Email, Url, Ip, Uuid)
}

/// `applyChoice($constraint, $schema, $values, $minCount, $maxCount)`.
fn apply_choice(constraint: &Choice, schema: &PhpArray, keywords: &CountKeywords) -> PhpArray {
    let Some(choices) = constraint.choices.as_ref().filter(|_| constraint.r#match) else {
        return schema.clone();
    };

    let choices: Vec<Value> = choices
        .values()
        .map(|choice| match choice {
            Value::Object(object)
                if object
                    .downcast_ref::<php2rs_compatibility_tools::value::object::EnumCase>()
                    .is_some() =>
            {
                enum_value(object)
            }
            choice => choice.clone(),
        })
        .collect();

    if !constraint.multiple {
        return DialectKeywords::enum_(schema, choices);
    }

    let items = match non_null(schema, keywords.values) {
        Some(Value::Bool(false)) => Value::Bool(false),
        Some(Value::Array(items)) => with(items, "enum", PhpArray::list(choices)).into(),
        _ => php_array!["enum" => PhpArray::list(choices)].into(),
    };
    with_bounds(
        &with(schema, keywords.values, items),
        (keywords.min, constraint.min),
        (keywords.max, constraint.max),
    )
}

/// `intersect($schema, $other)`: combines two schemas into one that accepts
/// only the values that both of them accept.
fn intersect(mut schema: PhpArray, mut other: PhpArray) -> PhpArray {
    intersect_exclusive_flags(&mut schema, &mut other);

    for (key, value) in &other {
        let Some(current) = schema.get(key).cloned() else {
            schema.insert(key.clone(), value.clone());
            continue;
        };
        if value.identical(&current) {
            continue;
        }

        let keyword = crate::array::key_text(key);
        let combined = match (keyword.as_str(), &current, value) {
            (
                "minLength" | "minItems" | "minProperties" | "minimum" | "exclusiveMinimum",
                current,
                value,
            ) => Some(if ops::less(current, value) {
                value.clone()
            } else {
                current.clone()
            }),
            (
                "maxLength" | "maxItems" | "maxProperties" | "maximum" | "exclusiveMaximum",
                current,
                value,
            ) => Some(if ops::less(value, current) {
                value.clone()
            } else {
                current.clone()
            }),
            ("enum", Value::Array(current), Value::Array(value)) => {
                let choices = PhpArray::list(
                    current
                        .values()
                        .filter(|choice| contains(value.values(), choice))
                        .cloned(),
                );
                (!choices.is_empty()).then(|| choices.into())
            }
            ("items" | "additionalProperties", current, value) => Some(match (current, value) {
                (Value::Bool(true), value) | (_, value @ Value::Bool(false)) => value.clone(),
                (Value::Array(current), Value::Array(value)) => {
                    intersect(current.clone(), value.clone()).into()
                }
                (current, _) => current.clone(),
            }),
            ("allOf", Value::Array(current), Value::Array(value)) => {
                let added = value
                    .values()
                    .filter(|schema| !contains(current.values(), schema));
                Some(PhpArray::list(current.values().chain(added).cloned()).into())
            }
            _ => None,
        };

        schema = if let Some(combined) = combined {
            with(&schema, &keyword, combined)
        } else {
            let mut constraint = PhpArray::new();
            constraint.insert(key.clone(), value.clone());
            let all_of = php_array!["allOf" => PhpArray::list([constraint.into()])];
            intersect(schema, all_of)
        };
    }

    schema
}

/// `OpenAPI` 3.0 writes exclusive bounds as boolean flags next to minimum
/// and maximum.
fn intersect_exclusive_flags(schema: &mut PhpArray, other: &mut PhpArray) {
    for (bound, exclusive) in [
        ("minimum", "exclusiveMinimum"),
        ("maximum", "exclusiveMaximum"),
    ] {
        let (Some(current), Some(value)) = (non_null(schema, bound), non_null(other, bound)) else {
            continue;
        };
        if !matches!(
            non_null(schema, exclusive).or_else(|| non_null(other, exclusive)),
            Some(Value::Bool(_))
        ) {
            continue;
        }

        let tighter = if bound == "minimum" {
            ops::less(current, value)
        } else {
            ops::less(value, current)
        };
        let equal = ops::spaceship(current, value) == 0;

        if tighter || (equal && matches!(non_null(other, exclusive), Some(Value::Bool(true)))) {
            schema.remove(&exclusive.into());
            for keyword in [bound, exclusive] {
                if has(other, keyword)
                    && let Some(value) = other.get(&keyword.into())
                {
                    schema.insert(keyword, value.clone());
                }
            }
        }

        other.remove(&bound.into());
        other.remove(&exclusive.into());
    }
}

/// `isNumber($value)`.
fn is_number(value: &Value) -> bool {
    match value {
        Value::Int(_) => true,
        Value::Float(float) => float.is_finite(),
        _ => false,
    }
}

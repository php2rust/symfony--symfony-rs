//! Port of Symfony\Component\JsonSchema\Attribute\JsonSchemaConstraint.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema Attribute/JsonSchemaConstraint.php

use php2rs_compatibility_tools::value::reflection::PropertyInfo;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_type_info::class_table;

/// The types of the attribute's arguments, with PHP's names for them.
const PARAMETERS: [(&str, &str); 24] = [
    ("title", "?string"),
    ("description", "?string"),
    ("format", "?string"),
    ("enum", "?array"),
    ("const", "mixed"),
    ("pattern", "?string"),
    ("minLength", "?int"),
    ("maxLength", "?int"),
    ("minimum", "int|float|null"),
    ("maximum", "int|float|null"),
    ("exclusiveMinimum", "int|float|null"),
    ("exclusiveMaximum", "int|float|null"),
    ("multipleOf", "int|float|null"),
    ("minItems", "?int"),
    ("maxItems", "?int"),
    ("uniqueItems", "?bool"),
    ("minProperties", "?int"),
    ("maxProperties", "?int"),
    ("default", "mixed"),
    ("example", "mixed"),
    ("deprecated", "?bool"),
    ("readOnly", "?bool"),
    ("writeOnly", "?bool"),
    ("required", "?bool"),
];

/// `#[JsonSchemaConstraint]`: sets JSON Schema keywords on a property or a
/// parameter. A null argument leaves the keyword unset.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonSchemaConstraint {
    /// The arguments that are not null, in the order of the constructor.
    keywords: Vec<(&'static str, Value)>,
}

impl JsonSchemaConstraint {
    /// `JsonSchemaConstraint::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\JsonSchema\\Attribute\\JsonSchemaConstraint";

    /// `new JsonSchemaConstraint(...$arguments)`: positional arguments have
    /// int keys, named arguments string keys.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for an unknown named argument, its `TypeError` for an
    /// argument of another type.
    pub fn new(arguments: &PhpArray) -> Result<Self, Thrown> {
        for key in arguments.keys() {
            if let Key::Str(name) = key
                && !PARAMETERS
                    .iter()
                    .any(|(known, _)| known.as_bytes() == name.as_bytes())
            {
                let name = name.to_string_lossy();
                return Err(Thrown::new(
                    "Error",
                    format!("Unknown named parameter ${name}"),
                    0,
                ));
            }
        }

        let mut keywords = Vec::new();
        for (position, (name, ty)) in (0..).zip(PARAMETERS) {
            let Some(value) = arguments
                .get(&Key::Int(position))
                .or_else(|| arguments.get(&name.into()))
                .filter(|value| !value.is_null())
            else {
                continue;
            };
            let accepted = match ty {
                "?string" => matches!(value, Value::String(_)),
                "?array" => matches!(value, Value::Array(_)),
                "?int" => matches!(value, Value::Int(_)),
                "?bool" => matches!(value, Value::Bool(_)),
                "int|float|null" => matches!(value, Value::Int(_) | Value::Float(_)),
                _ => true,
            };
            if !accepted {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
                        Self::CLASS,
                        position + 1,
                        value.debug_type()
                    ),
                    0,
                ));
            }
            keywords.push((name, value.clone()));
        }

        Ok(Self { keywords })
    }

    /// The JSON Schema keywords with their values, without `required`.
    pub fn keywords(&self) -> impl Iterator<Item = (&'static str, &Value)> {
        self.keywords
            .iter()
            .filter(|(keyword, _)| *keyword != "required")
            .map(|(keyword, value)| (*keyword, value))
    }

    /// `$constraint->required`.
    pub fn required(&self) -> Option<bool> {
        self.keywords
            .iter()
            .find_map(|(keyword, value)| match value {
                Value::Bool(required) if *keyword == "required" => Some(*required),
                _ => None,
            })
    }

    /// The attributes of a property, as the class that declares it has
    /// them.
    ///
    /// # Errors
    ///
    /// What the constructor of an attribute throws.
    pub fn of_property(property: &PropertyInfo) -> Result<Vec<Self>, Thrown> {
        let Some(class) = class_table::get(&property.class) else {
            return Ok(Vec::new());
        };
        class
            .source
            .property_attributes
            .iter()
            .filter(|(name, attribute)| {
                *name == property.name && attribute.name.eq_ignore_ascii_case(Self::CLASS)
            })
            .map(|(_, attribute)| Self::new(&attribute.arguments))
            .collect()
    }
}

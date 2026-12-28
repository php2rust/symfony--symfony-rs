//! Port of Symfony\Component\JsonSchema\Configuration.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema Configuration.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, ops};

use crate::{Dialect, Direction};

/// A validation group, or groups inside the groups
/// (`string|GroupSequence|array<mixed>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationGroup {
    Name(String),
    /// An array, or the groups of a `GroupSequence`.
    Nested(Vec<Self>),
}

impl From<&str> for ValidationGroup {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

/// The groups of a `GroupSequence`: as `$validationGroups` or as one of
/// the groups, the sequence means its groups.
#[cfg(feature = "validator")]
impl From<&symfony_validator::constraints::group_sequence::GroupSequence> for ValidationGroup {
    fn from(sequence: &symfony_validator::constraints::group_sequence::GroupSequence) -> Self {
        Self::Nested(
            sequence
                .groups
                .iter()
                .flat_map(symfony_validator::constraints::group_sequence::Step::groups)
                .map(Self::Name)
                .collect(),
        )
    }
}

/// The constructor arguments of [`Configuration`].
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// By default [`Dialect::json_schema_202012`].
    pub dialect: Dialect,
    pub groups: Vec<String>,
    /// The attributes to keep, `$name` or `$name => $attributes` as the
    /// serializer's `attributes` option has them.
    pub attributes: Option<PhpArray>,
    pub ignored_attributes: Vec<String>,
    /// `true` by default.
    pub allow_extra_attributes: bool,
    pub validation_groups: Option<Vec<ValidationGroup>>,
    pub definition_name: Option<String>,
    pub definition_prefix: Option<String>,
    /// The serializer format (e.g. `json`), unrelated to the dialect.
    pub format: Option<String>,
    /// `None` to describe both the input and the output with `readOnly`
    /// and `writeOnly` keywords.
    pub direction: Option<Direction>,
    /// Options for the extensions and the `PropertyInfo` extractors, for
    /// example the API operation being documented.
    pub context: PhpArray,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            dialect: Dialect::json_schema_202012(),
            groups: Vec::new(),
            attributes: None,
            ignored_attributes: Vec::new(),
            allow_extra_attributes: true,
            validation_groups: None,
            definition_name: None,
            definition_prefix: None,
            format: None,
            direction: None,
            context: PhpArray::new(),
        }
    }
}

/// `Configuration`: what a schema describes. A clone is the same object.
///
/// The context is not part of the definition names: an extension that
/// changes a definition according to the context needs a definition policy
/// that adds it to the name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Configuration(Arc<Options>);

/// The properties of the configuration.
impl std::ops::Deref for Configuration {
    type Target = Options;

    fn deref(&self) -> &Options {
        &self.0
    }
}

impl Configuration {
    /// `new Configuration(...)`. Groups and ignored attributes are sorted,
    /// as their order does not change the shape.
    pub fn new(mut options: Options) -> Self {
        options.groups = sort_unique(options.groups);
        options.ignored_attributes = sort_unique(options.ignored_attributes);
        Self(Arc::new(options))
    }

    /// `$config === $other`.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// `getValidationGroupNames()`: `None` when the validator has to fall
    /// back to the default groups of the class.
    pub fn get_validation_group_names(&self) -> Option<Vec<String>> {
        self.validation_groups.as_deref().map(flatten_groups)
    }
}

/// `array_values(array_unique($values))`, sorted with PHP's comparison.
fn sort_unique(values: Vec<String>) -> Vec<String> {
    let mut values = unique(values);
    // sort() compares two numeric strings as numbers
    values
        .sort_by(|a, b| ops::spaceship(&Value::from(a.as_str()), &Value::from(b.as_str())).cmp(&0));
    values
}

/// `array_values(array_unique($values))`.
pub fn unique(values: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(value.clone()))
        .collect()
}

/// `flattenGroups($groups)`.
pub fn flatten_groups(groups: &[ValidationGroup]) -> Vec<String> {
    let mut flattened = Vec::new();
    for group in groups {
        match group {
            ValidationGroup::Name(name) => flattened.push(name.clone()),
            ValidationGroup::Nested(groups) => flattened.extend(flatten_groups(groups)),
        }
    }
    unique(flattened)
}

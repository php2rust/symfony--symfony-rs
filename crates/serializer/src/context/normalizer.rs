//! Port of the normalizer context builders of
//! Symfony\Component\Serializer\Context\Normalizer.
//!
//! `AbstractNormalizerContextBuilder` and
//! `AbstractObjectNormalizerContextBuilder` are traits whose provided
//! methods are the withers: a builder implements them to inherit them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Context/Normalizer/AbstractNormalizerContextBuilder.php Context/Normalizer/AbstractObjectNormalizerContextBuilder.php Context/Normalizer/BackedEnumNormalizerContextBuilder.php Context/Normalizer/ConstraintViolationListNormalizerContextBuilder.php Context/Normalizer/DateIntervalNormalizerContextBuilder.php Context/Normalizer/DateTimeNormalizerContextBuilder.php Context/Normalizer/FormErrorNormalizerContextBuilder.php Context/Normalizer/GetSetMethodNormalizerContextBuilder.php Context/Normalizer/JsonSerializableNormalizerContextBuilder.php Context/Normalizer/ObjectNormalizerContextBuilder.php Context/Normalizer/ProblemNormalizerContextBuilder.php Context/Normalizer/PropertyNormalizerContextBuilder.php Context/Normalizer/UidNormalizerContextBuilder.php Context/Normalizer/UnwrappingDenormalizerContextBuilder.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use super::{ContextBuilderTrait, context_builder, nullable};
use crate::normalizer::abstract_normalizer::{
    ALLOW_EXTRA_ATTRIBUTES, ATTRIBUTES, CALLBACKS, CIRCULAR_REFERENCE_HANDLER,
    CIRCULAR_REFERENCE_LIMIT, DEFAULT_CONSTRUCTOR_ARGUMENTS, ENABLE_DEFAULT_GROUPS, GROUPS,
    IGNORED_ATTRIBUTES, IGNORED_GROUPS, OBJECT_TO_POPULATE, REQUIRE_ALL_PROPERTIES,
};
use crate::normalizer::abstract_object_normalizer::{
    DEEP_OBJECT_TO_POPULATE, DEPTH_KEY_PATTERN, DISABLE_TYPE_ENFORCEMENT, ENABLE_MAX_DEPTH,
    ENABLE_TYPE_CONVERSION, EXCLUDE_FROM_CACHE_KEY, MAX_DEPTH_HANDLER, PRESERVE_EMPTY_OBJECTS,
    SKIP_NULL_VALUES, SKIP_UNINITIALIZED_VALUES,
};
use crate::normalizer::date_time_zone_normalizer::new_date_time_zone;
use crate::normalizer::{
    backed_enum_normalizer, constraint_violation_list_normalizer, date_interval_normalizer,
    date_time_normalizer, form_error_normalizer, problem_normalizer, property_normalizer,
    uid_normalizer, unwrapping_denormalizer,
};
use crate::{Error, Result};

/// The first leaf of `$attributes` (nested arrays included, as
/// `RecursiveIteratorIterator::LEAVES_ONLY` walks them) that is not a
/// string.
fn first_non_string_leaf(attributes: &PhpArray) -> Option<&Value> {
    attributes.values().find_map(|value| match value {
        Value::Array(nested) => first_non_string_leaf(nested),
        Value::String(_) => None,
        other => Some(other),
    })
}

/// `AbstractNormalizerContextBuilder`.
pub trait AbstractNormalizerContextBuilder: ContextBuilderTrait {
    /// `withCircularReferenceLimit($circularReferenceLimit)`.
    #[must_use]
    fn with_circular_reference_limit(self, circular_reference_limit: Option<i64>) -> Self {
        self.with(CIRCULAR_REFERENCE_LIMIT, nullable(circular_reference_limit))
    }

    /// `withObjectToPopulate($objectToPopulate)`.
    #[must_use]
    fn with_object_to_populate(self, object_to_populate: Option<Object>) -> Self {
        self.with(
            OBJECT_TO_POPULATE,
            object_to_populate.map_or(Value::Null, Value::Object),
        )
    }

    /// `withGroups($groups)`: a string group becomes a list of one.
    #[must_use]
    fn with_groups(self, groups: Option<Value>) -> Self {
        self.with(GROUPS, group_list(groups))
    }

    /// `withIgnoredGroups($ignoredGroups)`: groups whose attributes are
    /// excluded, whichever groups are allowed. A string group becomes a
    /// list of one.
    #[must_use]
    fn with_ignored_groups(self, ignored_groups: Option<Value>) -> Self {
        self.with(IGNORED_GROUPS, group_list(ignored_groups))
    }

    /// `withAttributes($attributes)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an attribute (at any depth) that is
    /// not a string.
    fn with_attributes(self, attributes: Option<PhpArray>) -> Result<Self> {
        if let Some(attribute) = attributes.as_ref().and_then(first_non_string_leaf) {
            return Err(Error::invalid_argument(format!(
                "Each attribute must be a string, \"{}\" given.",
                attribute.debug_type()
            )));
        }
        Ok(self.with(ATTRIBUTES, nullable(attributes)))
    }

    /// `withAllowExtraAttributes($allowExtraAttributes)`.
    #[must_use]
    fn with_allow_extra_attributes(self, allow_extra_attributes: Option<bool>) -> Self {
        self.with(ALLOW_EXTRA_ATTRIBUTES, nullable(allow_extra_attributes))
    }

    /// `withDefaultConstructorArguments($defaultConstructorArguments)`.
    #[must_use]
    fn with_default_constructor_arguments(self, arguments: Option<PhpArray>) -> Self {
        self.with(DEFAULT_CONSTRUCTOR_ARGUMENTS, nullable(arguments))
    }

    /// `withCallbacks($callbacks)`.
    #[must_use]
    fn with_callbacks(self, callbacks: Option<PhpArray>) -> Self {
        self.with(CALLBACKS, nullable(callbacks))
    }

    /// `withCircularReferenceHandler($circularReferenceHandler)`: a
    /// callable.
    #[must_use]
    fn with_circular_reference_handler(self, handler: Option<Value>) -> Self {
        self.with(CIRCULAR_REFERENCE_HANDLER, nullable(handler))
    }

    /// `withIgnoredAttributes($ignoredAttributes)`.
    #[must_use]
    fn with_ignored_attributes(self, ignored_attributes: Option<PhpArray>) -> Self {
        self.with(IGNORED_ATTRIBUTES, nullable(ignored_attributes))
    }

    /// `withRequireAllProperties($requireAllProperties)` (PHP's default
    /// argument is `true`).
    #[must_use]
    fn with_require_all_properties(self, require_all_properties: Option<bool>) -> Self {
        self.with(REQUIRE_ALL_PROPERTIES, nullable(require_all_properties))
    }

    /// `withEnableDefaultGroups($enableDefaultGroups)`: whether the
    /// attributes without explicit groups are put in the `Default` and
    /// class-short-name groups.
    #[must_use]
    fn with_enable_default_groups(self, enable_default_groups: Option<bool>) -> Self {
        self.with(ENABLE_DEFAULT_GROUPS, nullable(enable_default_groups))
    }
}

/// `null`, or `(array) $groups`.
fn group_list(groups: Option<Value>) -> Value {
    match groups {
        None | Some(Value::Null) => Value::Null,
        Some(array @ Value::Array(_)) => array,
        Some(group) => Value::Array(PhpArray::list([group])),
    }
}

/// Every `sprintf()` specifier of a pattern: `%` and a letter, after an
/// even number of `%`.
static SPECIFIERS: LazyLock<
    std::result::Result<Pcre, php2rs_compatibility_tools::regex::PcreError>,
> = LazyLock::new(|| Pcre::new(br"/(?<!%)(?:%{2})*%(?<specifier>[a-z])/"));

/// The letters of `preg_match_all()`'s `specifier` group.
fn specifiers(pattern: &str) -> Vec<u8> {
    let Ok(pcre) = &*SPECIFIERS else {
        return Vec::new();
    };
    let subject = pattern.as_bytes();
    let mut found = Vec::new();
    let mut offset = 0;
    while let Some(groups) = pcre.captures_from(subject, offset).ok().flatten() {
        let Some(Some((_, end))) = groups.first().copied() else {
            break;
        };
        if let Some(Some((start, _))) = groups.get(1).copied()
            && let Some(&letter) = subject.get(start)
        {
            found.push(letter);
        }
        offset = end;
    }
    found
}

/// `AbstractObjectNormalizerContextBuilder`.
pub trait AbstractObjectNormalizerContextBuilder: AbstractNormalizerContextBuilder {
    /// `withEnableMaxDepth($enableMaxDepth)`.
    #[must_use]
    fn with_enable_max_depth(self, enable_max_depth: Option<bool>) -> Self {
        self.with(ENABLE_MAX_DEPTH, nullable(enable_max_depth))
    }

    /// `withDepthKeyPattern($depthKeyPattern)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` unless the pattern has exactly two `%s`
    /// placeholders and no other one.
    fn with_depth_key_pattern(self, depth_key_pattern: Option<&str>) -> Result<Self> {
        let Some(pattern) = depth_key_pattern else {
            return Ok(self.with(DEPTH_KEY_PATTERN, Value::Null));
        };
        // This will match every occurrences of sprintf specifiers
        if specifiers(pattern) != b"ss" {
            return Err(Error::invalid_argument(format!(
                "The depth key pattern \"{pattern}\" is not valid. You must set exactly two string placeholders."
            )));
        }
        Ok(self.with(DEPTH_KEY_PATTERN, pattern))
    }

    /// `withDisableTypeEnforcement($disableTypeEnforcement)`.
    #[must_use]
    fn with_disable_type_enforcement(self, disable_type_enforcement: Option<bool>) -> Self {
        self.with(DISABLE_TYPE_ENFORCEMENT, nullable(disable_type_enforcement))
    }

    /// `withEnableTypeConversion($enableTypeConversion)`.
    #[must_use]
    fn with_enable_type_conversion(self, enable_type_conversion: Option<bool>) -> Self {
        self.with(ENABLE_TYPE_CONVERSION, nullable(enable_type_conversion))
    }

    /// `withSkipNullValues($skipNullValues)`.
    #[must_use]
    fn with_skip_null_values(self, skip_null_values: Option<bool>) -> Self {
        self.with(SKIP_NULL_VALUES, nullable(skip_null_values))
    }

    /// `withSkipUninitializedValues($skipUninitializedValues)`.
    #[must_use]
    fn with_skip_uninitialized_values(self, skip_uninitialized_values: Option<bool>) -> Self {
        self.with(
            SKIP_UNINITIALIZED_VALUES,
            nullable(skip_uninitialized_values),
        )
    }

    /// `withMaxDepthHandler($maxDepthHandler)`: a callable.
    #[must_use]
    fn with_max_depth_handler(self, max_depth_handler: Option<Value>) -> Self {
        self.with(MAX_DEPTH_HANDLER, nullable(max_depth_handler))
    }

    /// `withExcludeFromCacheKeys($excludeFromCacheKeys)`.
    #[must_use]
    fn with_exclude_from_cache_keys(self, exclude_from_cache_keys: Option<PhpArray>) -> Self {
        self.with(EXCLUDE_FROM_CACHE_KEY, nullable(exclude_from_cache_keys))
    }

    /// `withDeepObjectToPopulate($deepObjectToPopulate)`.
    #[must_use]
    fn with_deep_object_to_populate(self, deep_object_to_populate: Option<bool>) -> Self {
        self.with(DEEP_OBJECT_TO_POPULATE, nullable(deep_object_to_populate))
    }

    /// `withPreserveEmptyObjects($preserveEmptyObjects)`.
    #[must_use]
    fn with_preserve_empty_objects(self, preserve_empty_objects: Option<bool>) -> Self {
        self.with(PRESERVE_EMPTY_OBJECTS, nullable(preserve_empty_objects))
    }
}

context_builder!(
    /// `ObjectNormalizerContextBuilder`.
    ObjectNormalizerContextBuilder
);
impl AbstractNormalizerContextBuilder for ObjectNormalizerContextBuilder {}
impl AbstractObjectNormalizerContextBuilder for ObjectNormalizerContextBuilder {}

context_builder!(
    /// `GetSetMethodNormalizerContextBuilder`.
    GetSetMethodNormalizerContextBuilder
);
impl AbstractNormalizerContextBuilder for GetSetMethodNormalizerContextBuilder {}
impl AbstractObjectNormalizerContextBuilder for GetSetMethodNormalizerContextBuilder {}

context_builder!(
    /// `PropertyNormalizerContextBuilder`.
    PropertyNormalizerContextBuilder
);
impl AbstractNormalizerContextBuilder for PropertyNormalizerContextBuilder {}
impl AbstractObjectNormalizerContextBuilder for PropertyNormalizerContextBuilder {}

impl PropertyNormalizerContextBuilder {
    /// `withNormalizeVisibility($normalizeVisibility)`.
    #[must_use]
    pub fn with_normalize_visibility(self, normalize_visibility: i64) -> Self {
        self.with(
            property_normalizer::NORMALIZE_VISIBILITY,
            normalize_visibility,
        )
    }
}

context_builder!(
    /// `JsonSerializableNormalizerContextBuilder`.
    JsonSerializableNormalizerContextBuilder
);
impl AbstractNormalizerContextBuilder for JsonSerializableNormalizerContextBuilder {}

context_builder!(
    /// `BackedEnumNormalizerContextBuilder`.
    BackedEnumNormalizerContextBuilder
);

impl BackedEnumNormalizerContextBuilder {
    /// `withAllowInvalidValues($allowInvalidValues)`.
    #[must_use]
    pub fn with_allow_invalid_values(self, allow_invalid_values: bool) -> Self {
        self.with(
            backed_enum_normalizer::ALLOW_INVALID_VALUES,
            allow_invalid_values,
        )
    }
}

context_builder!(
    /// `ConstraintViolationListNormalizerContextBuilder`.
    ConstraintViolationListNormalizerContextBuilder
);

impl ConstraintViolationListNormalizerContextBuilder {
    /// `withInstance($instance)`.
    #[must_use]
    pub fn with_instance(self, instance: Value) -> Self {
        self.with(constraint_violation_list_normalizer::INSTANCE, instance)
    }

    /// `withStatus($status)`.
    #[must_use]
    pub fn with_status(self, status: Option<i64>) -> Self {
        self.with(
            constraint_violation_list_normalizer::STATUS,
            nullable(status),
        )
    }

    /// `withTitle($title)`.
    #[must_use]
    pub fn with_title(self, title: Option<&str>) -> Self {
        self.with(constraint_violation_list_normalizer::TITLE, nullable(title))
    }

    /// `withType($type)`.
    #[must_use]
    pub fn with_type(self, ty: Option<&str>) -> Self {
        self.with(constraint_violation_list_normalizer::TYPE, nullable(ty))
    }

    /// `withPayloadFields($payloadFields)`.
    #[must_use]
    pub fn with_payload_fields(self, payload_fields: Option<PhpArray>) -> Self {
        self.with(
            constraint_violation_list_normalizer::PAYLOAD_FIELDS,
            nullable(payload_fields),
        )
    }
}

context_builder!(
    /// `DateIntervalNormalizerContextBuilder`.
    DateIntervalNormalizerContextBuilder
);

impl DateIntervalNormalizerContextBuilder {
    /// `withFormat($format)`.
    #[must_use]
    pub fn with_format(self, format: Option<&str>) -> Self {
        self.with(date_interval_normalizer::FORMAT_KEY, nullable(format))
    }
}

/// The timezone `DateTimeNormalizerContextBuilder::withTimezone()` takes
/// (`\DateTimeZone|string`).
#[derive(Debug, Clone)]
pub enum Timezone<'a> {
    /// A `\DateTimeZone`.
    Zone(DateTimeZone),
    /// A name, for `new \DateTimeZone($timezone)`.
    Name(&'a str),
}

context_builder!(
    /// `DateTimeNormalizerContextBuilder`.
    DateTimeNormalizerContextBuilder
);

impl DateTimeNormalizerContextBuilder {
    /// `withFormat($format)`.
    #[must_use]
    pub fn with_format(self, format: Option<&str>) -> Self {
        self.with(date_time_normalizer::FORMAT_KEY, nullable(format))
    }

    /// `withTimezone($timezone, $force)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a name `\DateTimeZone` refuses.
    pub fn with_timezone(
        self,
        timezone: Option<Timezone<'_>>,
        force: Option<bool>,
    ) -> Result<Self> {
        let zone = match timezone {
            None => Value::Null,
            Some(Timezone::Zone(zone)) => Value::new_object(zone),
            Some(Timezone::Name(name)) => match new_date_time_zone(name) {
                Ok(zone) => Value::new_object(zone),
                Err(thrown) => {
                    return Err(Error::invalid_argument(format!(
                        "The \"{name}\" timezone is invalid."
                    ))
                    .with_previous(Error::php(thrown)));
                }
            },
        };
        Ok(self
            .with(date_time_normalizer::TIMEZONE_KEY, zone)
            .with(date_time_normalizer::FORCE_TIMEZONE_KEY, nullable(force)))
    }

    /// `withCast($cast)`.
    #[must_use]
    pub fn with_cast(self, cast: Option<&str>) -> Self {
        self.with(date_time_normalizer::CAST_KEY, nullable(cast))
    }
}

context_builder!(
    /// `FormErrorNormalizerContextBuilder`.
    FormErrorNormalizerContextBuilder
);

impl FormErrorNormalizerContextBuilder {
    /// `withTitle($title)`.
    #[must_use]
    pub fn with_title(self, title: Option<&str>) -> Self {
        self.with(form_error_normalizer::TITLE, nullable(title))
    }

    /// `withType($type)`.
    #[must_use]
    pub fn with_type(self, ty: Option<&str>) -> Self {
        self.with(form_error_normalizer::TYPE, nullable(ty))
    }

    /// `withStatusCode($statusCode)`.
    #[must_use]
    pub fn with_status_code(self, status_code: Option<i64>) -> Self {
        self.with(form_error_normalizer::CODE, nullable(status_code))
    }
}

context_builder!(
    /// `ProblemNormalizerContextBuilder`.
    ProblemNormalizerContextBuilder
);

impl ProblemNormalizerContextBuilder {
    /// `withTitle($title)`.
    #[must_use]
    pub fn with_title(self, title: Option<&str>) -> Self {
        self.with(problem_normalizer::TITLE, nullable(title))
    }

    /// `withType($type)`.
    #[must_use]
    pub fn with_type(self, ty: Option<&str>) -> Self {
        self.with(problem_normalizer::TYPE, nullable(ty))
    }

    /// `withStatusCode($statusCode)`: an int or a string.
    #[must_use]
    pub fn with_status_code(self, status_code: Option<Value>) -> Self {
        self.with(problem_normalizer::STATUS, nullable(status_code))
    }
}

context_builder!(
    /// `UidNormalizerContextBuilder`.
    UidNormalizerContextBuilder
);

impl UidNormalizerContextBuilder {
    /// `withNormalizationFormat($normalizationFormat)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a format that is not one of
    /// `UidNormalizer::NORMALIZATION_FORMATS`.
    pub fn with_normalization_format(self, normalization_format: Option<&str>) -> Result<Self> {
        if let Some(format) = normalization_format
            && !uid_normalizer::NORMALIZATION_FORMATS.contains(&format)
        {
            return Err(Error::invalid_argument(format!(
                "The \"{format}\" normalization format is not valid."
            )));
        }
        Ok(self.with(
            uid_normalizer::NORMALIZATION_FORMAT_KEY,
            nullable(normalization_format),
        ))
    }
}

context_builder!(
    /// `UnwrappingDenormalizerContextBuilder`.
    UnwrappingDenormalizerContextBuilder
);

impl UnwrappingDenormalizerContextBuilder {
    /// `withUnwrapPath($unwrapPath)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a path `PropertyPath` refuses.
    pub fn with_unwrap_path(self, unwrap_path: Option<&str>) -> Result<Self> {
        let Some(path) = unwrap_path else {
            return Ok(self.with(unwrapping_denormalizer::UNWRAP_PATH, Value::Null));
        };
        if let Err(error) = symfony_property_access::PropertyPath::new(path) {
            return Err(Error::invalid_argument(format!(
                "The \"{path}\" property path is not valid."
            ))
            .with_previous(Error::from(error)));
        }
        Ok(self.with(unwrapping_denormalizer::UNWRAP_PATH, path))
    }
}

//! Port of Symfony\Component\Serializer\Normalizer\NormalizerInterface.php
//! and the other normalizer interfaces: what turns a value into arrays and
//! scalars and back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/NormalizerInterface.php Normalizer/DenormalizerInterface.php Normalizer/NormalizerAwareInterface.php Normalizer/NormalizerAwareTrait.php Normalizer/DenormalizerAwareInterface.php Normalizer/DenormalizerAwareTrait.php Normalizer/ObjectToPopulateTrait.php

pub mod abstract_normalizer;
pub mod abstract_object_normalizer;
pub mod array_denormalizer;
pub mod backed_enum_normalizer;
mod collection_types;
pub mod constraint_violation_list_normalizer;
pub mod custom_normalizer;
pub mod data_uri_normalizer;
pub mod date_interval_normalizer;
pub mod date_time_normalizer;
pub mod date_time_zone_normalizer;
pub mod form_error_normalizer;
pub mod get_set_method_normalizer;
pub mod json_serializable_normalizer;
pub mod mime_message_normalizer;
pub mod number_normalizer;
pub mod object_normalizer;
pub mod problem_normalizer;
pub mod property_normalizer;
pub mod translatable_normalizer;
pub mod uid_normalizer;
pub mod unwrapping_denormalizer;

pub use abstract_normalizer::AbstractNormalizer;
pub use abstract_object_normalizer::{AbstractObjectNormalizer, ObjectNormalizerBehavior};
pub use array_denormalizer::ArrayDenormalizer;
pub use backed_enum_normalizer::BackedEnumNormalizer;
pub use constraint_violation_list_normalizer::ConstraintViolationListNormalizer;
pub use custom_normalizer::CustomNormalizer;
pub use data_uri_normalizer::DataUriNormalizer;
pub use date_interval_normalizer::DateIntervalNormalizer;
pub use date_time_normalizer::DateTimeNormalizer;
pub use date_time_zone_normalizer::DateTimeZoneNormalizer;
pub use form_error_normalizer::FormErrorNormalizer;
pub use get_set_method_normalizer::{GetSetMethodNormalizer, GetSetMethodNormalizerArgs};
pub use json_serializable_normalizer::JsonSerializableNormalizer;
pub use mime_message_normalizer::MimeMessageNormalizer;
pub use number_normalizer::NumberNormalizer;
pub use object_normalizer::{ObjectNormalizer, ObjectNormalizerArgs};
use php2rs_compatibility_tools::value::Value;
pub use problem_normalizer::ProblemNormalizer;
pub use property_normalizer::{PropertyNormalizer, PropertyNormalizerArgs};
pub use translatable_normalizer::TranslatableNormalizer;
pub use uid_normalizer::UidNormalizer;
pub use unwrapping_denormalizer::UnwrappingDenormalizer;

use crate::{Context, Link, Result};

/// `DenormalizerInterface::COLLECT_DENORMALIZATION_ERRORS`.
pub const COLLECT_DENORMALIZATION_ERRORS: &str = "collect_denormalization_errors";
/// `DenormalizerInterface::COLLECT_EXTRA_ATTRIBUTES_ERRORS`.
pub const COLLECT_EXTRA_ATTRIBUTES_ERRORS: &str = "collect_extra_attributes_errors";

/// What `getSupportedTypes()` returns, in order: a class, interface or
/// `native-<type>` name (or `object` or `*`) and whether the answer of
/// `supports*()` for it can be cached (`None`: the normalizer does not
/// support that type, the search goes on).
pub type SupportedTypes = Vec<(String, Option<bool>)>;

/// `getSupportedTypes($format)`, which `NormalizerInterface` and
/// `DenormalizerInterface` both declare: a class implementing both has one.
pub trait SupportedTypesInterface: Send + Sync {
    /// `getSupportedTypes($format)`.
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes;
}

/// `NormalizerInterface`.
pub trait NormalizerInterface: SupportedTypesInterface {
    /// `normalize($data, $format, $context)`: an array, a scalar, null or
    /// an `\ArrayObject`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`, `CircularReferenceException`,
    /// `LogicException` and what the value's methods throw.
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value>;

    /// `supportsNormalization($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the check throws.
    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool>;
}

/// `DenormalizerInterface`.
pub trait DenormalizerInterface: SupportedTypesInterface {
    /// `denormalize($data, $type, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `NotNormalizableValueException`, `ExtraAttributesException`,
    /// `MissingConstructorArgumentsException` and the other exceptions of
    /// the component, and what the classes throw.
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value>;

    /// `supportsDenormalization($data, $type, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the check throws.
    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool>;
}

/// `NormalizerAwareInterface`.
pub trait NormalizerAwareInterface: Send + Sync {
    /// `setNormalizer($normalizer)`.
    fn set_normalizer(&self, normalizer: Link);
}

/// `DenormalizerAwareInterface`.
pub trait DenormalizerAwareInterface: Send + Sync {
    /// `setDenormalizer($denormalizer)`.
    fn set_denormalizer(&self, denormalizer: Link);
}

/// `ObjectToPopulateTrait::extractObjectToPopulate($class, $context,
/// $key)`: the object under `key` (default `object_to_populate`) when it
/// is an instance of `class`.
pub fn extract_object_to_populate(
    class: &str,
    context: &Context,
    key: Option<&str>,
) -> Option<php2rs_compatibility_tools::value::Object> {
    let key = key.unwrap_or(abstract_normalizer::OBJECT_TO_POPULATE);
    let object = crate::php::ArrayExt::get_str(context, key)?.as_object()?;
    crate::php::instance_of(object, class).then(|| object.clone())
}

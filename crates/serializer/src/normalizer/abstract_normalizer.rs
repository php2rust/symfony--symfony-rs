//! Port of Symfony\Component\Serializer\Normalizer\AbstractNormalizer.php:
//! what normalizers that work on objects share: the context options,
//! circular references, allowed attributes and groups, and creating an
//! object from its constructor's arguments.
//!
//! PHP's abstract class becomes the state [`AbstractNormalizer`] plus the
//! trait [`NormalizerBehavior`] for the methods a subclass overrides; the
//! shared methods are functions on any `NormalizerBehavior`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/AbstractNormalizer.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, ParameterKind, Type,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value, ops};
use symfony_property_access::PropertyPath;

use crate::exception::{Class, Error, ErrorObject};
use crate::mapping::AttributeMetadata;
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::name_converter::NameConverterInterface;
use crate::normalizer::extract_object_to_populate;
use crate::php::{self, ArrayExt};
use crate::{ClassOrObject, Context, LinkSlot, Result};

pub const CIRCULAR_REFERENCE_LIMIT: &str = "circular_reference_limit";
pub const OBJECT_TO_POPULATE: &str = "object_to_populate";
pub const GROUPS: &str = "groups";
/// Excludes the attributes that belong to the specified groups, whichever
/// groups are allowed.
pub const IGNORED_GROUPS: &str = "ignored_groups";
pub const ATTRIBUTES: &str = "attributes";
pub const ALLOW_EXTRA_ATTRIBUTES: &str = "allow_extra_attributes";
pub const DEFAULT_CONSTRUCTOR_ARGUMENTS: &str = "default_constructor_arguments";
pub const CALLBACKS: &str = "callbacks";
pub const CIRCULAR_REFERENCE_HANDLER: &str = "circular_reference_handler";
pub const IGNORED_ATTRIBUTES: &str = "ignored_attributes";
pub const REQUIRE_ALL_PROPERTIES: &str = "require_all_properties";
pub const FILTER_BOOL: &str = "filter_bool";
/// While denormalizing, ignores the attributes whose value cannot be used.
///
/// Such an attribute is handled as if it were absent from the input: a
/// constructor argument falls back to [`DEFAULT_CONSTRUCTOR_ARGUMENTS`],
/// then to its default value, then to null when it is nullable; any other
/// attribute is left untouched. No error is reported for it.
///
/// Where [`ALLOW_EXTRA_ATTRIBUTES`] covers the attributes the class does
/// not know about, this one covers the attributes it cannot use.
pub const SKIP_INVALID_ATTRIBUTES: &str = "skip_invalid_attributes";
/// Puts the attributes without explicit groups in the `Default` and
/// class-short-name groups.
pub const ENABLE_DEFAULT_GROUPS: &str = "enable_default_groups";
pub const CIRCULAR_REFERENCE_LIMIT_COUNTERS: &str = "circular_reference_limit_counters";

/// The context key where `Serializer::denormalize()` collects
/// `NotNormalizableValueException`s (by reference in PHP).
pub const NOT_NORMALIZABLE_VALUE_EXCEPTIONS: &str = "not_normalizable_value_exceptions";
/// The context key where `Serializer::denormalize()` collects
/// `ExtraAttributesException`s (by reference in PHP).
pub const EXTRA_ATTRIBUTES_EXCEPTIONS: &str = "extra_attributes_exceptions";

/// The context key of the number of collected errors after which the
/// denormalization stops.
pub const MAX_COLLECTED_DENORMALIZATION_ERRORS: &str = "_max_collected_denormalization_errors";
/// The context key where `instantiateObject()` leaves the arguments of a
/// constructor that failed.
pub const DENORMALIZED_CONSTRUCTOR_ARGUMENTS: &str = "_denormalized_constructor_arguments";

/// A list the context shares by reference (`$context[$key][] = $error`
/// on `&$errors`): every copy of the context adds to the same list.
#[derive(Debug, Default)]
pub struct ErrorCollector(Mutex<Vec<Error>>);

impl ErrorCollector {
    /// A new empty list, as a value to put in a context.
    pub fn value() -> (Arc<Self>, Value) {
        let collector = Arc::new(Self::default());
        let object: Object = collector.clone();
        (collector, Value::Object(object))
    }

    /// `$list[] = $error`.
    pub fn push(&self, error: Error) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(error);
    }

    /// `count($list)`.
    pub fn len(&self) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Whether the list is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `array_splice($list, $offset)`: takes the errors after the first
    /// `offset` ones out of the list.
    pub fn split_off(&self, offset: usize) -> Vec<Error> {
        let mut errors = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let offset = offset.min(errors.len());
        errors.split_off(offset)
    }

    /// The errors, in order.
    pub fn errors(&self) -> Vec<Error> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The list is an array for PHP code, which adds its own exceptions to it
/// (`$context['not_normalizable_value_exceptions'][] = $exception`).
impl PhpObject for ErrorCollector {
    fn class(&self) -> &'static str {
        "array"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn offset_get(&self, offset: &Value) -> Option<std::result::Result<Value, Thrown>> {
        let index = usize::try_from(ops::to_int(offset)).ok()?;
        let error = self.errors().into_iter().nth(index);
        Some(Ok(error.map_or(Value::Null, ErrorObject::value)))
    }

    fn offset_exists(&self, offset: &Value) -> Option<std::result::Result<bool, Thrown>> {
        let index = usize::try_from(ops::to_int(offset));
        Some(Ok(index.is_ok_and(|index| index < self.len())))
    }

    /// Only `$list[] = $exception`.
    fn offset_set(
        &self,
        offset: Option<&Value>,
        value: Value,
    ) -> Option<std::result::Result<(), Thrown>> {
        let Value::Object(exception) = value else {
            return None;
        };
        if offset.is_some_and(|offset| !offset.is_null()) {
            return None;
        }
        self.push(Error::php(Thrown::from_object(exception)));
        Some(Ok(()))
    }

    fn php_count(&self) -> Option<std::result::Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.len()).unwrap_or(i64::MAX)))
    }

    fn traverse(&self) -> Option<std::result::Result<Vec<(Value, Value)>, Thrown>> {
        let errors = self.errors().into_iter().map(ErrorObject::value);
        Some(Ok((0..).map(Value::Int).zip(errors).collect()))
    }
}

/// The collector under `key` in `context`, if one is set.
pub fn collector(context: &Context, key: &str) -> Option<Arc<ErrorCollector>> {
    let Some(Value::Object(object)) = context.get_str(key) else {
        return None;
    };
    let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
    any.downcast::<ErrorCollector>().ok()
}

/// Whether the context limits the collected errors, and they are that many.
pub fn has_enough_errors(context: &Context) -> bool {
    let count = |key| collector(context, key).map_or(0, |c| c.len());
    php::non_null(context, MAX_COLLECTED_DENORMALIZATION_ERRORS).is_some_and(|max| {
        let collected =
            count(NOT_NORMALIZABLE_VALUE_EXCEPTIONS) + count(EXTRA_ATTRIBUTES_EXCEPTIONS);
        i64::try_from(collected).unwrap_or(i64::MAX)
            >= php2rs_compatibility_tools::value::ops::to_int(max)
    })
}

/// `$context[$key][] = $error` when the context collects under `key`;
/// `Err($error)` when it does not.
pub fn collect(context: &Context, key: &str, error: Error) -> Result<()> {
    match collector(context, key) {
        Some(collector) => {
            collector.push(error);
            Ok(())
        }
        None => Err(error),
    }
}

/// The state of an `AbstractNormalizer`.
pub struct AbstractNormalizer {
    pub class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
    pub name_converter: Option<Arc<dyn NameConverterInterface>>,
    pub default_context: PhpArray,
    /// `$this->serializer` (`SerializerAwareTrait`).
    pub serializer: LinkSlot,
}

impl fmt::Debug for AbstractNormalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbstractNormalizer")
            .field("default_context", &self.default_context)
            .finish_non_exhaustive()
    }
}

impl AbstractNormalizer {
    /// `parent::__construct($classMetadataFactory, $nameConverter,
    /// $defaultContext)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for callbacks that are not callable.
    pub fn new(
        class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
        name_converter: Option<Arc<dyn NameConverterInterface>>,
        default_context: &PhpArray,
    ) -> Result<Self> {
        let mut defaults = PhpArray::new();
        defaults.insert(ALLOW_EXTRA_ATTRIBUTES, Value::Bool(true));
        defaults.insert(CIRCULAR_REFERENCE_HANDLER, Value::Null);
        defaults.insert(CIRCULAR_REFERENCE_LIMIT, Value::Int(1));
        defaults.insert(IGNORED_ATTRIBUTES, Value::Array(PhpArray::new()));
        let default_context = crate::mapping::array_merge(&defaults, default_context);
        validate_callback_context(&default_context, "default")?;
        if let Some(handler) = php::non_null(&default_context, CIRCULAR_REFERENCE_HANDLER)
            && !php::is_callable(handler)
        {
            return Err(Error::invalid_argument(format!(
                "Invalid callback found in the \"{CIRCULAR_REFERENCE_HANDLER}\" default context option."
            )));
        }
        Ok(Self {
            class_metadata_factory,
            name_converter,
            default_context,
            serializer: LinkSlot::new(),
        })
    }

    /// `$context[$key] ?? $this->defaultContext[$key] ?? null`.
    pub fn option<'a>(&'a self, context: &'a Context, key: &str) -> Option<&'a Value> {
        php::option(context, &self.default_context, key)
    }

    /// `(bool) ($context[$key] ?? $this->defaultContext[$key] ?? $fallback)`.
    pub fn flag(&self, context: &Context, key: &str, fallback: bool) -> bool {
        php::flag(context, &self.default_context, key, fallback)
    }

    /// `isCircularReference($object, $context)`.
    pub fn is_circular_reference(&self, object: &Object, context: &mut Context) -> bool {
        let object_id = Key::Int(object_id(object));
        let limit = self
            .option(context, CIRCULAR_REFERENCE_LIMIT)
            .map_or(1, php2rs_compatibility_tools::value::ops::to_int);
        let mut counters = match context.get_str(CIRCULAR_REFERENCE_LIMIT_COUNTERS) {
            Some(Value::Array(counters)) => counters.clone(),
            _ => PhpArray::new(),
        };
        let circular = match counters.get(&object_id) {
            Some(count) if !matches!(count, Value::Null) => {
                let count = php2rs_compatibility_tools::value::ops::to_int(count);
                if count >= limit {
                    counters.remove(&object_id);
                    true
                } else {
                    counters.insert(object_id, Value::Int(count + 1));
                    false
                }
            }
            _ => {
                counters.insert(object_id, Value::Int(1));
                false
            }
        };
        context.insert(CIRCULAR_REFERENCE_LIMIT_COUNTERS, Value::Array(counters));
        circular
    }

    /// `handleCircularReference($object, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `CircularReferenceException` without a handler, and what the
    /// handler throws.
    pub fn handle_circular_reference(
        &self,
        object: &Object,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        if let Some(handler) = self.option(context, CIRCULAR_REFERENCE_HANDLER)
            && handler.is_truthy()
        {
            return php::call(
                handler,
                &[
                    Value::Object(object.clone()),
                    format.map_or(Value::Null, Value::from),
                    Value::Array(context.clone()),
                ],
            )
            .map_err(Error::php);
        }
        Err(Error::new(
            Class::CircularReference,
            format!(
                "A circular reference has been detected when serializing the object of class \"{}\" (configured limit: {}).",
                Value::Object(object.clone()).debug_type(),
                self.option(context, CIRCULAR_REFERENCE_LIMIT)
                    .map_or(1, php2rs_compatibility_tools::value::ops::to_int)
            ),
        ))
    }

    /// `getGroups($context)`: the groups as strings.
    pub fn get_groups(&self, context: &Context) -> Vec<String> {
        self.groups_option(context, GROUPS)
    }

    /// `getIgnoredGroups($context)`: the groups as strings.
    pub fn get_ignored_groups(&self, context: &Context) -> Vec<String> {
        self.groups_option(context, IGNORED_GROUPS)
    }

    fn groups_option(&self, context: &Context, key: &str) -> Vec<String> {
        match self.option(context, key) {
            None => Vec::new(),
            Some(Value::Array(groups)) => groups
                .values()
                .filter_map(|g| g.to_php_string().map(|s| s.to_string_lossy().into_owned()))
                .collect(),
            Some(scalar) => scalar
                .to_php_string()
                .map_or_default(|s| vec![s.to_string_lossy().into_owned()]),
        }
    }

    /// `AbstractNormalizer::isAllowedAttribute()`: not ignored, and listed
    /// when the context lists attributes.
    pub fn is_allowed_attribute(&self, attribute: &str, context: &Context) -> bool {
        let ignored = self
            .option(context, IGNORED_ATTRIBUTES)
            .cloned()
            .unwrap_or(Value::Null);
        if php::in_array(attribute, &ignored) {
            return false;
        }
        let attributes = self.option(context, ATTRIBUTES);
        if let Some(Value::Array(attributes)) = attributes {
            if attributes
                .get(&Key::from(attribute))
                .is_some_and(|v| !matches!(v, Value::Null))
            {
                // Nested attributes
                return true;
            }
            return php::in_array(attribute, &Value::Array(attributes.clone()));
        }
        true
    }

    /// `applyCallbacks($value, $object, $attribute, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the callback throws.
    pub fn apply_callbacks(
        &self,
        value: Value,
        object: ClassOrObject<'_>,
        attribute: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let callback = callback_for(context, attribute)
            .or_else(|| callback_for(&self.default_context, attribute));
        let Some(callback) = callback.filter(Value::is_truthy) else {
            return Ok(value);
        };
        let object = match object {
            ClassOrObject::Object(o) => Value::Object(o.clone()),
            ClassOrObject::Class(c) => Value::from(c),
        };
        php::call(
            &callback,
            &[
                value,
                object,
                Value::from(attribute),
                format.map_or(Value::Null, Value::from),
                Value::Array(context.clone()),
            ],
        )
        .map_err(Error::php)
    }

    /// `getAttributeMetadata($objectOrClass, $attribute)`.
    ///
    /// # Errors
    ///
    /// What the metadata factory throws.
    pub fn get_attribute_metadata(
        &self,
        object_or_class: ClassOrObject<'_>,
        attribute: &str,
    ) -> Result<Option<AttributeMetadata>> {
        let Some(factory) = &self.class_metadata_factory else {
            return Ok(None);
        };
        Ok(factory
            .get_metadata_for(object_or_class)?
            .attribute(attribute)
            .cloned())
    }

    /// `getAttributeNormalizationContext($object, $attribute, $context)`.
    ///
    /// # Errors
    ///
    /// What the metadata factory throws.
    pub fn get_attribute_normalization_context(
        &self,
        object: &Object,
        attribute: &str,
        context: &Context,
    ) -> Result<Context> {
        let Some(metadata) =
            self.get_attribute_metadata(ClassOrObject::Object(object), attribute)?
        else {
            return Ok(context.clone());
        };
        Ok(crate::mapping::array_merge(
            context,
            &metadata.get_normalization_context_for_groups(&self.get_groups(context)),
        ))
    }

    /// `getAttributeDenormalizationContext($class, $attribute, $context)`.
    ///
    /// # Errors
    ///
    /// What the metadata factory throws.
    pub fn get_attribute_denormalization_context(
        &self,
        class: &str,
        attribute: &str,
        context: &Context,
    ) -> Result<Context> {
        let mut context = context.clone();
        let path = context
            .get_str("deserialization_path")
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned());
        context.insert(
            "deserialization_path",
            Value::from(PropertyPath::append(&path, attribute)),
        );
        let Some(metadata) = self.get_attribute_metadata(ClassOrObject::Class(class), attribute)?
        else {
            return Ok(context);
        };
        let groups = self.get_groups(&context);
        Ok(crate::mapping::array_merge(
            &context,
            &metadata.get_denormalization_context_for_groups(&groups),
        ))
    }
}

/// `$context[self::CALLBACKS][$attribute] ?? null`.
fn callback_for(context: &Context, attribute: &str) -> Option<Value> {
    match context.get_str(CALLBACKS) {
        Some(Value::Array(callbacks)) => callbacks
            .get(&Key::from(attribute))
            .filter(|v| !matches!(v, Value::Null))
            .cloned(),
        _ => None,
    }
}

/// `spl_object_id($object)`: the identity of the instance while it lives.
pub fn object_id(object: &Object) -> i64 {
    let address = Arc::as_ptr(object).cast::<()>() as usize;
    i64::try_from(address).unwrap_or(i64::MAX)
}

/// `validateCallbackContext($context, $contextType)`.
///
/// # Errors
///
/// `InvalidArgumentException` when the callbacks are not an array of
/// callables.
pub fn validate_callback_context(context: &Context, context_type: &str) -> Result<()> {
    let Some(callbacks) = php::non_null(context, CALLBACKS) else {
        return Ok(());
    };
    let suffix = if context_type.is_empty() {
        String::new()
    } else {
        format!(" {context_type}")
    };
    let Value::Array(callbacks) = callbacks else {
        return Err(Error::invalid_argument(format!(
            "The \"{CALLBACKS}\"{suffix} context option must be an array of callables."
        )));
    };
    for (attribute, callback) in callbacks.iter() {
        if !php::is_callable(callback) {
            return Err(Error::invalid_argument(format!(
                "Invalid callback found for attribute \"{}\" in the \"{CALLBACKS}\"{suffix} context option.",
                crate::attribute::key_string(attribute)
            )));
        }
    }
    Ok(())
}

/// What `getAllowedAttributes()` returns: `None` for `false` (every
/// attribute is allowed), else the allowed attributes.
pub type AllowedAttributes = Option<Vec<AttributeMetadata>>;

/// The names of allowed attributes (`$attributesAsString`).
pub fn names(allowed: &AllowedAttributes) -> Option<Vec<String>> {
    allowed
        .as_ref()
        .map(|list| list.iter().map(|m| m.get_name().to_owned()).collect())
}

/// The methods of `AbstractNormalizer` that a subclass overrides, with
/// the defaults upstream gives them.
pub trait NormalizerBehavior: Send + Sync {
    /// The normalizer's state.
    fn abstract_normalizer(&self) -> &AbstractNormalizer;

    /// `static::class`.
    fn static_class(&self) -> &str;

    /// `isAllowedAttribute($classOrObject, $attribute, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the checks throw.
    fn is_allowed_attribute(
        &self,
        class_or_object: ClassOrObject<'_>,
        attribute: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let _ = (class_or_object, format);
        Ok(self
            .abstract_normalizer()
            .is_allowed_attribute(attribute, context))
    }

    /// `getAllowedAttributes($classOrObject, $context)`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a metadata factory when extra attributes
    /// are not allowed, and what the metadata factory throws.
    fn get_allowed_attributes(
        &self,
        class_or_object: ClassOrObject<'_>,
        context: &Context,
    ) -> Result<AllowedAttributes> {
        get_allowed_attributes(self, class_or_object, context)
    }

    /// `prepareForDenormalization($data)`: `(array) $data`.
    ///
    /// # Errors
    ///
    /// What a subclass's preparation throws.
    fn prepare_for_denormalization(&self, data: &Value) -> Result<PhpArray> {
        Ok(to_array(data))
    }

    /// `getConstructor($data, $class, $context, $reflectionClass,
    /// $allowedAttributes)`.
    ///
    /// # Errors
    ///
    /// What a subclass's lookup throws.
    fn get_constructor(
        &self,
        data: &mut PhpArray,
        class: &str,
        context: &mut Context,
        reflection_class: &ClassInfo,
        allowed_attributes: &AllowedAttributes,
    ) -> Result<Option<MethodInfo>> {
        let _ = (data, class, context, allowed_attributes);
        Ok(reflection_class.constructor().cloned())
    }

    /// `instantiateObject($data, $class, $context, $reflectionClass,
    /// $allowedAttributes, $format)`.
    ///
    /// # Errors
    ///
    /// `MissingConstructorArgumentsException`, `RuntimeException`,
    /// `NotNormalizableValueException`, and what the constructor throws.
    fn instantiate_object(
        &self,
        data: &mut PhpArray,
        class: &str,
        context: &mut Context,
        reflection_class: &ClassInfo,
        allowed_attributes: &AllowedAttributes,
        format: Option<&str>,
    ) -> Result<Object> {
        instantiate_object(
            self,
            data,
            class,
            context,
            reflection_class,
            allowed_attributes,
            format,
        )
    }

    /// `denormalizeParameter($class, $parameter, $parameterName,
    /// $parameterData, $context, $format)`.
    ///
    /// # Errors
    ///
    /// What denormalizing the argument throws.
    fn denormalize_parameter(
        &self,
        class: &ClassInfo,
        parameter: &ParameterInfo,
        parameter_name: &str,
        parameter_data: Value,
        context: &Context,
        format: Option<&str>,
    ) -> Result<Value> {
        denormalize_parameter(
            self,
            class,
            parameter,
            parameter_name,
            parameter_data,
            context,
            format,
        )
    }

    /// `createChildContext($parentContext, $attribute, $format)`.
    ///
    /// # Errors
    ///
    /// What a subclass's computation throws.
    fn create_child_context(
        &self,
        parent_context: &Context,
        attribute: &str,
        format: Option<&str>,
    ) -> Result<Context> {
        let _ = format;
        Ok(create_child_context(
            self.abstract_normalizer(),
            parent_context,
            attribute,
        ))
    }
}

/// `(array) $data`.
pub fn to_array(data: &Value) -> PhpArray {
    match data {
        Value::Array(array) => array.clone(),
        Value::Null => PhpArray::new(),
        Value::Object(object) => object.properties(),
        scalar => PhpArray::list([scalar.clone()]),
    }
}

/// `AbstractNormalizer::createChildContext()`.
pub fn create_child_context(
    base: &AbstractNormalizer,
    parent_context: &Context,
    attribute: &str,
) -> Context {
    let mut context = parent_context.clone();
    let nested = match base.option(parent_context, ATTRIBUTES) {
        Some(Value::Array(attributes)) => attributes
            .get(&Key::from(attribute))
            .filter(|v| !matches!(v, Value::Null))
            .cloned(),
        _ => None,
    };
    match nested {
        Some(nested) => context.insert(ATTRIBUTES, nested),
        None => context.unset(ATTRIBUTES),
    }
    context
}

/// `AbstractNormalizer::getAllowedAttributes()`.
///
/// # Errors
///
/// `LogicException` without a metadata factory when extra attributes are
/// not allowed, and what the metadata factory throws.
pub fn get_allowed_attributes<B: NormalizerBehavior + ?Sized>(
    this: &B,
    class_or_object: ClassOrObject<'_>,
    context: &Context,
) -> Result<AllowedAttributes> {
    let base = this.abstract_normalizer();
    let allow_extra_attributes = base.flag(context, ALLOW_EXTRA_ATTRIBUTES, false);
    let Some(factory) = &base.class_metadata_factory else {
        if !allow_extra_attributes {
            return Err(Error::logic(format!(
                "A class metadata factory must be provided in the constructor when setting \"{ALLOW_EXTRA_ATTRIBUTES}\" to false."
            )));
        }
        return Ok(None);
    };
    let class_metadata = factory.get_metadata_for(class_or_object)?;
    let class = class_metadata.get_name();
    let enable_default_groups = base.flag(context, ENABLE_DEFAULT_GROUPS, false);
    let ignored_groups = base.get_ignored_groups(context);
    let default_groups = default_groups(class);
    let groups = with_default_groups(
        base.get_groups(context),
        enable_default_groups,
        &default_groups,
    );
    let mut allowed_attributes = Vec::new();
    let mut ignore_used = false;
    for attribute_metadata in class_metadata.get_attributes_metadata() {
        let ignore = attribute_metadata.is_ignored();
        if ignore {
            ignore_used = true;
        }
        // If you update these checks, update accordingly the one in Symfony\Component\PropertyInfo\Extractor\SerializerExtractor::getProperties()
        if ignore
            || !this.is_allowed_attribute(
                class_or_object,
                attribute_metadata.get_name(),
                None,
                context,
            )?
        {
            continue;
        }

        let mut attribute_groups = attribute_metadata.get_groups();
        if attribute_groups.is_empty() && enable_default_groups {
            attribute_groups = &default_groups;
        }

        // the synthesized groups count for exclusion too: ignoring "Default" excludes ungrouped attributes
        if attribute_groups.iter().any(|g| ignored_groups.contains(g)) {
            continue;
        }

        if groups.is_empty()
            || groups.iter().any(|g| g == "*")
            || attribute_groups.iter().any(|g| groups.contains(g))
        {
            allowed_attributes.push(attribute_metadata.clone());
        }
    }
    // returning false means "no restriction", which would defeat the exclusion
    if !ignore_used && ignored_groups.is_empty() && allow_extra_attributes {
        if groups.is_empty() {
            return Ok(None);
        }
        if allowed_attributes.is_empty() && groups.iter().any(|g| g == "*") {
            return Ok(None);
        }
    }
    Ok(Some(allowed_attributes))
}

/// The groups of an attribute without explicit groups when
/// [`ENABLE_DEFAULT_GROUPS`] is set: `Default` and the short name of the
/// class.
pub(crate) fn default_groups(class: &str) -> [String; 2] {
    [
        "Default".to_owned(),
        class.rsplit('\\').next().unwrap_or(class).to_owned(),
    ]
}

/// `groups`, with both default groups as soon as one of them is
/// requested when they are enabled.
pub(crate) fn with_default_groups(
    mut groups: Vec<String>,
    enable_default_groups: bool,
    default_groups: &[String; 2],
) -> Vec<String> {
    if enable_default_groups && default_groups.iter().any(|g| groups.contains(g)) {
        groups.extend_from_slice(default_groups);
    }
    groups
}

/// `(string) $reflectionType` of each member of a union, else of the
/// type, else `unknown`.
fn parameter_types(parameter: &ParameterInfo) -> Vec<String> {
    match &parameter.ty {
        Some(ty @ Type::Union(members)) if php::named_type(ty).is_none() => {
            members.iter().map(ToString::to_string).collect()
        }
        Some(ty) => vec![ty.to_string()],
        None => vec!["unknown".to_owned()],
    }
}

/// `$constructorParameter->allowsNull()`: untyped, `mixed`, or nullable.
pub fn allows_null(parameter: &ParameterInfo) -> bool {
    parameter.ty.as_ref().is_none_or(Type::allows_null)
}

/// `AbstractNormalizer::instantiateObject()`.
///
/// # Errors
///
/// `MissingConstructorArgumentsException`, `RuntimeException`,
/// `NotNormalizableValueException`, and what the constructor throws.
#[expect(clippy::too_many_lines, reason = "upstream's method")]
pub fn instantiate_object<B: NormalizerBehavior + ?Sized>(
    this: &B,
    data: &mut PhpArray,
    class: &str,
    context: &mut Context,
    reflection_class: &ClassInfo,
    allowed_attributes: &AllowedAttributes,
    format: Option<&str>,
) -> Result<Object> {
    let base = this.abstract_normalizer();
    if let Some(object) = extract_object_to_populate(class, context, Some(OBJECT_TO_POPULATE)) {
        context.unset(OBJECT_TO_POPULATE);
        return Ok(object);
    }
    // clean up even if no match
    context.unset(OBJECT_TO_POPULATE);

    if php::is_a(class, "SplFileInfo") {
        // data would choose the file the object points at
        let path = php::non_null(context, "deserialization_path")
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned());
        let data = Value::Array(data.clone());
        return Err(Error::for_unexpected_data_type(
            format!(
                "Data expected to be an instance of \"{class}\" (\"{}\" given).",
                data.debug_type()
            ),
            &data,
            &[class],
            path.as_deref(),
            true,
        ));
    }

    let allowed_names = names(allowed_attributes);
    let constructor =
        this.get_constructor(data, class, context, reflection_class, allowed_attributes)?;
    if let Some(constructor) = constructor {
        if constructor.visibility
            != php2rs_compatibility_tools::value::reflection::Visibility::Public
        {
            return php::new_instance_without_constructor(class).map_err(Error::php);
        }
        let mut missing_constructor_arguments = Vec::new();
        let mut params = PhpArray::new();
        let mut unset_keys: Vec<String> = Vec::new();
        let errors = collector(context, NOT_NORMALIZABLE_VALUE_EXCEPTIONS);
        let collected_error_count_before_constructor = errors.as_ref().map_or(0, |c| c.len());
        let skip_invalid_attributes = base.flag(context, SKIP_INVALID_ATTRIBUTES, false);
        let mut denormalized_arguments = PhpArray::new();
        let mut failed_arguments: Vec<String> = Vec::new();
        let mut has_invalid_argument = false;
        for constructor_parameter in &constructor.parameters {
            if has_enough_errors(context) {
                return php::new_instance_without_constructor(class).map_err(Error::php);
            }
            let param_name = constructor_parameter.name.as_str();
            let attribute_context =
                base.get_attribute_denormalization_context(class, param_name, context)?;
            let key = match &base.name_converter {
                Some(converter) => converter.normalize(param_name, Some(class), format, context)?,
                None => param_name.to_owned(),
            };
            let allowed = allowed_names
                .as_ref()
                .is_none_or(|names| names.iter().any(|n| n == param_name));
            let ignored = !this.is_allowed_attribute(
                ClassOrObject::Class(class),
                param_name,
                format,
                context,
            )?;
            let data_key = Key::from(key.as_str());
            let provided = allowed && !ignored && data.contains_key(&data_key);

            if constructor_parameter.kind == ParameterKind::Variadic {
                if provided {
                    let Some(Value::Array(variadic)) = data.get(&data_key).cloned() else {
                        return Err(Error::runtime(format!(
                            "Cannot create an instance of \"{class}\" from serialized data because the variadic parameter \"{param_name}\" can only accept an array."
                        )));
                    };
                    let mut variadic_parameters = PhpArray::new();
                    for (parameter_key, parameter_data) in variadic.iter() {
                        if has_enough_errors(context) {
                            // the errors collected so far are reported without denormalizing the remaining items
                            break;
                        }
                        match this.denormalize_parameter(
                            reflection_class,
                            constructor_parameter,
                            param_name,
                            parameter_data.clone(),
                            &attribute_context,
                            format,
                        ) {
                            Ok(value) => variadic_parameters.insert(parameter_key.clone(), value),
                            Err(exception) if is_not_normalizable(&exception) => {
                                if skip_invalid_attributes {
                                    continue;
                                }
                                collect(context, NOT_NORMALIZABLE_VALUE_EXCEPTIONS, exception)?;
                                has_invalid_argument = true;
                            }
                            Err(error) => return Err(error),
                        }
                    }
                    let values: Vec<Value> = params.values().cloned().collect();
                    params =
                        crate::mapping::array_merge(&PhpArray::list(values), &variadic_parameters);
                    denormalized_arguments.insert(key.as_str(), Value::Array(variadic_parameters));
                    unset_keys.push(key);
                }

                continue;
            }

            if provided {
                let parameter_data = data.get(&data_key).cloned().unwrap_or_default();
                if matches!(parameter_data, Value::Null) && allows_null(constructor_parameter) {
                    params.insert(param_name, Value::Null);
                    unset_keys.push(key);
                    continue;
                }

                unset_keys.push(key.clone());
                let mut skipped = false;

                match this.denormalize_parameter(
                    reflection_class,
                    constructor_parameter,
                    param_name,
                    parameter_data,
                    &attribute_context,
                    format,
                ) {
                    Ok(value) => {
                        denormalized_arguments.insert(key.as_str(), value.clone());
                        params.insert(param_name, value);
                    }
                    Err(exception) if is_not_normalizable(&exception) => {
                        failed_arguments.push(key.clone());
                        if skip_invalid_attributes {
                            skipped = true;
                        } else {
                            collect(context, NOT_NORMALIZABLE_VALUE_EXCEPTIONS, exception)?;
                            has_invalid_argument = true;
                        }
                    }
                    Err(error) => return Err(error),
                }

                if !skipped {
                    continue;
                }
            }

            if let Some(value) = default_constructor_argument(context, class, &key) {
                params.insert(param_name, value);
            } else if let Some(value) =
                default_constructor_argument(&base.default_context, class, &key)
            {
                params.insert(param_name, value);
            } else if constructor_parameter.kind == ParameterKind::Optional {
                params.insert(
                    param_name,
                    constructor_parameter.default.clone().unwrap_or(Value::Null),
                );
            } else if !base.flag(context, REQUIRE_ALL_PROPERTIES, false)
                && constructor_parameter
                    .ty
                    .as_ref()
                    .is_some_and(Type::allows_null)
            {
                params.insert(param_name, Value::Null);
            } else {
                let Some(errors) = &errors else {
                    missing_constructor_arguments.push(param_name.to_owned());
                    continue;
                };
                let types = parameter_types(constructor_parameter);
                let types: Vec<&str> = types.iter().map(String::as_str).collect();
                let path = attribute_context
                    .get_str("deserialization_path")
                    .and_then(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned());
                errors.push(Error::for_unexpected_data_type(
                    format!(
                        "Failed to create object because the class misses the \"{param_name}\" property."
                    ),
                    &Value::Null,
                    &types,
                    path.as_deref(),
                    true,
                ));
            }
        }
        if !missing_constructor_arguments.is_empty() {
            return Err(Error::missing_constructor_arguments(
                format!(
                    "Cannot create an instance of \"{class}\" from serialized data because its constructor requires the following parameters to be present : \"${}\".",
                    missing_constructor_arguments.join("\", \"$")
                ),
                missing_constructor_arguments,
                Some(class.to_owned()),
            ));
        }
        if has_invalid_argument {
            // the raw value of an invalid argument must not reach the constructor, where PHP could coerce it
            // the object normalizer sets the valid arguments without denormalizing them again
            context.insert(
                DENORMALIZED_CONSTRUCTOR_ARGUMENTS,
                Value::Array(denormalized_arguments),
            );

            // the errors of these values are collected already
            for key in &failed_arguments {
                data.unset(key);
            }

            return php::new_instance_without_constructor(class).map_err(Error::php);
        }
        if !constructor.name.eq_ignore_ascii_case("__construct") {
            let instance = call_static_constructor(reflection_class, &constructor, &params)?;
            // do not set a parameter that has been set in the constructor
            for key in &unset_keys {
                data.unset(key);
            }
            return Ok(instance);
        }
        match php::new_instance_args(class, &params) {
            Ok(instance) => {
                // do not set a parameter that has been set in the constructor
                for key in &unset_keys {
                    data.unset(key);
                }
                return Ok(instance);
            }
            Err(thrown) if is_type_error(&thrown) => {
                let Some(errors) = &errors else {
                    return Err(Error::php(thrown));
                };
                // Only report the TypeError when no constructor-argument error was collected for
                // this instantiation. When the loop above already recorded missing or invalid
                // arguments, the TypeError is a downstream consequence of those errors and would
                // just duplicate the report.
                if errors.len() == collected_error_count_before_constructor {
                    let path = context
                        .get_str("deserialization_path")
                        .and_then(Value::to_php_string)
                        .map(|s| s.to_string_lossy().into_owned());
                    errors.push(
                        Error::for_unexpected_data_type(
                            format!(
                                "Failed to create an instance of \"{class}\" from constructor: {}",
                                thrown.message.to_string_lossy()
                            ),
                            &Value::Null,
                            &["unknown"],
                            path.as_deref(),
                            false,
                        )
                        .with_previous(Error::php(thrown)),
                    );
                }
                // the object normalizer sets these values without denormalizing them again
                context.insert(
                    DENORMALIZED_CONSTRUCTOR_ARGUMENTS,
                    Value::Array(denormalized_arguments),
                );

                // the errors of these values are collected already
                for key in &failed_arguments {
                    data.unset(key);
                }

                return php::new_instance_without_constructor(class).map_err(Error::php);
            }
            Err(thrown) => return Err(Error::php(thrown)),
        }
    }
    if !php::is_instantiable(class) {
        let path = context
            .get_str("deserialization_path")
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned());
        return Err(Error::for_unexpected_data_type(
            format!("Failed to create object because the class \"{class}\" is not instantiable."),
            &Value::Array(data.clone()),
            &["unknown"],
            path.as_deref(),
            false,
        ));
    }
    php::new_instance(class).map_err(Error::php)
}

/// `$e instanceof \TypeError`.
fn is_type_error(thrown: &Thrown) -> bool {
    matches!(thrown.class.as_str(), "TypeError" | "ArgumentCountError")
}

/// `$e instanceof NotNormalizableValueException`.
pub fn is_not_normalizable(error: &Error) -> bool {
    matches!(error.class, Class::NotNormalizableValue(_))
}

/// `$context[DEFAULT_CONSTRUCTOR_ARGUMENTS][$class][$key]` when the key
/// exists (`array_key_exists`, null included).
fn default_constructor_argument(context: &Context, class: &str, key: &str) -> Option<Value> {
    let Some(Value::Array(by_class)) = context.get_str(DEFAULT_CONSTRUCTOR_ARGUMENTS) else {
        return None;
    };
    let Some(Value::Array(arguments)) = by_class.get(&Key::from(class)) else {
        return None;
    };
    arguments.get(&Key::from(key)).cloned()
}

/// `$constructor->invokeArgs(null, $params)` for a static factory method
/// that `getConstructor()` returned.
fn call_static_constructor(
    reflection_class: &ClassInfo,
    constructor: &MethodInfo,
    params: &PhpArray,
) -> Result<Object> {
    let instance =
        php::call_static(&reflection_class.name, &constructor.name, params).map_err(Error::php)?;
    match instance {
        Value::Object(object) => Ok(object),
        other => Err(Error::php(Thrown::new(
            "TypeError",
            format!(
                "{}::instantiateObject(): Return value must be of type object, {} returned",
                reflection_class.name,
                other.debug_type()
            ),
            0,
        ))),
    }
}

/// `AbstractNormalizer::denormalizeParameter()`.
///
/// # Errors
///
/// `LogicException`, `RuntimeException`, and what denormalizing the
/// argument throws.
pub fn denormalize_parameter<B: NormalizerBehavior + ?Sized>(
    this: &B,
    class: &ClassInfo,
    parameter: &ParameterInfo,
    parameter_name: &str,
    parameter_data: Value,
    context: &Context,
    format: Option<&str>,
) -> Result<Value> {
    let base = this.abstract_normalizer();
    let mut parameter_data = parameter_data;
    if let Some(parameter_class) = parameter.ty.as_ref().and_then(php::named_type)
        && !is_builtin(parameter_class)
    {
        if !php::class_exists(parameter_class) && !php::interface_exists(parameter_class) {
            return Err(Error::runtime(format!(
                "Could not determine the class of the parameter \"{parameter_name}\"."
            ))
            .with_previous(Error::php(Thrown::new(
                "ReflectionException",
                format!("Class \"{parameter_class}\" does not exist"),
                -1,
            ))));
        }
        let serializer = base.serializer.get();
        let Some(denormalizer) = serializer.as_ref().and_then(|s| s.as_denormalizer()) else {
            return Err(Error::logic(format!(
                "Cannot create an instance of \"{parameter_class}\" from serialized data because the serializer inject in \"{}\" is not a denormalizer.",
                this.static_class()
            )));
        };
        let child_context = this.create_child_context(context, parameter_name, format)?;
        match denormalizer.denormalize(parameter_data, parameter_class, format, &child_context) {
            Ok(value) => parameter_data = value,
            Err(error) if matches!(error.class, Class::MissingConstructorArguments { .. }) => {
                if !allows_null(parameter) {
                    return Err(error);
                }
                return Ok(Value::Null);
            }
            Err(error) => return Err(error),
        }
    }
    let parameter_data = base.apply_callbacks(
        parameter_data,
        ClassOrObject::Class(&class.name),
        parameter_name,
        format,
        context,
    )?;
    Ok(apply_filter_bool(parameter, parameter_data, context))
}

/// `ReflectionNamedType::isBuiltin()` of a type name.
pub fn is_builtin(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "int"
            | "float"
            | "string"
            | "bool"
            | "array"
            | "mixed"
            | "callable"
            | "iterable"
            | "object"
            | "null"
            | "false"
            | "true"
            | "void"
            | "never"
    )
}

/// `applyFilterBool($parameter, $value, $context)`.
pub fn apply_filter_bool(parameter: &ParameterInfo, value: Value, context: &Context) -> Value {
    if !context.get_str(FILTER_BOOL).is_some_and(Value::is_truthy) {
        return value;
    }
    if parameter.ty.as_ref().and_then(php::named_type) != Some("bool") {
        return value;
    }
    php::filter_bool(&value).map_or(value, Value::Bool)
}

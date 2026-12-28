//! Port of Symfony\Component\Serializer\Normalizer\PropertyNormalizer.php:
//! normalizes an object through its properties, read and written by
//! reflection (whatever their visibility, as the `normalize_visibility`
//! flags allow).
//!
//! Reflection reads the class table ([`php::class_info`]), or the class
//! description the object gives; the values are those of the object's
//! property store.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/PropertyNormalizer.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::types::{self, Scope};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, ParameterInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use symfony_property_info::PropertyTypeExtractor;

use super::abstract_normalizer::{AbstractNormalizer, AllowedAttributes, NormalizerBehavior};
use super::abstract_object_normalizer::{
    self as object_fns, AbstractObjectNormalizer, ObjectNormalizerBehavior,
};
use super::date_time_zone_normalizer::deserialization_path;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::mapping::ClassDiscriminatorResolverInterface;
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::name_converter::NameConverterInterface;
use crate::{
    ClassOrObject, Context, Link, Result, SerializerAwareInterface, SerializerComponent, php,
};

/// `PropertyNormalizer::NORMALIZE_PUBLIC`.
pub const NORMALIZE_PUBLIC: i64 = 1;
/// `PropertyNormalizer::NORMALIZE_PROTECTED`.
pub const NORMALIZE_PROTECTED: i64 = 2;
/// `PropertyNormalizer::NORMALIZE_PRIVATE`.
pub const NORMALIZE_PRIVATE: i64 = 4;
/// `PropertyNormalizer::NORMALIZE_VISIBILITY`: flag to control whether
/// fields should be output based on visibility.
pub const NORMALIZE_VISIBILITY: &str = "normalize_visibility";

/// `PropertyNormalizer::class`.
pub const CLASS: &str = "Symfony\\Component\\Serializer\\Normalizer\\PropertyNormalizer";

/// The arguments of `new PropertyNormalizer(...)`, all optional.
#[derive(Default)]
pub struct PropertyNormalizerArgs {
    pub class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
    pub name_converter: Option<Arc<dyn NameConverterInterface>>,
    pub property_type_extractor: Option<Arc<dyn PropertyTypeExtractor>>,
    pub class_discriminator_resolver: Option<Arc<dyn ClassDiscriminatorResolverInterface>>,
    /// A callable that gives the class of an object.
    pub object_class_resolver: Option<Value>,
    pub default_context: PhpArray,
}

/// `PropertyNormalizer`.
pub struct PropertyNormalizer {
    inner: AbstractObjectNormalizer,
}

impl fmt::Debug for PropertyNormalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyNormalizer")
            .field("inner", &self.inner)
            .finish()
    }
}

/// `new \ReflectionClass($class)`'s description: the class table's, or
/// the one `object` gives.
pub(crate) fn reflection_class(class: &str, object: Option<&Object>) -> Option<ClassInfo> {
    php::class_info(class).or_else(|| {
        object
            .filter(|o| o.class().eq_ignore_ascii_case(class))
            .and_then(|o| o.class_info().cloned())
    })
}

/// `getReflectionProperty($classOrObject, $attribute)`: the property of
/// the class or of its nearest parent that has it; `None` for PHP's
/// `ReflectionException`.
fn get_reflection_property(
    class_or_object: ClassOrObject<'_>,
    attribute: &str,
) -> Option<PropertyInfo> {
    let object = match class_or_object {
        ClassOrObject::Object(object) => Some(object),
        ClassOrObject::Class(_) => None,
    };
    let info = reflection_class(class_or_object.class(), object)?;
    if let Some(property) = info.get_property(attribute) {
        return Some(property.clone());
    }
    info.parents
        .iter()
        .find_map(|parent| php::class_info(parent)?.get_property(attribute).cloned())
}

/// The value the object holds for `name`: `None` when the property is
/// uninitialized or unset.
pub(crate) fn stored_value(object: &Object, name: &str) -> Option<Value> {
    match object.property_store() {
        Some(store) => store.get(name),
        None => object.properties().get(&name.into()).cloned(),
    }
}

/// `UninitializedPropertyException` of the property accessor.
fn uninitialized(object: &Object, property: &str) -> Error {
    symfony_property_access::Error::new(
        symfony_property_access::Class::UninitializedProperty,
        format!(
            "The property \"{}::${property}\" is not initialized.",
            object.class()
        ),
    )
    .into()
}

/// `$reflectionProperty->setValue($object, $value)`: the declared type
/// coerces the value, or PHP's `TypeError`.
fn set_value(
    object: &Object,
    property: &PropertyInfo,
    value: Value,
) -> std::result::Result<(), Thrown> {
    let value = match &property.ty {
        None => value,
        Some(ty) => {
            let parent =
                php::class_info(&property.class).and_then(|info| info.parent().map(str::to_owned));
            let scope = Scope {
                declaring_class: &property.class,
                parent_class: parent.as_deref(),
                called_class: object.class(),
            };
            match types::coerce(ty, &value, scope) {
                Ok(value) => value,
                Err(Ok(thrown)) => return Err(thrown),
                Err(Err(_)) => {
                    return Err(Thrown::new(
                        "TypeError",
                        format!(
                            "Cannot assign {} to property {}::${} of type {}",
                            value.value_name(),
                            property.class,
                            property.name,
                            ty.for_messages(scope)
                        ),
                        0,
                    ));
                }
            }
        }
    };
    if property.hooks.has_set() {
        return object
            .hook(&property.name, Some(value))
            .unwrap_or(Ok(Value::Null))
            .map(drop);
    }
    match object.property_store() {
        Some(store) => {
            store.set(&property.name, value);
            Ok(())
        }
        None => object
            .set_property(property.name.as_bytes(), value)
            .unwrap_or(Ok(())),
    }
}

/// `$reflectionProperty->getValue($object)`.
pub(crate) fn get_value(
    object: &Object,
    property: &PropertyInfo,
) -> std::result::Result<Value, Thrown> {
    if property.hooks.has_get() {
        return object.hook(&property.name, None).unwrap_or(Ok(Value::Null));
    }
    if let Some(value) = stored_value(object, &property.name) {
        return Ok(value);
    }
    // An unset property: PHP runs `__get()`.
    if object
        .class_info()
        .is_some_and(|info| info.has_method("__get"))
        && let Some(result) = object.call_method("__get", &[Value::from(property.name.as_str())])
    {
        return result;
    }
    Ok(Value::Null)
}

impl PropertyNormalizer {
    /// `new PropertyNormalizer(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for handlers or callbacks in the
    /// default context that are not callable.
    pub fn new(args: PropertyNormalizerArgs) -> Result<Self> {
        let mut default_context = args.default_context;
        if php::non_null(&default_context, NORMALIZE_VISIBILITY).is_none() {
            default_context.insert(
                NORMALIZE_VISIBILITY,
                Value::Int(NORMALIZE_PUBLIC | NORMALIZE_PROTECTED | NORMALIZE_PRIVATE),
            );
        }
        let inner = AbstractObjectNormalizer::new(
            args.class_metadata_factory,
            args.name_converter,
            args.property_type_extractor,
            args.class_discriminator_resolver,
            args.object_class_resolver,
            &default_context,
        )?;
        Ok(Self { inner })
    }

    /// The shared state.
    pub const fn state(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    /// `supports($class)`: checks if the given class has any non-static
    /// property.
    fn supports(&self, class: &str, object: Option<&Object>) -> Result<bool> {
        if let Some(resolver) = &self.inner.class_discriminator_resolver
            && resolver
                .get_mapping_for_mapped_object(ClassOrObject::Class(class))?
                .is_some()
        {
            return Ok(true);
        }

        let Some(info) = reflection_class(class, object) else {
            return Err(Error::php(Thrown::new(
                "ReflectionException",
                format!("Class \"{class}\" does not exist"),
                -1,
            )));
        };

        // We look for at least one non-static property
        if info.properties.iter().any(|p| !p.is_static()) {
            return Ok(true);
        }
        Ok(info.parents.iter().any(|parent| {
            php::class_info(parent).is_some_and(|p| p.properties.iter().any(|p| !p.is_static()))
        }))
    }
}

impl NormalizerBehavior for PropertyNormalizer {
    fn abstract_normalizer(&self) -> &AbstractNormalizer {
        &self.inner.base
    }

    fn static_class(&self) -> &'static str {
        CLASS
    }

    fn is_allowed_attribute(
        &self,
        class_or_object: ClassOrObject<'_>,
        attribute: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let _ = format;
        let base = &self.inner.base;
        if !base.is_allowed_attribute(attribute, context) {
            return Ok(false);
        }

        if object_fns::is_discriminator_type_property(&self.inner, class_or_object, attribute)? {
            return Ok(true);
        }

        let Some(reflection_property) = get_reflection_property(class_or_object, attribute) else {
            return Ok(false);
        };

        if reflection_property.is_static() {
            return Ok(false);
        }

        if reflection_property.is_virtual() {
            let read_attributes =
                php::non_null(context, "_read_attributes").is_none_or(Value::is_truthy);
            let hooked = if read_attributes {
                reflection_property.hooks.has_get()
            } else {
                reflection_property.hooks.has_set()
            };
            if !hooked {
                return Ok(false);
            }
        }

        let normalize_visibility = base
            .option(context, NORMALIZE_VISIBILITY)
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int);

        Ok(match reflection_property.visibility {
            Visibility::Public => NORMALIZE_PUBLIC & normalize_visibility != 0,
            Visibility::Protected => NORMALIZE_PROTECTED & normalize_visibility != 0,
            Visibility::Private => NORMALIZE_PRIVATE & normalize_visibility != 0,
        })
    }

    fn get_allowed_attributes(
        &self,
        class_or_object: ClassOrObject<'_>,
        context: &Context,
    ) -> Result<AllowedAttributes> {
        object_fns::get_allowed_attributes(self, class_or_object, context)
    }

    fn instantiate_object(
        &self,
        data: &mut PhpArray,
        class: &str,
        context: &mut Context,
        reflection_class: &ClassInfo,
        allowed_attributes: &AllowedAttributes,
        format: Option<&str>,
    ) -> Result<Object> {
        object_fns::instantiate_object(
            self,
            data,
            class,
            context,
            reflection_class,
            allowed_attributes,
            format,
        )
    }

    fn denormalize_parameter(
        &self,
        class: &ClassInfo,
        parameter: &ParameterInfo,
        parameter_name: &str,
        parameter_data: Value,
        context: &Context,
        format: Option<&str>,
    ) -> Result<Value> {
        object_fns::denormalize_parameter(
            self,
            class,
            parameter,
            parameter_name,
            parameter_data,
            context,
            format,
        )
    }

    fn create_child_context(
        &self,
        parent_context: &Context,
        attribute: &str,
        format: Option<&str>,
    ) -> Result<Context> {
        Ok(object_fns::create_child_context(
            &self.inner,
            parent_context,
            attribute,
            format,
        ))
    }
}

impl ObjectNormalizerBehavior for PropertyNormalizer {
    fn abstract_object_normalizer(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    fn extract_attributes(
        &self,
        object: &Object,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Vec<String>> {
        let mut attributes: Vec<String> = Vec::new();
        let Some(info) = reflection_class(object.class(), Some(object)) else {
            return Ok(attributes);
        };
        let mut levels = vec![info.clone()];
        levels.extend(
            info.parents
                .iter()
                .filter_map(|parent| php::class_info(parent)),
        );

        for level in &levels {
            for property in &level.properties {
                if !self.is_allowed_attribute(
                    ClassOrObject::Class(&level.name),
                    &property.name,
                    format,
                    context,
                )? {
                    continue;
                }
                // `array_unique($attributes)`
                if !attributes.contains(&property.name) {
                    attributes.push(property.name.clone());
                }
            }
        }

        Ok(attributes)
    }

    fn get_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let _ = (format, context);
        let Some(reflection_property) =
            get_reflection_property(ClassOrObject::Object(object), attribute)
        else {
            return Ok(Value::Null);
        };

        if reflection_property.is_virtual() {
            if reflection_property.hooks.has_get() {
                return get_value(object, &reflection_property).map_err(Error::php);
            }
            return Ok(Value::Null);
        }

        if reflection_property.ty.is_some() {
            if stored_value(object, attribute).is_none() {
                return Err(uninitialized(object, &reflection_property.name));
            }

            return get_value(object, &reflection_property).map_err(Error::php);
        }

        let has_get = object
            .class_info()
            .is_some_and(|info| info.has_method("__get"));
        if !has_get && stored_value(object, attribute).is_none() {
            return Err(uninitialized(object, &reflection_property.name));
        }

        get_value(object, &reflection_property).map_err(Error::php)
    }

    fn set_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        value: Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<()> {
        let _ = format;
        let Some(reflection_property) =
            get_reflection_property(ClassOrObject::Object(object), attribute)
        else {
            return Ok(());
        };

        if reflection_property.is_static() {
            return Ok(());
        }

        if reflection_property.is_virtual() && !reflection_property.hooks.has_set() {
            return Ok(());
        }

        let type_error = |thrown: Thrown, value: &Value| {
            Error::for_unexpected_data_type(
                format!(
                    "Failed to denormalize attribute \"{attribute}\" value for class \"{}\": {}",
                    object.class(),
                    thrown.message
                ),
                value,
                &["unknown"],
                deserialization_path(context).as_deref(),
                false,
            )
            .with_previous(Error::php(thrown))
        };

        if !reflection_property.is_readonly() || stored_value(object, attribute).is_none() {
            return match set_value(object, &reflection_property, value.clone()) {
                Ok(()) => Ok(()),
                Err(thrown) if php::is_a(&thrown.class, "TypeError") => {
                    Err(type_error(thrown, &value))
                }
                Err(thrown) => Err(Error::php(thrown)),
            };
        }

        if !get_value(object, &reflection_property)
            .map_err(Error::php)?
            .identical(&value)
        {
            return Err(Error::logic(format!(
                "Attempting to change readonly property \"{}\"::${}.",
                object.class(),
                reflection_property.name
            )));
        }
        Ok(())
    }
}

impl SupportedTypesInterface for PropertyNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![("object".to_owned(), Some(true))]
    }
}

impl NormalizerInterface for PropertyNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        object_fns::normalize(self, data, format, context)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let _ = (format, context);
        if !object_fns::supports_normalization(data) {
            return Ok(false);
        }
        let Value::Object(object) = data else {
            return Ok(false);
        };
        self.supports(object.class(), Some(object))
    }
}

impl DenormalizerInterface for PropertyNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        object_fns::denormalize(self, data, ty, format, context)
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let _ = (data, format, context);
        Ok(object_fns::supports_denormalization(self, ty)? && self.supports(ty, None)?)
    }
}

impl SerializerAwareInterface for PropertyNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.inner.base.serializer.set(serializer);
    }
}

impl SerializerComponent for PropertyNormalizer {
    fn as_resettable(&self) -> Option<&AbstractObjectNormalizer> {
        Some(&self.inner)
    }

    fn default_context(&self) -> Option<PhpArray> {
        Some(self.inner.base.default_context.clone())
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}

//! Port of Symfony\Component\Serializer\Normalizer\GetSetMethodNormalizer.php:
//! normalizes an object through its getters (`get*`, `is*`, `has*`,
//! `can*`) and denormalizes it through its constructor and setters
//! (`set*`).
//!
//! Upstream keeps a reflection cache and a setter cache in static
//! properties; here the class table answers each time for reflection (the
//! answers are the same), and the setter cache is kept as upstream keeps
//! it, shared by every normalizer.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/GetSetMethodNormalizer.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, Type as ReflectionType, engine,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use symfony_property_info::PropertyTypeExtractor;

use super::abstract_normalizer::{
    AbstractNormalizer, AllowedAttributes, IGNORED_ATTRIBUTES, NormalizerBehavior,
};
use super::abstract_object_normalizer::{
    self as object_fns, AbstractObjectNormalizer, ObjectNormalizerBehavior,
};
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::mapping::ClassDiscriminatorResolverInterface;
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::mapping::loader::accessor_collision_resolver::{has_ignore, required_parameters};
use crate::name_converter::NameConverterInterface;
use crate::{
    ClassOrObject, Context, Link, Result, SerializerAwareInterface, SerializerComponent, php,
};

/// `GetSetMethodNormalizer::class`.
pub const CLASS: &str = "Symfony\\Component\\Serializer\\Normalizer\\GetSetMethodNormalizer";

/// The arguments of `new GetSetMethodNormalizer(...)`, all optional.
#[derive(Default)]
pub struct GetSetMethodNormalizerArgs {
    pub class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
    pub name_converter: Option<Arc<dyn NameConverterInterface>>,
    pub property_type_extractor: Option<Arc<dyn PropertyTypeExtractor>>,
    pub class_discriminator_resolver: Option<Arc<dyn ClassDiscriminatorResolverInterface>>,
    /// A callable that gives the class of an object.
    pub object_class_resolver: Option<Value>,
    pub default_context: PhpArray,
}

/// `GetSetMethodNormalizer`.
pub struct GetSetMethodNormalizer {
    inner: AbstractObjectNormalizer,
}

impl fmt::Debug for GetSetMethodNormalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GetSetMethodNormalizer")
            .field("inner", &self.inner)
            .finish()
    }
}

/// `new \ReflectionClass($class)`'s description: the class table's, or
/// the one `object` gives.
fn reflection_class(class: &str, object: Option<&Object>) -> Option<ClassInfo> {
    php::class_info(class).or_else(|| {
        object
            .filter(|o| o.class().eq_ignore_ascii_case(class))
            .and_then(|o| o.class_info().cloned())
    })
}

/// PHP's `ReflectionException` for a class that does not exist.
fn class_does_not_exist(class: &str) -> Error {
    Error::php(Thrown::new(
        "ReflectionException",
        format!("Class \"{class}\" does not exist"),
        -1,
    ))
}

/// `!ctype_lower($name[$at])`: the byte at `at` is not a lowercase
/// ASCII letter.
fn not_lower_at(name: &str, at: usize) -> bool {
    name.as_bytes()
        .get(at)
        .is_some_and(|b| !b.is_ascii_lowercase())
}

/// `(string) $method->getReturnType()` is `void` or `never`.
fn returns_nothing(method: &MethodInfo) -> bool {
    matches!(&method.return_type, Some(ReflectionType::Named(n)) if n == "void" || n == "never")
}

/// `$method->getAttributes(LegacyIgnore::class)` is not empty: the
/// `Symfony\Component\Serializer\Annotation\Ignore` name, which no
/// class declares any more.
fn has_legacy_ignore(method: &MethodInfo) -> bool {
    crate::php::attribute::get(&method.class)
        .method(&method.name)
        .iter()
        .any(|a| {
            a.name
                .eq_ignore_ascii_case("Symfony\\Component\\Serializer\\Annotation\\Ignore")
        })
}

/// `isGetMethod($method)`: the name matches `/^(get|is|has|can).+$/`
/// and the method can be called non-statically without parameters.
fn is_get_method(method: &MethodInfo) -> bool {
    let name = method.name.as_str();
    let len = name.len();
    !(method.is_static() || has_ignore(method) || has_legacy_ignore(method))
        && required_parameters(method) == 0
        && !returns_nothing(method)
        && ((2 < len && name.starts_with("is") && not_lower_at(name, 2))
            || (3 < len
                && (name.starts_with("has") || name.starts_with("get") || name.starts_with("can"))
                && not_lower_at(name, 3)))
}

/// `isSetMethod($method)`: the name matches `/^set.+$/` and the method
/// can be called non-statically with one parameter.
fn is_set_method(method: &MethodInfo) -> bool {
    let name = method.name.as_str();
    !method.is_static()
        && !has_ignore(method)
        && !method.parameters.is_empty()
        && 3 < name.len()
        && name.starts_with("set")
        && not_lower_at(name, 3)
}

/// `method_exists($object, $method) && is_callable([$object, $method])`
/// from outside the class: the method is public, or `__call` takes it.
/// The value tells whether the method is static.
fn callable_method(info: &ClassInfo, method: &str) -> Option<bool> {
    let found = info.get_method(method)?;
    (found.is_public() || info.has_method("__call")).then(|| found.is_static())
}

/// `self::$setterAccessibleCache`: by `class:lower-case setter`, whether
/// the setter exists, can be called and is not static.
static SETTER_ACCESSIBLE_CACHE: LazyLock<Mutex<HashMap<String, bool>>> =
    LazyLock::new(Mutex::default);

/// The keys of `self::$setterAccessibleCache`.
pub fn setter_accessible_cache_keys() -> Vec<String> {
    SETTER_ACCESSIBLE_CACHE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .keys()
        .cloned()
        .collect()
}

/// `$object->$method(...$arguments)` when the method exists and can be
/// called: `None` when it cannot. An object without a class description
/// answers for itself.
fn call_if_callable(
    object: &Object,
    method: &str,
    arguments: &[Value],
) -> Option<std::result::Result<Value, Thrown>> {
    match object.class_info() {
        Some(info) => {
            callable_method(info, method)?;
            Some(engine::call(object, method, arguments))
        }
        None => object.call_method(method, arguments),
    }
}

impl GetSetMethodNormalizer {
    /// `new GetSetMethodNormalizer(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for handlers or callbacks in the
    /// default context that are not callable.
    pub fn new(args: GetSetMethodNormalizerArgs) -> Result<Self> {
        let inner = AbstractObjectNormalizer::new(
            args.class_metadata_factory,
            args.name_converter,
            args.property_type_extractor,
            args.class_discriminator_resolver,
            args.object_class_resolver,
            &args.default_context,
        )?;
        Ok(Self { inner })
    }

    /// The shared state.
    pub const fn state(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    /// `supports($class, $readAttributes)`: checks if the given class has
    /// any getter or setter method.
    fn supports(
        &self,
        class: &str,
        object: Option<&Object>,
        read_attributes: bool,
    ) -> Result<bool> {
        if let Some(resolver) = &self.inner.class_discriminator_resolver
            && resolver
                .get_mapping_for_mapped_object(ClassOrObject::Class(class))?
                .is_some()
        {
            return Ok(true);
        }

        let Some(reflection) = reflection_class(class, object) else {
            return Err(class_does_not_exist(class));
        };

        // Denormalization can also populate an object through its
        // constructor, even when it exposes no setters (immutable value
        // objects).
        if !read_attributes
            && let Some(constructor) = reflection.constructor()
            && constructor.is_public()
            && !constructor.parameters.is_empty()
        {
            return Ok(true);
        }

        Ok(reflection
            .methods
            .iter()
            .filter(|m| m.is_public())
            .any(|m| {
                if read_attributes {
                    is_get_method(m)
                } else {
                    is_set_method(m)
                }
            }))
    }
}

impl NormalizerBehavior for GetSetMethodNormalizer {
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

        let class = class_or_object.class();

        if object_fns::is_discriminator_type_property(&self.inner, class_or_object, attribute)? {
            return Ok(true);
        }

        let object = match class_or_object {
            ClassOrObject::Object(object) => Some(object),
            ClassOrObject::Class(_) => None,
        };
        let Some(reflection) = reflection_class(class, object) else {
            return Err(class_does_not_exist(class));
        };

        if php::non_null(context, "_read_attributes").is_none_or(Value::is_truthy) {
            return Ok(["get", "is", "has", "can"].iter().any(|prefix| {
                reflection
                    .get_method(&format!("{prefix}{attribute}"))
                    .is_some_and(is_get_method)
            }));
        }

        if reflection
            .get_method(&format!("set{attribute}"))
            .is_some_and(is_set_method)
        {
            let ignored = match base.option(context, IGNORED_ATTRIBUTES) {
                Some(Value::Array(ignored)) => ignored.values().cloned().collect(),
                _ => Vec::new(),
            };
            return Ok(!ignored.iter().any(|ignored| {
                ignored
                    .to_php_string()
                    .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(attribute))
            }));
        }

        if let Some(constructor) = reflection.constructor()
            && constructor.is_public()
        {
            return Ok(constructor.parameters.iter().any(|p| p.name == attribute));
        }

        Ok(false)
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

impl ObjectNormalizerBehavior for GetSetMethodNormalizer {
    fn abstract_object_normalizer(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    fn extract_attributes(
        &self,
        object: &Object,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Vec<String>> {
        let Some(reflection) = reflection_class(object.class(), Some(object)) else {
            return Err(class_does_not_exist(object.class()));
        };

        let mut attributes = Vec::new();
        for method in reflection.methods.iter().filter(|m| m.is_public()) {
            if !is_get_method(method) {
                continue;
            }

            let name = method.name.as_str();
            let rest = &name[if name.starts_with("is") { 2 } else { 3 }..];
            // `lcfirst()`
            let mut attribute_name = rest.to_owned();
            if let Some(first) = attribute_name.get_mut(..1) {
                first.make_ascii_lowercase();
            }

            if self.is_allowed_attribute(
                ClassOrObject::Object(object),
                &attribute_name,
                format,
                context,
            )? {
                attributes.push(attribute_name);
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
        for prefix in ["get", "is", "has", "can"] {
            let method = format!("{prefix}{attribute}");
            let Some(result) = call_if_callable(object, &method, &[]) else {
                continue;
            };
            return result.map_err(|thrown| {
                let message = thrown.message.to_string_lossy();
                if php::is_a(&thrown.class, "Error")
                    && message.starts_with("Typed property")
                    && message.ends_with("must not be accessed before initialization")
                {
                    return Error::from(symfony_property_access::Error::new(
                        symfony_property_access::Class::UninitializedProperty,
                        format!(
                            "The property \"{}::${attribute}\" is not initialized.",
                            object.class()
                        ),
                    ))
                    .with_previous(Error::php(thrown));
                }
                Error::php(thrown)
            });
        }

        Ok(Value::Null)
    }

    fn set_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        value: Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<()> {
        let _ = (format, context);
        let setter = format!("set{attribute}");
        let Some(info) = object.class_info() else {
            return match object.call_method(&setter, &[value]) {
                Some(result) => result.map(drop).map_err(Error::php),
                None => Ok(()),
            };
        };
        let key = format!("{}:{}", object.class(), setter.to_ascii_lowercase());
        let accessible = *SETTER_ACCESSIBLE_CACHE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key)
            .or_insert_with(|| callable_method(info, &setter) == Some(false));

        if accessible {
            engine::call(object, &setter, &[value]).map_err(Error::php)?;
        }
        Ok(())
    }
}

impl SupportedTypesInterface for GetSetMethodNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![("object".to_owned(), Some(true))]
    }
}

impl NormalizerInterface for GetSetMethodNormalizer {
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
        self.supports(object.class(), Some(object), true)
    }
}

impl DenormalizerInterface for GetSetMethodNormalizer {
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
        Ok(object_fns::supports_denormalization(self, ty)? && self.supports(ty, None, false)?)
    }
}

impl SerializerAwareInterface for GetSetMethodNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.inner.base.serializer.set(serializer);
    }
}

impl SerializerComponent for GetSetMethodNormalizer {
    fn as_resettable(&self) -> Option<&AbstractObjectNormalizer> {
        Some(&self.inner)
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

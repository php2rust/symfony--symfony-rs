//! Port of Symfony\Component\Serializer\Normalizer\ObjectNormalizer.php:
//! normalizes any object through its getters, setters, public properties
//! and constructor, with the property accessor.
//!
//! Upstream keeps its readable and writable caches in static properties,
//! shared by every `ObjectNormalizer`; here each normalizer keeps its own
//! (the answers are the same, only computed once more per normalizer).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/ObjectNormalizer.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, Type as ReflectionType, engine,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use symfony_property_access::{
    PathArg, PropertyAccess, PropertyAccessor, PropertyAccessorInterface,
};
#[cfg(feature = "dependency-injection")]
use symfony_property_info::dependency_injection::extractor_objects::SharedPropertyInfo;
use symfony_property_info::extractor::reflection_extractor::ReflectionExtractor;
use symfony_property_info::{
    PropertyAccessExtractor, PropertyInfoCacheExtractor, PropertyInfoExtractor,
    PropertyListExtractor, PropertyNameExtractor, PropertyReadInfoExtractor, PropertyTypeExtractor,
    PropertyWriteInfoExtractor, WriteType,
};

use super::abstract_normalizer::{
    AbstractNormalizer, AllowedAttributes, IGNORED_ATTRIBUTES, NormalizerBehavior, names,
};
use super::abstract_object_normalizer::{
    self as object_fns, AbstractObjectNormalizer, ObjectNormalizerBehavior, accessor_attribute_name,
};
use super::collection_types::accepts_array_in_type;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::mapping::ClassDiscriminatorResolverInterface;
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::mapping::loader::accessor_collision_resolver::{
    declaring_class, get_attribute_name_from_accessor, has_attribute_name_collision, has_ignore,
    has_property_for_accessor, required_parameters,
};
use crate::name_converter::NameConverterInterface;
use crate::php::{self, ArrayExt};
use crate::{ClassOrObject, Context, Link, Result, SerializerAwareInterface, SerializerComponent};

/// A property accessor the normalizer can share between threads.
pub type SharedPropertyAccessor = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// What the normalizer asks of a `PropertyInfoExtractorInterface`.
pub trait ObjectInfoExtractor: PropertyAccessExtractor + PropertyListExtractor {
    /// `$this instanceof PropertyNameExtractorInterface`.
    fn as_property_name_extractor(&self) -> Option<&dyn PropertyNameExtractor> {
        None
    }
}

impl ObjectInfoExtractor for ReflectionExtractor {
    fn as_property_name_extractor(&self) -> Option<&dyn PropertyNameExtractor> {
        Some(self)
    }
}

impl ObjectInfoExtractor for PropertyInfoExtractor {
    fn as_property_name_extractor(&self) -> Option<&dyn PropertyNameExtractor> {
        Some(self)
    }
}

#[cfg(feature = "dependency-injection")]
impl ObjectInfoExtractor for SharedPropertyInfo {
    fn as_property_name_extractor(&self) -> Option<&dyn PropertyNameExtractor> {
        Some(self)
    }
}

impl<E, P> ObjectInfoExtractor for PropertyInfoCacheExtractor<E, P>
where
    Self: PropertyAccessExtractor + PropertyListExtractor + PropertyNameExtractor,
{
    fn as_property_name_extractor(&self) -> Option<&dyn PropertyNameExtractor> {
        Some(self)
    }
}

/// `ObjectNormalizer`.
pub struct ObjectNormalizer {
    inner: AbstractObjectNormalizer,
    property_accessor: SharedPropertyAccessor,
    property_info_extractor: Arc<dyn ObjectInfoExtractor>,
    write_info_extractor: ReflectionExtractor,
    /// `$objectClassResolver`; `None` for the class of an object, or the
    /// class name given.
    object_class_resolver: Option<Value>,
    is_readable_cache: Mutex<HashMap<String, bool>>,
    is_writable_cache: Mutex<Vec<(String, bool)>>,
    accepts_array_cache: Mutex<HashMap<String, bool>>,
}

impl fmt::Debug for ObjectNormalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObjectNormalizer")
            .field("inner", &self.inner)
            .finish_non_exhaustive()
    }
}

/// The arguments of `new ObjectNormalizer(...)`, all optional.
#[derive(Default)]
pub struct ObjectNormalizerArgs {
    pub class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
    pub name_converter: Option<Arc<dyn NameConverterInterface>>,
    pub property_accessor: Option<SharedPropertyAccessor>,
    pub property_type_extractor: Option<Arc<dyn PropertyTypeExtractor>>,
    pub class_discriminator_resolver: Option<Arc<dyn ClassDiscriminatorResolverInterface>>,
    /// A callable that gives the class of an object.
    pub object_class_resolver: Option<Value>,
    pub default_context: PhpArray,
    /// `$propertyInfoExtractor`: what answers `isReadable()`,
    /// `isWritable()` and `getProperties()`.
    pub property_info_extractor: Option<Arc<dyn ObjectInfoExtractor>>,
}

/// The keys of a context the property-info extractors read.
fn property_info_context(context: &Context, keys: &[&str]) -> symfony_property_info::Context {
    let get = |key: &str| {
        if keys.contains(&key) {
            php::non_null(context, key)
        } else {
            None
        }
    };
    symfony_property_info::Context {
        enable_getter_setter_extraction: get("enable_getter_setter_extraction")
            .map(Value::is_truthy),
        enable_magic_methods_extraction: get("enable_magic_methods_extraction")
            .map(php2rs_compatibility_tools::value::ops::to_int),
        enable_constructor_extraction: get("enable_constructor_extraction").map(Value::is_truthy),
        enable_adder_remover_extraction: get("enable_adder_remover_extraction")
            .map(Value::is_truthy),
        ..symfony_property_info::Context::default()
    }
}

/// `array_intersect_key($context, array_flip($keys))`.
fn intersect_keys(context: &Context, keys: &[&str]) -> PhpArray {
    let mut result = PhpArray::new();
    for (key, value) in context.iter() {
        if keys
            .iter()
            .any(|k| php2rs_compatibility_tools::value::Key::from(*k) == *key)
        {
            result.insert(key.clone(), value.clone());
        }
    }
    result
}

const READ_KEYS: [&str; 2] = [
    "enable_getter_setter_extraction",
    "enable_magic_methods_extraction",
];
const WRITE_KEYS: [&str; 4] = [
    "enable_getter_setter_extraction",
    "enable_magic_methods_extraction",
    "enable_constructor_extraction",
    "enable_adder_remover_extraction",
];

/// `str_replace(['_', ' '], '', $attribute)`.
fn without_separators(attribute: &str) -> String {
    attribute
        .chars()
        .filter(|c| *c != '_' && *c != ' ')
        .collect()
}

/// `isPropertyPath($attribute)`.
fn is_property_path(attribute: &str) -> bool {
    attribute.contains('.') || attribute.contains('[')
}

/// `(string) $method->getReturnType()` is `void` or `never`.
fn returns_nothing(method: &MethodInfo) -> bool {
    matches!(&method.return_type, Some(ReflectionType::Named(n)) if n == "void" || n == "never")
}

impl ObjectNormalizer {
    /// `new ObjectNormalizer(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for handlers or callbacks in the
    /// default context that are not callable.
    pub fn new(args: ObjectNormalizerArgs) -> Result<Self> {
        let inner = AbstractObjectNormalizer::new(
            args.class_metadata_factory,
            args.name_converter,
            args.property_type_extractor,
            args.class_discriminator_resolver,
            args.object_class_resolver.clone(),
            &args.default_context,
        )?;
        let property_accessor = args.property_accessor.unwrap_or_else(|| {
            let accessor: SharedPropertyAccessor =
                Arc::new(PropertyAccess::create_property_accessor());
            accessor
        });
        Ok(Self {
            inner,
            property_accessor,
            property_info_extractor: args
                .property_info_extractor
                .unwrap_or_else(|| Arc::new(ReflectionExtractor::default())),
            write_info_extractor: ReflectionExtractor::default(),
            object_class_resolver: args.object_class_resolver,
            is_readable_cache: Mutex::new(HashMap::new()),
            is_writable_cache: Mutex::new(Vec::new()),
            accepts_array_cache: Mutex::new(HashMap::new()),
        })
    }

    /// How many entries `$isWritableCache` holds (its size is kept under
    /// about 1,000).
    pub fn is_writable_cache_len(&self) -> usize {
        self.is_writable_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// `new ObjectNormalizer()` with a default context.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_default_context(default_context: PhpArray) -> Result<Self> {
        Self::new(ObjectNormalizerArgs {
            default_context,
            ..ObjectNormalizerArgs::default()
        })
    }

    /// The shared state.
    pub const fn state(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    /// `($this->objectClassResolver)($object)` of this class.
    fn resolve_class(&self, object: &Object) -> Result<String> {
        let Some(resolver) = &self.object_class_resolver else {
            return Ok(object.class().to_owned());
        };
        let class = php::call(resolver, &[Value::Object(object.clone())]).map_err(Error::php)?;
        Ok(class
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned()))
    }

    /// The description of the class of `object`.
    fn class_of(object: &Object, class: &str) -> Option<ClassInfo> {
        php::class_info(class).or_else(|| object.class_info().cloned())
    }

    /// `hasAttributeAccessorMethod($class, $attribute)`.
    fn has_attribute_accessor_method(class: &str, attribute: &str) -> bool {
        let Some(reflection) = php::class_info(class) else {
            return false;
        };
        let Some(method) = reflection.get_method(attribute) else {
            return false;
        };
        !method.is_static()
            && !has_ignore(method)
            && required_parameters(method) == 0
            && !returns_nothing(method)
    }

    /// `isConstructorParameter($class, $attribute)`.
    fn is_constructor_parameter(class: &str, attribute: &str) -> bool {
        php::class_info(class).is_some_and(|info| {
            info.constructor()
                .is_some_and(|c| c.parameters.iter().any(|p| p.name == attribute))
        })
    }

    /// `writeTargetAcceptsArray($class, $attribute, $context)`.
    fn write_target_accepts_array(
        &self,
        class: &str,
        attribute: &str,
        context: &symfony_property_info::Context,
    ) -> Result<bool> {
        let Some(info) = php::class_info(class) else {
            return Ok(true);
        };
        let write_info = self
            .write_info_extractor
            .get_write_info(&info, attribute, context)?;
        // adders take the elements one by one, and magic or unknown targets keep receiving an array
        let Some((name, write_info)) = write_info
            .and_then(|write_info| Some((write_info.get_name().ok()?.to_owned(), write_info)))
        else {
            return Ok(true);
        };
        let ty = match write_info.get_type() {
            WriteType::Property => info.get_property(&name).and_then(|p| p.ty.as_ref()),
            WriteType::Method => info
                .get_method(&name)
                .and_then(|m| m.parameters.first())
                .and_then(|p| p.ty.as_ref()),
            _ => None,
        };
        Ok(accepts_array_in_type(ty))
    }

    /// `getWritableAttributeName($class, $attribute)`.
    fn get_writable_attribute_name(class: &str, attribute: &str) -> Option<String> {
        let info = php::class_info(class)?;
        if info.has_property(attribute) {
            return Some(attribute.to_owned());
        }
        let method = info.get_method(&format!("set{attribute}"))?;
        // method names are case-insensitive, so the name is read from the method, the way ReflectionExtractor::getProperties() does
        let name = method.name.get(3..).unwrap_or_default();
        Some(accessor_attribute_name(class, name))
    }

    /// `isAdderOfExcludedCollection($class, $attribute, $format,
    /// $context)`: an adder is shared by the names of its collection, like
    /// `addRole()` for "roles" and "role": it must not write to a collection
    /// that is excluded under another of these names.
    fn is_adder_of_excluded_collection(
        &self,
        class: &str,
        attribute: &str,
        context: &Context,
    ) -> Result<bool> {
        let Some(info) = php::class_info(class) else {
            return Ok(false);
        };
        let info_context = symfony_property_info::Context {
            enable_constructor_extraction: Some(false),
            ..symfony_property_info::Context::default()
        };
        let adder_of = |name: &str| -> Result<Option<String>> {
            let write_info =
                self.write_info_extractor
                    .get_write_info(&info, name, &info_context)?;
            Ok(write_info
                .filter(|write_info| write_info.get_type() == WriteType::AdderAndRemover)
                .and_then(|write_info| {
                    Some(
                        write_info
                            .get_adder_info()
                            .ok()?
                            .get_name()
                            .ok()?
                            .to_owned(),
                    )
                }))
        };
        let Some(adder) = adder_of(attribute)? else {
            return Ok(false);
        };
        let made_of = adder.get(3..).unwrap_or_default();
        let is_collection_property =
            !attribute.eq_ignore_ascii_case(made_of) && info.has_property(attribute);
        let base = &self.inner.base;
        let allowed_attributes =
            names(&self.get_allowed_attributes(ClassOrObject::Class(class), context)?);
        let mut candidates = self
            .property_info_extractor
            .get_properties(class, &symfony_property_info::Context::default())?
            .unwrap_or_default();
        if let Some(ignored) = base.option(context, IGNORED_ATTRIBUTES) {
            candidates.extend(php::strings(ignored));
        }
        if let Some(factory) = &base.class_metadata_factory {
            candidates.extend(
                factory
                    .get_metadata_for(ClassOrObject::Class(class))?
                    .get_attributes_metadata()
                    .iter()
                    .map(|metadata| metadata.get_name().to_owned()),
            );
        }
        for name in &candidates {
            // the name the adder is made of, like "role" for addRole(), doesn't own the collection
            if name != attribute
                && !name.eq_ignore_ascii_case(made_of)
                // a name that isn't a property, like "persons" for getPersons(), doesn't own the collection of a property like "people"
                && (!is_collection_property || info.has_property(name))
                && !(base.is_allowed_attribute(name, context)
                    && allowed_attributes
                        .as_ref()
                        .is_none_or(|allowed| allowed.contains(name)))
                && adder_of(name)?.is_some_and(|other| other.eq_ignore_ascii_case(&adder))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `isWrittenByMethod($class, $attribute, $context)`.
    fn is_written_by_method(
        &self,
        class: &str,
        attribute: &str,
        context: &Context,
    ) -> Result<bool> {
        let Some(info) = php::class_info(class) else {
            return Ok(false);
        };
        let mut info_context = property_info_context(context, &WRITE_KEYS);
        info_context.enable_constructor_extraction = Some(false);
        let Some(write_info) =
            self.write_info_extractor
                .get_write_info(&info, attribute, &info_context)?
        else {
            return Ok(false);
        };
        Ok(match write_info.get_type() {
            WriteType::Method => write_info
                .get_name()
                .is_ok_and(|name| info.has_method(name)),
            WriteType::AdderAndRemover => true,
            _ => false,
        })
    }

    /// `getWriteInfoInsteadOfGetterSetter($object, $attribute, $value,
    /// $context)`.
    fn get_write_info_instead_of_getter_setter(
        &self,
        object: &Object,
        attribute: &str,
        value: &Value,
        context: &Context,
    ) -> Result<Option<symfony_property_info::PropertyWriteInfo>> {
        let Some(info) = Self::class_of(object, object.class()) else {
            return Ok(None);
        };
        let method = without_separators(attribute);
        if info
            .get_method(&method)
            .is_none_or(|m| m.parameters.is_empty())
        {
            return Ok(None);
        }
        let mut info_context = property_info_context(context, &READ_KEYS);
        info_context.enable_constructor_extraction = Some(false);
        info_context.enable_adder_remover_extraction = Some(php::is_iterable(value));
        let mut with_getter_setter = info_context.clone();
        with_getter_setter.enable_getter_setter_extraction = Some(true);
        let Some(write_info) =
            self.write_info_extractor
                .get_write_info(&info, attribute, &with_getter_setter)?
        else {
            return Ok(None);
        };
        if write_info.get_type() != WriteType::Method {
            return Ok(None);
        }
        let Some(without) =
            self.write_info_extractor
                .get_write_info(&info, attribute, &info_context)?
        else {
            return Ok(None);
        };
        if without.get_type() == WriteType::Method
            && write_info.get_name().ok() == without.get_name().ok()
        {
            return Ok(None);
        }
        Ok(Some(without))
    }
}

impl NormalizerBehavior for ObjectNormalizer {
    fn abstract_normalizer(&self) -> &AbstractNormalizer {
        &self.inner.base
    }

    fn static_class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer"
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method")]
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
        let class = class_or_object.class().to_owned();
        if object_fns::is_discriminator_type_property(&self.inner, class_or_object, attribute)? {
            return Ok(true);
        }
        let read_attributes = context
            .get_str("_read_attributes")
            .is_none_or(|v| matches!(v, Value::Null) || v.is_truthy());
        if read_attributes {
            let read_context = intersect_keys(context, &READ_KEYS);
            let cache_key = format!(
                "{class}::{attribute}{}",
                php::serialized_hash(b"", &Value::Array(read_context)).unwrap_or_default()
            );
            if let Some(&cached) = self
                .is_readable_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&cache_key)
            {
                return Ok(cached);
            }
            let info_context = property_info_context(context, &READ_KEYS);
            let readable = is_property_path(attribute)
                || self
                    .property_info_extractor
                    .is_readable(&class, attribute, &info_context)?
                    .unwrap_or(false)
                || Self::has_attribute_accessor_method(&class, attribute)
                || match class_or_object {
                    ClassOrObject::Object(object) => self
                        .property_accessor
                        .is_readable(&Value::Object(object.clone()), PathArg::String(attribute))?,
                    ClassOrObject::Class(_) => false,
                };
            self.is_readable_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(cache_key, readable);
            return Ok(readable);
        }

        if let Some(Value::Array(ignored_attributes)) = base.option(context, IGNORED_ATTRIBUTES)
            && !ignored_attributes.is_empty()
        {
            let folded_attribute = without_separators(attribute).to_lowercase();
            for ignored_attribute in php::strings(&Value::Array(ignored_attributes.clone())) {
                if folded_attribute == without_separators(&ignored_attribute).to_lowercase()
                    && self.is_written_by_method(&class, attribute, context)?
                {
                    return Ok(false);
                }
            }
        }

        if is_property_path(attribute) {
            // a property path is writable only when the class metadata declares it as an attribute
            return Ok(match &base.class_metadata_factory {
                Some(factory) => factory
                    .get_metadata_for(ClassOrObject::Class(&class))?
                    .attribute(attribute)
                    .is_some(),
                None => false,
            });
        }

        let write_context = intersect_keys(context, &WRITE_KEYS);
        let cache_key = format!(
            "{class}::{attribute}{}",
            php::serialized_hash(b"", &Value::Array(write_context)).unwrap_or_default()
        );
        {
            let cache = self
                .is_writable_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some((_, cached)) = cache.iter().find(|(key, _)| *key == cache_key) {
                return Ok(*cached);
            }
        }
        let info_context = property_info_context(context, &WRITE_KEYS);
        let store = |writable: bool| {
            // Avoid retaining arbitrarily long keys from the input.
            if attribute.len() > 256 {
                return writable;
            }
            let mut cache = self
                .is_writable_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if cache.len() > 1000 {
                // stop memory leak if there are many keys
                cache.drain(..500);
            }
            cache.push((cache_key.clone(), writable));
            writable
        };
        // constructor parameters can be set when instantiating, even when property info reports them as not writable
        if info_context.enable_constructor_extraction.unwrap_or(true)
            && Self::is_constructor_parameter(&class, attribute)
        {
            return Ok(store(true));
        }
        // asking PropertyInfo about attributes that the class doesn't have would fill its cache with each unknown key
        if let Some(name) = Self::get_writable_attribute_name(&class, attribute)
            && self
                .property_info_extractor
                .is_writable(&class, &name, &info_context)?
                .unwrap_or(false)
        {
            return Ok(store(true));
        }
        let write_type = match php::class_info(&class) {
            Some(info) => self
                .write_info_extractor
                .get_write_info(&info, attribute, &info_context)?
                .map(|info| info.get_type()),
            None => None,
        };
        let property_exists =
            php::class_info(&class).is_some_and(|info| info.has_property(attribute));
        Ok(store(
            !matches!(write_type, None | Some(WriteType::None))
                && (write_type != Some(WriteType::Property) || !property_exists),
        ))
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

impl ObjectNormalizerBehavior for ObjectNormalizer {
    fn abstract_object_normalizer(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    fn extract_attributes(
        &self,
        object: &Object,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Vec<String>> {
        if object.class().eq_ignore_ascii_case("stdClass") {
            return Ok(object
                .properties()
                .keys()
                .map(crate::attribute::key_string)
                .collect());
        }
        // If not using groups, detect manually
        let mut attributes: Vec<String> = Vec::new();
        let add = |attributes: &mut Vec<String>, name: String| {
            if !attributes.contains(&name) {
                attributes.push(name);
            }
        };
        // methods
        let class = self.resolve_class(object)?;
        let Some(refl_class) = Self::class_of(object, &class) else {
            return Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                "ReflectionException",
                format!("Class \"{class}\" does not exist"),
                -1,
            )));
        };
        let class_metadata = match &self.inner.base.class_metadata_factory {
            Some(factory) => Some(factory.get_metadata_for(ClassOrObject::Class(&class))?),
            None => None,
        };
        let groups = self.inner.base.get_groups(context);
        let info_context = symfony_property_info::Context::default();
        for refl_method in refl_class.methods.iter().filter(|m| m.is_public()) {
            let name = refl_method.name.as_str();
            let mut attribute_name =
                get_attribute_name_from_accessor(&refl_class, refl_method, false);
            let is_renamed = || {
                class_metadata
                    .as_ref()
                    .and_then(|metadata| metadata.attribute(name))
                    .is_some_and(|metadata| {
                        metadata.get_serialized_name_for_groups(&groups).is_some()
                            || metadata.get_serialized_path_for_groups(&groups).is_some()
                    })
            };
            // getPropertyName() also maps setters, adders and removers and keeps acronyms like "URL", so only the method that reads a declared property can rename the attribute
            if let Some(extractor) = self.property_info_extractor.as_property_name_extractor()
                && let Some(property_name) =
                    extractor.get_property_name(&class, name, &info_context)?
                && has_property_for_accessor(&refl_class, &property_name)
                && self
                    .write_info_extractor
                    .get_read_info(&refl_class, &property_name, &info_context)?
                    .is_some_and(|read_info| read_info.get_name() == name)
            {
                attribute_name = Some(property_name);
            }
            if has_property_for_accessor(&declaring_class(&refl_class, refl_method), name)
                && attribute_name.as_deref().is_none_or(|a| {
                    has_attribute_name_collision(&refl_class, a, name) || is_renamed()
                })
            {
                attribute_name = Some(name.to_owned());
            }
            if let Some(attribute_name) = attribute_name
                && self.is_allowed_attribute(
                    ClassOrObject::Object(object),
                    &attribute_name,
                    format,
                    context,
                )?
            {
                add(&mut attributes, attribute_name);
            }
        }
        // properties
        for refl_property in &refl_class.properties {
            if !refl_property.is_public() {
                continue;
            }
            if refl_property.is_static()
                || !self.is_allowed_attribute(
                    ClassOrObject::Object(object),
                    &refl_property.name,
                    format,
                    context,
                )?
            {
                continue;
            }
            add(&mut attributes, refl_property.name.clone());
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
        Ok(self
            .property_accessor
            .get_value(&Value::Object(object.clone()), PathArg::String(attribute))?)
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
        if let Some(write_info) =
            self.get_write_info_instead_of_getter_setter(object, attribute, &value, context)?
        {
            if write_info.get_type() == WriteType::Property
                && let Ok(name) = write_info.get_name()
            {
                engine::write_property(object, name, value).map_err(Error::php)?;
            }
            return Ok(());
        }
        if php::is_iterable(&value)
            && self.is_adder_of_excluded_collection(
                &self.resolve_class(object)?,
                attribute,
                context,
            )?
        {
            return Ok(());
        }
        let mut target = Value::Object(object.clone());
        match self.property_accessor.set_value(
            &mut target,
            PathArg::String(attribute),
            value.clone(),
        ) {
            Ok(()) => Ok(()),
            // Properties not found are ignored
            Err(e) if e.class == symfony_property_access::Class::NoSuchProperty => Ok(()),
            Err(e)
                if e.is_a(
                    "Symfony\\Component\\PropertyAccess\\Exception\\InvalidArgumentException",
                ) =>
            {
                let expected = match &e.class {
                    symfony_property_access::Class::InvalidType { expected_type, .. } => {
                        expected_type.clone()
                    }
                    _ => "unknown".to_owned(),
                };
                let path = php::non_null(context, "deserialization_path")
                    .and_then(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned());
                Err(Error::for_unexpected_data_type(
                    format!(
                        "Failed to denormalize attribute \"{attribute}\" value for class \"{}\": {}",
                        object.class(),
                        e.message
                    ),
                    &value,
                    &[expected.as_str()],
                    path.as_deref(),
                    false,
                )
                .with_previous(e.into()))
            }
            Err(e) => Err(e.into()),
        }
    }

    fn accepts_array_for_attribute(
        &self,
        class: &str,
        attribute: &str,
        context: &Context,
    ) -> Result<bool> {
        // attributes are written once the object exists, so the constructor is not a write target
        let context = intersect_keys(context, &WRITE_KEYS);
        let mut info_context = property_info_context(&context, &WRITE_KEYS);
        info_context.enable_constructor_extraction = Some(false);
        let cache_key = format!(
            "{class}::{attribute}{}",
            php::serialized_hash(b"", &Value::Array(context)).unwrap_or_default()
        );
        let cached = self
            .accepts_array_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cache_key)
            .copied();
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let accepts_array = self.write_target_accepts_array(class, attribute, &info_context)?;
        self.accepts_array_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(cache_key, accepts_array);
        Ok(accepts_array)
    }

    fn is_object_normalizer(&self) -> bool {
        true
    }
}

impl SupportedTypesInterface for ObjectNormalizer {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        let _ = format;
        vec![("object".to_owned(), Some(true))]
    }
}

impl NormalizerInterface for ObjectNormalizer {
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
        Ok(object_fns::supports_normalization(data))
    }
}

impl DenormalizerInterface for ObjectNormalizer {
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
        object_fns::supports_denormalization(self, ty)
    }
}

impl SerializerAwareInterface for ObjectNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.inner.base.serializer.set(serializer);
    }
}

impl SerializerComponent for ObjectNormalizer {
    fn as_resettable(&self) -> Option<&AbstractObjectNormalizer> {
        Some(&self.inner)
    }

    fn default_context(&self) -> Option<PhpArray> {
        Some(self.inner.base.default_context.clone())
    }

    fn debug_type(&self) -> String {
        self.static_class().to_owned()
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

/// The accessor `PropertyAccess::createPropertyAccessor()` gives, shared.
pub fn default_property_accessor() -> SharedPropertyAccessor {
    let accessor: PropertyAccessor = PropertyAccess::create_property_accessor();
    Arc::new(accessor)
}

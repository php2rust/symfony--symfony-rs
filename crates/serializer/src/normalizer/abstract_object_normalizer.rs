//! Port of Symfony\Component\Serializer\Normalizer\AbstractObjectNormalizer.php:
//! the normalization and denormalization of objects attribute by
//! attribute, with types, max depth, serialized paths and discriminator
//! maps.
//!
//! As for [`super::abstract_normalizer`], PHP's abstract class becomes the
//! state [`AbstractObjectNormalizer`], the trait
//! [`ObjectNormalizerBehavior`] for the abstract and overridden methods,
//! and functions for the shared algorithms.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/AbstractObjectNormalizer.php

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, ParameterInfo, ParameterKind};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_property_access::{
    PathArg, PropertyAccess, PropertyAccessorInterface, PropertyPath, PropertyPathInterface,
};
use symfony_property_info::{PropertyTypeExtractor, TypeValue};
use symfony_type_info::reflection::Subject;
use symfony_type_info::ty::CollectionType;
use symfony_type_info::type_context::TypeContext;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::{
    ReflectionTypeResolver, StringTypeResolver, TypeResolverInterface,
};
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use super::abstract_normalizer::{
    self as base_fns, ALLOW_EXTRA_ATTRIBUTES, AbstractNormalizer, AllowedAttributes, CALLBACKS,
    CIRCULAR_REFERENCE_LIMIT_COUNTERS, DENORMALIZED_CONSTRUCTOR_ARGUMENTS, ENABLE_DEFAULT_GROUPS,
    EXTRA_ATTRIBUTES_EXCEPTIONS, ErrorCollector, FILTER_BOOL, GROUPS, IGNORED_ATTRIBUTES,
    NOT_NORMALIZABLE_VALUE_EXCEPTIONS, NormalizerBehavior, OBJECT_TO_POPULATE,
    SKIP_INVALID_ATTRIBUTES, collector, has_enough_errors,
};
use super::collection_types::{
    accepts_array_in_type, build_collection, context_template_types, create_array_of_elements,
    find_generic_type, replace_template_types,
};
use crate::exception::{Class, Error};
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::mapping::{
    AttributeMetadata, ClassDiscriminatorFromClassMetadata, ClassDiscriminatorResolverInterface,
};
use crate::name_converter::NameConverterInterface;
use crate::normalizer::extract_object_to_populate;
use crate::php::{self, ArrayExt};
use crate::{ClassOrObject, Context, Result};

pub const ENABLE_MAX_DEPTH: &str = "enable_max_depth";
pub const DEPTH_KEY_PATTERN: &str = "depth_%s::%s";
pub const DISABLE_TYPE_ENFORCEMENT: &str = "disable_type_enforcement";
pub const ENABLE_TYPE_CONVERSION: &str = "enable_type_conversion";
pub const SKIP_NULL_VALUES: &str = "skip_null_values";
pub const SKIP_UNINITIALIZED_VALUES: &str = "skip_uninitialized_values";
pub const MAX_DEPTH_HANDLER: &str = "max_depth_handler";
pub const EXCLUDE_FROM_CACHE_KEY: &str = "exclude_from_cache_key";
pub const DEEP_OBJECT_TO_POPULATE: &str = "deep_object_to_populate";
pub const PRESERVE_EMPTY_OBJECTS: &str = "preserve_empty_objects";

/// `AbstractObjectNormalizer::MAX_UNION_REDO_RATIO`: the next types of a
/// union are skipped once the nested values that were denormalized again
/// exceed this many times the size of the value.
const MAX_UNION_REDO_RATIO: i64 = 16;
/// The context key of the [`UnionWork`].
const UNION_WORK: &str = "_union_work";

/// `$context['_union_work']`: counters that a union shares with its nested
/// values (by reference in PHP).
#[derive(Debug, Default)]
struct UnionWork(Mutex<WorkCounts>);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct WorkCounts {
    /// The denormalized objects.
    objects: i64,
    /// Their size.
    size: i64,
    /// The size that other types of a union denormalized again.
    redone: i64,
    /// The types that were skipped.
    skipped: i64,
}

impl WorkCounts {
    /// The size that was denormalized for the first time since `start`.
    const fn new_size_since(self, start: Self) -> i64 {
        self.size - start.size - self.redone + start.redone
    }
}

impl UnionWork {
    /// The counters in `context`, if a union set them.
    fn of(context: &Context) -> Option<Arc<Self>> {
        let Some(Value::Object(object)) = context.get_str(UNION_WORK) else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
        any.downcast().ok()
    }

    fn get(&self) -> WorkCounts {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut WorkCounts)) {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

impl PhpObject for UnionWork {
    fn class(&self) -> &'static str {
        "array"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `XmlEncoder::FORMAT`.
const XML: &str = "xml";
/// `CsvEncoder::FORMAT`.
const CSV: &str = "csv";
/// `JsonEncoder::FORMAT`.
const JSON: &str = "json";

/// A PHP array used as a cache: insertion order, and the first 500
/// entries dropped once it holds more than 1000 (`array_slice($cache,
/// 500, null, true)`).
#[derive(Debug)]
struct Cache<V> {
    map: HashMap<String, V>,
    order: VecDeque<String>,
}

impl<V: Clone> Cache<V> {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn get(&self, key: &str) -> Option<V> {
        self.map.get(key).cloned()
    }

    /// `if (1000 < count($cache)) $cache = array_slice($cache, 500, ...)`.
    fn trim(&mut self) {
        if self.map.len() > 1000 {
            for _ in 0..500 {
                if let Some(key) = self.order.pop_front() {
                    self.map.remove(&key);
                }
            }
        }
    }

    fn insert(&mut self, key: String, value: V) {
        if !self.map.contains_key(&key) {
            self.order.push_back(key.clone());
        }
        self.map.insert(key, value);
    }
}

/// The state of an `AbstractObjectNormalizer`.
pub struct AbstractObjectNormalizer {
    pub base: AbstractNormalizer,
    pub property_type_extractor: Option<Arc<dyn PropertyTypeExtractor>>,
    pub class_discriminator_resolver: Option<Arc<dyn ClassDiscriminatorResolverInterface>>,
    /// `$objectClassResolver`; `None` for `get_class`.
    object_class_resolver: Option<Value>,
    type_cache: Mutex<Cache<Option<Type>>>,
    attributes_cache: Mutex<Cache<Vec<String>>>,
    type_properties_cache: Mutex<HashMap<String, HashSet<String>>>,
    /// The type properties of the outer maps, with their types, by class.
    discriminator_types_cache: Mutex<HashMap<String, Vec<(String, String)>>>,
    /// `$typeContextFactory`, for the templates of the generic classes.
    pub(super) type_context_factory: TypeContextFactory,
}

impl fmt::Debug for AbstractObjectNormalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbstractObjectNormalizer")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl AbstractObjectNormalizer {
    /// `parent::__construct($classMetadataFactory, $nameConverter,
    /// $propertyTypeExtractor, $classDiscriminatorResolver,
    /// $objectClassResolver, $defaultContext)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for handlers or callbacks that are not
    /// callable.
    pub fn new(
        class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
        name_converter: Option<Arc<dyn NameConverterInterface>>,
        property_type_extractor: Option<Arc<dyn PropertyTypeExtractor>>,
        class_discriminator_resolver: Option<Arc<dyn ClassDiscriminatorResolverInterface>>,
        object_class_resolver: Option<Value>,
        default_context: &PhpArray,
    ) -> Result<Self> {
        let mut base = AbstractNormalizer::new(
            class_metadata_factory.clone(),
            name_converter,
            default_context,
        )?;
        if let Some(handler) = php::non_null(&base.default_context, MAX_DEPTH_HANDLER)
            && !php::is_callable(handler)
        {
            return Err(Error::invalid_argument(format!(
                "The \"{MAX_DEPTH_HANDLER}\" given in the default context is not callable."
            )));
        }
        let mut excluded = match base.default_context.get_str(EXCLUDE_FROM_CACHE_KEY) {
            Some(Value::Array(excluded)) => excluded.clone(),
            _ => PhpArray::new(),
        };
        // An array has fewer than `i64::MAX` elements.
        let _ = excluded.push(Value::from(CIRCULAR_REFERENCE_LIMIT_COUNTERS));
        base.default_context
            .insert(EXCLUDE_FROM_CACHE_KEY, Value::Array(excluded));
        let class_discriminator_resolver = class_discriminator_resolver.or_else(|| {
            class_metadata_factory.map(|factory| {
                let resolver: Arc<dyn ClassDiscriminatorResolverInterface> =
                    Arc::new(ClassDiscriminatorFromClassMetadata::new(factory));
                resolver
            })
        });
        Ok(Self {
            base,
            property_type_extractor,
            class_discriminator_resolver,
            object_class_resolver,
            type_cache: Mutex::new(Cache::new()),
            attributes_cache: Mutex::new(Cache::new()),
            type_properties_cache: Mutex::new(HashMap::new()),
            discriminator_types_cache: Mutex::new(HashMap::new()),
            type_context_factory: TypeContextFactory::with_string_type_resolver(
                Arc::new(StringTypeResolver::new(Vec::new())),
                Vec::new(),
            ),
        })
    }

    /// `getAttributeNormalizationContext($object, $attribute, $context)`:
    /// the normalization context merged with the current one. Metadata
    /// always wins over the global context, as more specific.
    fn get_attribute_normalization_context(
        &self,
        object: &Object,
        attribute: &str,
        context: &Context,
    ) -> Result<Context> {
        let Some(metadata) = self
            .base
            .get_attribute_metadata(ClassOrObject::Object(object), attribute)?
        else {
            return Ok(context.clone());
        };
        let metadata_context =
            metadata.get_normalization_context_for_groups(&self.base.get_groups(context));
        if metadata_context.is_empty() {
            return Ok(context.clone());
        }
        let mut context = context.clone();
        // the attributes cached for the children depend on the options that the metadata changes
        if context.get_str("cache_key").is_some_and(Value::is_truthy) {
            let key = match self.get_cache_key(None, &metadata_context) {
                Value::String(metadata_key) => Value::from(format!(
                    "{}-{}",
                    cache_key(&context),
                    metadata_key.to_string_lossy()
                )),
                _ => Value::Bool(false),
            };
            context.insert("cache_key", key);
        }
        Ok(crate::mapping::array_merge(&context, &metadata_context))
    }

    /// `getAttributeForMetadata($class, $attribute, $context)`: the
    /// attribute that the metadata or the callbacks declare for the key.
    ///
    /// Setters and adders are also reached through other spellings of their
    /// attribute, like a different case.
    fn get_attribute_for_metadata(
        &self,
        class: &str,
        attribute: &str,
        context: &Context,
    ) -> Result<String> {
        let mut declared_attributes: Vec<String> = Vec::new();
        if let Some(factory) = &self.base.class_metadata_factory {
            declared_attributes.extend(
                factory
                    .get_metadata_for(ClassOrObject::Class(class))?
                    .get_attributes_metadata()
                    .iter()
                    .map(|metadata| metadata.get_name().to_owned()),
            );
        }
        for context in [context, &self.base.default_context] {
            if let Some(Value::Array(callbacks)) = context.get_str(CALLBACKS) {
                declared_attributes.extend(callbacks.keys().map(key_name));
            }
        }
        if declared_attributes.iter().any(|name| name == attribute) {
            return Ok(attribute.to_owned());
        }
        let folded = |name: &str| name.replace(['_', ' '], "").to_ascii_lowercase();
        let folded_attribute = folded(attribute);
        Ok(declared_attributes
            .into_iter()
            .find(|name| folded(name) == folded_attribute)
            .unwrap_or_else(|| attribute.to_owned()))
    }

    /// `getDiscriminatorTypes($classOrObject)`: the types of the
    /// discriminator maps the class takes part in, by type property, from
    /// the outermost map to the innermost one.
    fn get_discriminator_types(
        &self,
        class_or_object: ClassOrObject<'_>,
    ) -> Result<Vec<(String, Option<String>)>> {
        let Some(resolver) = &self.class_discriminator_resolver else {
            return Ok(Vec::new());
        };
        let Some(mapping) = resolver.get_mapping_for_mapped_object(class_or_object)? else {
            return Ok(Vec::new());
        };
        let class = class_or_object.class();
        let cached = self
            .discriminator_types_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(class)
            .cloned();
        let outer_types = if let Some(cached) = cached {
            cached
        } else {
            let mut types: Vec<(String, String)> = Vec::new();
            // getMappingForMappedObject() returns the innermost map only, while nested maps read one type property per level
            if let Some(info) = php::class_info(class) {
                for mapped_class in info.interfaces.iter().chain(info.parents.iter().rev()) {
                    let Some(outer_mapping) = resolver.get_mapping_for_class(mapped_class)? else {
                        continue;
                    };
                    let Some(ty) =
                        outer_mapping.get_mapped_object_type(ClassOrObject::Class(class))
                    else {
                        continue;
                    };
                    let property = outer_mapping.get_type_property();
                    match types.iter_mut().find(|(name, _)| name == property) {
                        Some(entry) => ty.clone_into(&mut entry.1),
                        None => types.push((property.to_owned(), ty.to_owned())),
                    }
                }
            }
            self.discriminator_types_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(class.to_owned(), types.clone());
            types
        };
        let type_property = mapping.get_type_property();
        let mut types: Vec<(String, Option<String>)> = outer_types
            .into_iter()
            .filter(|(property, _)| property != type_property)
            .map(|(property, ty)| (property, Some(ty)))
            .collect();
        types.push((
            type_property.to_owned(),
            resolver.get_type_for_mapped_object(class_or_object)?,
        ));
        Ok(types)
    }

    /// `reset()`: forgets the attributes of the classes.
    pub fn reset(&self) {
        *self
            .attributes_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Cache::new();
    }

    /// How many entries `$attributesCache` holds (its size is kept under
    /// about 1,000).
    pub fn attributes_cache_len(&self) -> usize {
        self.attributes_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .map
            .len()
    }

    /// How many entries `$typeCache` holds (its size is kept under about
    /// 1,000).
    pub fn type_cache_len(&self) -> usize {
        self.type_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .map
            .len()
    }

    /// `($this->objectClassResolver)($object)`.
    ///
    /// # Errors
    ///
    /// What the resolver throws.
    pub fn object_class(&self, object: &Object) -> Result<String> {
        let Some(resolver) = &self.object_class_resolver else {
            return Ok(object.class().to_owned());
        };
        let class = php::call(resolver, &[Value::Object(object.clone())]).map_err(Error::php)?;
        Ok(class
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned()))
    }

    /// `getType($currentClass, $attribute)`.
    ///
    /// # Errors
    ///
    /// What the type extractor and the discriminator resolver throw.
    pub fn get_type(&self, current_class: &str, attribute: &str) -> Result<Option<Type>> {
        let Some(extractor) = &self.property_type_extractor else {
            return Ok(None);
        };
        let key = format!("{current_class}::{attribute}");
        let cached = self
            .type_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key);
        if let Some(cached) = cached {
            return Ok(cached);
        }
        self.type_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .trim();
        let store = |ty: Option<Type>| {
            self.type_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key.clone(), ty.clone());
            ty
        };
        let context = symfony_property_info::Context::default();
        // asking PropertyInfo about attributes that the class doesn't have would fill its cache with each unknown key
        if let Some((declaring_class, name)) = get_declared_attribute(current_class, attribute)
            && let Some(ty) = extractor.get_type(&declaring_class, &name, &context)?
        {
            return Ok(store(Some(ty)));
        }
        if let Some(resolver) = &self.class_discriminator_resolver
            && let Some(mapping) = resolver.get_mapping_for_class(current_class)?
        {
            if mapping.get_type_property() == attribute {
                return Ok(store(Some(Type::string())));
            }
            for (_, mapped_class) in mapping.get_types_mapping() {
                if let Some((declaring_class, name)) =
                    get_declared_attribute(mapped_class, attribute)
                    && let Some(ty) = extractor.get_type(&declaring_class, &name, &context)?
                {
                    return Ok(store(Some(ty)));
                }
            }
        }
        Ok(store(None))
    }

    /// `getCacheKey($format, $context)`: `false` (here `Value::Bool(false)`)
    /// when the context cannot be serialized.
    pub fn get_cache_key(&self, format: Option<&str>, context: &Context) -> Value {
        let mut context = context.clone();
        let excluded = self
            .base
            .option(&context, EXCLUDE_FROM_CACHE_KEY)
            .cloned()
            .unwrap_or(Value::Null);
        if let Value::Array(excluded) = excluded {
            for key in excluded.values() {
                if let Some(key) = Key::from_value(key) {
                    context.remove(&key);
                }
            }
        }
        for key in [
            EXCLUDE_FROM_CACHE_KEY,
            OBJECT_TO_POPULATE,
            "cache_key",
            UNION_WORK,
            NOT_NORMALIZABLE_VALUE_EXCEPTIONS,
            EXTRA_ATTRIBUTES_EXCEPTIONS,
            "debug_trace_id",
            "deserialization_path",
        ] {
            context.unset(key);
        }
        let ignored = self
            .base
            .option(&context, IGNORED_ATTRIBUTES)
            .cloned()
            .unwrap_or(Value::Null);
        let mut data = PhpArray::new();
        data.insert("context", Value::Array(context));
        data.insert("ignored", ignored);
        php::serialized_hash(format.unwrap_or("").as_bytes(), &Value::Array(data))
            .map_or(Value::Bool(false), Value::from)
    }

    /// `getNestedAttributes($class, $context)`.
    fn get_nested_attributes(
        &self,
        class: &str,
        context: &Context,
    ) -> Result<Vec<(String, PropertyPath)>> {
        let Some(factory) = &self.base.class_metadata_factory else {
            return Ok(Vec::new());
        };
        if !factory.has_metadata_for(ClassOrObject::Class(class)) {
            return Ok(Vec::new());
        }
        let mut properties: Vec<(String, PropertyPath)> = Vec::new();
        let mut serialized_paths: Vec<(String, String)> = Vec::new();
        let class_metadata = factory.get_metadata_for(ClassOrObject::Class(class))?;
        let groups = self.base.get_groups(context);
        for metadata in class_metadata.get_attributes_metadata() {
            let Some(serialized_path) = metadata.get_serialized_path_for_groups(&groups) else {
                continue;
            };
            let name = metadata.get_name();
            let path_identifier = serialized_path.get_elements().join(",");
            if let Some((_, used)) = serialized_paths.iter().find(|(p, _)| *p == path_identifier) {
                return Err(Error::logic(format!(
                    "Duplicate serialized path: \"{path_identifier}\" used for properties \"{used}\" and \"{name}\"."
                )));
            }
            serialized_paths.push((path_identifier, name.to_owned()));
            properties.push((name.to_owned(), serialized_path.clone()));
        }
        Ok(properties)
    }

    /// `isMaxDepthReached($attributesMetadata, $class, $attribute,
    /// $context)`.
    fn is_max_depth_reached(
        &self,
        attributes_metadata: &[AttributeMetadata],
        class: &str,
        attribute: &str,
        context: &mut Context,
    ) -> Result<bool> {
        let Some(max_depth) = attributes_metadata
            .iter()
            .find(|m| m.get_name() == attribute)
            .and_then(AttributeMetadata::get_max_depth)
        else {
            return Ok(false);
        };
        let mut key_class = class.to_owned();
        if let Some(factory) = &self.base.class_metadata_factory {
            while let Some(parent) =
                php::class_info(&key_class).and_then(|info| info.parent().map(str::to_owned))
            {
                let parent_metadata = factory.get_metadata_for(ClassOrObject::Class(&parent))?;
                if parent_metadata
                    .attribute(attribute)
                    .and_then(AttributeMetadata::get_max_depth)
                    != Some(max_depth)
                {
                    break;
                }
                key_class = parent;
            }
        }
        let key = format!("depth_{key_class}::{attribute}");
        let Some(depth) = php::non_null(context, &key).cloned() else {
            context.insert(key.as_str(), Value::Int(1));
            return Ok(false);
        };
        if depth == Value::Int(max_depth) {
            return Ok(true);
        }
        let next = php2rs_compatibility_tools::value::ops::add(&depth, &Value::Int(1))
            .map_err(Error::php)?;
        context.insert(key.as_str(), next);
        Ok(false)
    }

    /// `updateData($data, $attribute, $attributeValue, $class, $format,
    /// $context, $attributeContext, $attributesMetadata, $groups)`.
    #[expect(clippy::too_many_arguments, reason = "upstream's method")]
    fn update_data(
        &self,
        data: PhpArray,
        attribute: &str,
        attribute_value: Value,
        class: &str,
        format: Option<&str>,
        context: &Context,
        attribute_context: &Context,
        attributes_metadata: Option<&[AttributeMetadata]>,
        groups: &[String],
    ) -> Result<PhpArray> {
        let mut data = data;
        if matches!(attribute_value, Value::Null)
            && self.base.flag(attribute_context, SKIP_NULL_VALUES, false)
        {
            return Ok(data);
        }
        // resolve the serialized names and paths with the groups of the top-level context, not the
        // ones a per-attribute #[Context] may override: when denormalizing, the name has to be
        // resolved before the attribute is known, so only the top-level groups can apply there,
        // and the name would not round trip otherwise
        if let Some(serialized_path) = attributes_metadata
            .and_then(|all| all.iter().find(|m| m.get_name() == attribute))
            .and_then(|metadata| metadata.get_serialized_path_for_groups(groups))
        {
            let accessor = PropertyAccess::create_property_accessor();
            let mut value = Value::Array(data);
            if accessor.is_readable(&value, PathArg::Path(serialized_path))?
                && !matches!(
                    accessor.get_value(&value, PathArg::Path(serialized_path))?,
                    Value::Null
                )
            {
                return Err(Error::logic(format!(
                    "The element you are trying to set is already populated: \"{}\".",
                    serialized_path.to_path_string()
                )));
            }
            accessor.set_value(&mut value, PathArg::Path(serialized_path), attribute_value)?;
            return Ok(match value {
                Value::Array(array) => array,
                _ => PhpArray::new(),
            });
        }
        let attribute = match &self.base.name_converter {
            Some(converter) => {
                let mut name_context = attribute_context.clone();
                match context.get_str(GROUPS) {
                    Some(groups) => name_context.insert(GROUPS, groups.clone()),
                    None => name_context.unset(GROUPS),
                }
                converter.normalize(attribute, Some(class), format, &name_context)?
            }
            None => attribute.to_owned(),
        };
        data.insert(attribute.as_str(), attribute_value);
        Ok(data)
    }

    /// `getMappedClass($data, $class, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `NotNormalizableValueException` when the type property is missing
    /// or invalid.
    pub fn get_mapped_class(
        &self,
        data: &PhpArray,
        class: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        if let Some(object) = extract_object_to_populate(class, context, Some(OBJECT_TO_POPULATE)) {
            let resolved_class = self.object_class(&object)?;
            if !php::instance_of(&object, &resolved_class) {
                // instantiateObject() populates the object only when it's an instance of the returned class
                return Ok(object.class().to_owned());
            }
            // Doctrine proxies declare public properties that the proxied class doesn't have
            if object.class() == resolved_class
                && php::instance_of(&object, "Doctrine\\Persistence\\Proxy")
                && let Some(parent) = php::class_info(object.class())
                    .and_then(|info| info.parent().map(str::to_owned))
            {
                return Ok(parent);
            }
            return Ok(resolved_class);
        }
        let Some(mapping) = self
            .class_discriminator_resolver
            .as_ref()
            .map(|resolver| resolver.get_mapping_for_class(class))
            .transpose()?
            .flatten()
        else {
            return Ok(class.to_owned());
        };
        let type_property = mapping.get_type_property();
        let type_key = match &self.base.name_converter {
            Some(converter) => converter.normalize(type_property, Some(class), format, context)?,
            None => type_property.to_owned(),
        };
        let path = match context.get_str("deserialization_path") {
            Some(path) if !matches!(path, Value::Null) => format!(
                "{}.{type_property}",
                path.to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned())
            ),
            _ => type_property.to_owned(),
        };
        let ty = php::non_null(data, &type_key)
            .or_else(|| php::non_null(data, type_property))
            .cloned()
            .or_else(|| mapping.get_default_type().map(Value::from));
        let Some(ty) = ty else {
            return Err(Error::for_unexpected_data_type(
                format!(
                    "Type property \"{type_property}\" not found for the abstract object \"{class}\"."
                ),
                &Value::Null,
                &["string"],
                Some(&path),
                false,
            ));
        };
        let type_string = match &ty {
            Value::String(s) => Some(s.to_string_lossy().into_owned()),
            Value::Object(object)
                if php::class_info(object.class())
                    .is_some_and(|info| info.has_method("__toString")) =>
            {
                php2rs_compatibility_tools::value::ops::to_string(&ty)
                    .ok()
                    .map(|s| s.to_string_lossy().into_owned())
            }
            _ => None,
        };
        let Some(type_string) = type_string else {
            return Err(Error::for_unexpected_data_type(
                format!(
                    "The type property \"{type_property}\" for the abstract object \"{class}\" must be a string or a stringable object."
                ),
                &ty,
                &["string"],
                Some(&path),
                false,
            ));
        };
        let Some(mapped_class) = mapping.get_class_for_type(&type_string) else {
            return Err(Error::for_unexpected_data_type(
                format!("The type \"{type_string}\" is not a valid value."),
                &ty,
                &["string"],
                Some(&path),
                true,
            ));
        };
        Ok(mapped_class.to_owned())
    }
}

/// `property_exists($class, $attribute)`.
fn property_exists(class: &str, attribute: &str) -> bool {
    php::class_info(class).is_some_and(|info| info.has_property(attribute))
}

/// `preg_match('/^[A-Z]{2,}/', $name)`.
fn starts_with_two_capitals(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_uppercase() && bytes[1].is_ascii_uppercase()
}

/// The name of the attribute a `set`/`get` method writes: `lcfirst()`
/// unless the property is named with its capital.
pub(crate) fn accessor_attribute_name(class: &str, name: &str) -> String {
    let lower = crate::mapping::loader::accessor_collision_resolver::lcfirst(name);
    if property_exists(class, &lower)
        || (!property_exists(class, name) && !starts_with_two_capitals(name))
    {
        lower
    } else {
        name.to_owned()
    }
}

/// `getDeclaredAttribute($class, $attribute)`: the class and name the
/// type extractor knows the attribute by.
fn get_declared_attribute(class: &str, attribute: &str) -> Option<(String, String)> {
    if property_exists(class, attribute) {
        return Some((class.to_owned(), attribute.to_owned()));
    }
    let info = php::class_info(class)?;
    if let Some(constructor) = info.get_method("__construct")
        && constructor.parameters.iter().any(|p| p.name == attribute)
    {
        return Some((class.to_owned(), attribute.to_owned()));
    }
    for prefix in ["get", "set"] {
        if let Some(method) = info.get_method(&format!("{prefix}{attribute}")) {
            // method names are case-insensitive, so the name is read from the method, the way ReflectionExtractor::getProperties() does
            let name = method.name.get(3..).unwrap_or_default();
            return Some((class.to_owned(), accessor_attribute_name(class, name)));
        }
    }
    // PropertyInfo doesn't resolve private properties of parent classes when asked about the child class
    for parent in &info.parents {
        if property_exists(parent, attribute) {
            return Some((parent.clone(), attribute.to_owned()));
        }
    }
    None
}

/// `isNullAllowed($class, $attribute)`: whether the declared types of the
/// property and of its setter accept null.
fn is_null_allowed(class: &str, attribute: &str) -> bool {
    let Some((class, name)) = get_declared_attribute(class, attribute) else {
        return false;
    };
    let Some(info) = php::class_info(&class) else {
        return false;
    };
    let property = info.get_property(&name).and_then(|p| p.ty.clone());
    let setter = info
        .get_method(&format!("set{name}"))
        .and_then(|method| method.parameters.first()?.ty.clone());
    // "mixed" doesn't tell more than no type at all, so the PHPDoc decides
    let types: Vec<_> = [property, setter]
        .into_iter()
        .flatten()
        .filter(|ty| ty.to_string() != "mixed")
        .collect();
    !types.is_empty()
        && types
            .iter()
            .all(php2rs_compatibility_tools::value::reflection::Type::allows_null)
}

/// `[$class => $class] + class_parents($class) + class_implements($class)`.
fn class_and_ancestors(class: &str) -> Vec<String> {
    let mut classes = vec![class.to_owned()];
    if let Some(info) = php::class_info(class) {
        for name in info.parents.iter().chain(&info.interfaces) {
            if !classes.iter().any(|c| c.eq_ignore_ascii_case(name)) {
                classes.push(name.clone());
            }
        }
    }
    classes
}

/// `new \ReflectionClass($class)`.
fn reflection_class(class: &str) -> Result<ClassInfo> {
    php::class_info(class).ok_or_else(|| {
        Error::php(Thrown::new(
            "ReflectionException",
            format!("Class \"{class}\" does not exist"),
            -1,
        ))
    })
}

/// The key of an attribute as the string PHP's `string $attribute`
/// parameters take.
fn key_name(key: &Key) -> String {
    crate::attribute::key_string(key)
}

/// `(string) $context['deserialization_path'] ?? null`.
fn deserialization_path(context: &Context) -> Option<String> {
    php::non_null(context, "deserialization_path")
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// The methods of `AbstractObjectNormalizer` that a subclass defines.
pub trait ObjectNormalizerBehavior: NormalizerBehavior {
    /// The normalizer's state.
    fn abstract_object_normalizer(&self) -> &AbstractObjectNormalizer;

    /// `extractAttributes($object, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What reading the object throws.
    fn extract_attributes(
        &self,
        object: &Object,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Vec<String>>;

    /// `getAttributeValue($object, $attribute, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What reading the attribute throws.
    fn get_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value>;

    /// `setAttributeValue($object, $attribute, $value, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What writing the attribute throws.
    fn set_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        value: Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<()>;

    /// `acceptsArrayForAttribute($class, $attribute, $context)`: the
    /// attribute is written into a target that accepts a plain array, in
    /// which case the declared collection class is not built.
    ///
    /// A target that cannot be inspected accepts arrays, so that it keeps
    /// receiving what it received before collection classes were built.
    ///
    /// # Errors
    ///
    /// What inspecting the target throws.
    fn accepts_array_for_attribute(
        &self,
        class: &str,
        attribute: &str,
        context: &Context,
    ) -> Result<bool> {
        let _ = (class, attribute, context);
        Ok(true)
    }

    /// `$this instanceof ObjectNormalizer`.
    fn is_object_normalizer(&self) -> bool {
        false
    }
}

/// `AbstractObjectNormalizer::supportsNormalization()`.
pub fn supports_normalization(data: &Value) -> bool {
    matches!(data, Value::Object(object) if !php::instance_of(object, "Traversable"))
}

/// `AbstractObjectNormalizer::supportsDenormalization()`.
///
/// # Errors
///
/// What the discriminator resolver throws.
pub fn supports_denormalization<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    ty: &str,
) -> Result<bool> {
    if php::class_exists(ty) {
        return Ok(true);
    }
    if !php::interface_exists(ty) {
        return Ok(false);
    }
    match &this
        .abstract_object_normalizer()
        .class_discriminator_resolver
    {
        Some(resolver) => Ok(resolver.get_mapping_for_class(ty)?.is_some()),
        None => Ok(false),
    }
}

/// `$context['cache_key']`, as a string (`false` gives `''`).
fn cache_key(context: &Context) -> String {
    match context.get_str("cache_key") {
        Some(Value::String(s)) => s.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// `AbstractObjectNormalizer::normalize()`.
///
/// # Errors
///
/// `InvalidArgumentException`, `CircularReferenceException`,
/// `LogicException`, and what reading the object and normalizing its
/// attributes throw.
#[expect(clippy::too_many_lines, reason = "upstream's method")]
pub fn normalize<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    data: &Value,
    format: Option<&str>,
    context: &Context,
) -> Result<Value> {
    let state = this.abstract_object_normalizer();
    let base = &state.base;
    let mut context = context.clone();
    context.insert("_read_attributes", Value::Bool(true));
    if !context.isset("cache_key") {
        let key = state.get_cache_key(format, &context);
        context.insert("cache_key", key);
    }
    base_fns::validate_callback_context(&context, "")?;
    let Value::Object(object) = data else {
        return Err(Error::invalid_argument(format!(
            "The data must be an object, \"{}\" given.",
            data.debug_type()
        )));
    };
    if base.is_circular_reference(object, &mut context) {
        return base.handle_circular_reference(object, format, &context);
    }
    let attributes = get_attributes(this, object, format, &context)?;
    let class = state.object_class(object)?;
    let class_metadata = match &base.class_metadata_factory {
        Some(factory) => Some(factory.get_metadata_for(ClassOrObject::Class(&class))?),
        None => None,
    };
    let attributes_metadata = class_metadata
        .as_ref()
        .map(|metadata| metadata.get_attributes_metadata());
    let max_depth_handler = match php::non_null(&context, MAX_DEPTH_HANDLER) {
        Some(handler) => {
            if !php::is_callable(handler) {
                return Err(Error::invalid_argument(format!(
                    "The \"{MAX_DEPTH_HANDLER}\" given in the context is not callable."
                )));
            }
            Some(handler.clone())
        }
        None => php::non_null(&base.default_context, MAX_DEPTH_HANDLER).cloned(),
    };
    let max_depth_enabled =
        attributes_metadata.is_some() && base.flag(&context, ENABLE_MAX_DEPTH, false);
    let discriminator_types = state.get_discriminator_types(ClassOrObject::Object(object))?;
    let mut stack: Vec<(String, Value, Context)> = Vec::new();
    for attribute in &attributes {
        let mut max_depth_reached = false;
        if let Some(attributes_metadata) = attributes_metadata.filter(|_| max_depth_enabled) {
            max_depth_reached =
                state.is_max_depth_reached(attributes_metadata, &class, attribute, &mut context)?;
            if max_depth_reached && max_depth_handler.is_none() {
                continue;
            }
        }
        let attribute_context =
            state.get_attribute_normalization_context(object, attribute, &context)?;
        let attribute_value = if let Some((_, ty)) = discriminator_types
            .iter()
            .find(|(property, _)| property == attribute)
        {
            ty.as_deref().map_or(Value::Null, Value::from)
        } else {
            match this.get_attribute_value(object, attribute, format, &attribute_context) {
                Ok(value) => value,
                Err(error) if error.is_property_access("UninitializedPropertyException") => {
                    if base.flag(&context, SKIP_UNINITIALIZED_VALUES, true) {
                        continue;
                    }
                    return Err(error);
                }
                Err(error) => return Err(error),
            }
        };
        let attribute_value = match (&max_depth_handler, max_depth_reached) {
            (Some(handler), true) => php::call(
                handler,
                &[
                    attribute_value,
                    data.clone(),
                    Value::from(attribute.as_str()),
                    format.map_or(Value::Null, Value::from),
                    Value::Array(attribute_context.clone()),
                ],
            )
            .map_err(Error::php)?,
            _ => attribute_value,
        };
        let value = base.apply_callbacks(
            attribute_value,
            ClassOrObject::Object(object),
            attribute,
            format,
            &attribute_context,
        )?;
        match stack.iter_mut().find(|(name, _, _)| name == attribute) {
            Some(entry) => {
                entry.1 = value;
                entry.2 = attribute_context;
            }
            None => stack.push((attribute.clone(), value, attribute_context)),
        }
    }

    let mut normalized_data = PhpArray::new();
    let groups = if attributes_metadata.is_some() {
        base.get_groups(&context)
    } else {
        Vec::new()
    };
    for (attribute, attribute_value, attribute_context) in stack {
        // with max depth, the contexts of the first loop miss the depth counters of the attributes that follow them
        let attribute_context = if max_depth_enabled {
            state.get_attribute_normalization_context(object, &attribute, &context)?
        } else {
            attribute_context
        };
        let serializer = base.serializer.get();
        let Some(normalizer) = serializer.as_ref().and_then(|s| s.as_normalizer()) else {
            if matches!(
                attribute_value,
                Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            ) {
                normalized_data = state.update_data(
                    normalized_data,
                    &attribute,
                    attribute_value,
                    &class,
                    format,
                    &context,
                    &attribute_context,
                    attributes_metadata,
                    &groups,
                )?;
                continue;
            }
            return Err(Error::logic(format!(
                "Cannot normalize attribute \"{attribute}\" because the injected serializer is not a normalizer."
            )));
        };
        let child_context = this.create_child_context(&attribute_context, &attribute, format)?;
        let value = normalizer.normalize(&attribute_value, format, &child_context)?;
        normalized_data = state.update_data(
            normalized_data,
            &attribute,
            value,
            &class,
            format,
            &context,
            &attribute_context,
            attributes_metadata,
            &groups,
        )?;
    }
    if base.flag(&context, PRESERVE_EMPTY_OBJECTS, false) && normalized_data.is_empty() {
        return Ok(Value::new_object(
            php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
        ));
    }
    Ok(Value::Array(normalized_data))
}

/// `AbstractObjectNormalizer::instantiateObject()`: the mapped class of
/// a discriminator map, then `AbstractNormalizer::instantiateObject()`.
///
/// # Errors
///
/// What resolving the class and creating the object throw.
pub fn instantiate_object<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    data: &mut PhpArray,
    class: &str,
    context: &mut Context,
    reflection_class: &ClassInfo,
    allowed_attributes: &AllowedAttributes,
    format: Option<&str>,
) -> Result<Object> {
    let mapped_class = this
        .abstract_object_normalizer()
        .get_mapped_class(data, class, format, context)?;
    if mapped_class != class {
        let info = reflection_class_of(&mapped_class)?;
        return this.instantiate_object(
            data,
            &mapped_class,
            context,
            &info,
            allowed_attributes,
            format,
        );
    }
    base_fns::instantiate_object(
        this,
        data,
        class,
        context,
        reflection_class,
        allowed_attributes,
        format,
    )
}

fn reflection_class_of(class: &str) -> Result<ClassInfo> {
    reflection_class(class)
}

/// `AbstractObjectNormalizer::getAttributes()`.
///
/// # Errors
///
/// What the metadata factory and the attribute extraction throw.
pub fn get_attributes<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    object: &Object,
    format: Option<&str>,
    context: &Context,
) -> Result<Vec<String>> {
    let state = this.abstract_object_normalizer();
    let class = state.object_class(object)?;
    let key = format!("{class}-{}", cache_key(context));
    let cached = state
        .attributes_cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key);
    if let Some(cached) = cached {
        return Ok(cached);
    }
    state
        .attributes_cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .trim();
    let caching = context.get_str("cache_key").is_some_and(Value::is_truthy);
    let allowed_attributes = this.get_allowed_attributes(ClassOrObject::Object(object), context)?;
    if let Some(allowed) = base_fns::names(&allowed_attributes) {
        if caching {
            state
                .attributes_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key, allowed.clone());
        }
        return Ok(allowed);
    }
    let mut attributes: Vec<String> = state
        .get_discriminator_types(ClassOrObject::Object(object))?
        .into_iter()
        .map(|(property, _)| property)
        .collect();
    attributes.extend(this.extract_attributes(object, format, context)?);
    if caching && !class.eq_ignore_ascii_case("stdClass") {
        state
            .attributes_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, attributes.clone());
    }
    Ok(attributes)
}

/// `AbstractObjectNormalizer::getAllowedAttributes()`: the parent's
/// answer plus the discriminator's type property.
///
/// # Errors
///
/// What the metadata factory and the discriminator resolver throw.
pub fn get_allowed_attributes<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    class_or_object: ClassOrObject<'_>,
    context: &Context,
) -> Result<AllowedAttributes> {
    let Some(mut allowed_attributes) =
        base_fns::get_allowed_attributes(this, class_or_object, context)?
    else {
        return Ok(None);
    };
    for (type_property, _) in this
        .abstract_object_normalizer()
        .get_discriminator_types(class_or_object)?
    {
        allowed_attributes.push(AttributeMetadata::new(&type_property));
    }
    Ok(Some(allowed_attributes))
}

/// `AbstractObjectNormalizer::isDiscriminatorTypeProperty()`.
///
/// # Errors
///
/// What the discriminator resolver throws.
pub fn is_discriminator_type_property(
    state: &AbstractObjectNormalizer,
    class_or_object: ClassOrObject<'_>,
    attribute: &str,
) -> Result<bool> {
    let Some(resolver) = &state.class_discriminator_resolver else {
        return Ok(false);
    };
    let class = class_or_object.class().to_owned();
    let cached = state
        .type_properties_cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class)
        .map(|properties| properties.contains(attribute));
    if let Some(cached) = cached {
        return Ok(cached);
    }
    let mut type_properties = HashSet::new();
    if let Some(mapping) = resolver.get_mapping_for_mapped_object(class_or_object)? {
        type_properties.insert(mapping.get_type_property().to_owned());
    }
    // getMappingForMappedObject() returns the innermost map only, while nested maps read one type property per level
    for mapped_class in class_and_ancestors(&class) {
        if let Some(mapping) = resolver.get_mapping_for_class(&mapped_class)? {
            type_properties.insert(mapping.get_type_property().to_owned());
        }
    }
    let found = type_properties.contains(attribute);
    state
        .type_properties_cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class, type_properties);
    Ok(found)
}

/// `AbstractObjectNormalizer::createChildContext()`.
pub fn create_child_context(
    state: &AbstractObjectNormalizer,
    parent_context: &Context,
    attribute: &str,
    format: Option<&str>,
) -> Context {
    let mut context = base_fns::create_child_context(&state.base, parent_context, attribute);
    match context.get_str("cache_key") {
        Some(key) if key.is_truthy() => {
            let key = format!(
                "{}-{attribute}",
                key.to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned())
            );
            context.insert("cache_key", Value::from(key));
        }
        Some(Value::Bool(false)) => {}
        _ => {
            let key = state.get_cache_key(format, &context);
            context.insert("cache_key", key);
        }
    }
    context
}

/// `removeNestedValue($path, $data)`.
fn remove_nested_value(path: &[String], data: PhpArray) -> PhpArray {
    let mut data = data;
    let Some((element, rest)) = path.split_first() else {
        return data;
    };
    let key = Key::from(element.as_str());
    let keep = if rest.is_empty() {
        None
    } else {
        match data.get(&key) {
            Some(Value::Array(inner)) if !inner.is_empty() => {
                let inner = remove_nested_value(rest, inner.clone());
                (!inner.is_empty()).then_some(inner)
            }
            _ => None,
        }
    };
    match keep {
        Some(inner) => data.insert(key, Value::Array(inner)),
        None => {
            data.remove(&key);
        }
    }
    data
}

/// `AbstractObjectNormalizer::denormalize()`.
///
/// # Errors
///
/// `NotNormalizableValueException`, `ExtraAttributesException`,
/// `LogicException`, `UnsupportedException`, and what creating and
/// writing the object throw.
#[expect(clippy::too_many_lines, reason = "upstream's method")]
pub fn denormalize<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    data: Value,
    ty: &str,
    format: Option<&str>,
    context: &Context,
) -> Result<Value> {
    if php::value_instance_of(&data, ty) {
        return Ok(data);
    }
    let state = this.abstract_object_normalizer();
    let base = &state.base;
    let mut context = context.clone();
    context.insert("_read_attributes", Value::Bool(false));
    if !context.isset("cache_key") {
        let key = state.get_cache_key(format, &context);
        context.insert("cache_key", key);
    }
    base_fns::validate_callback_context(&context, "")?;
    if matches!(data, Value::Null)
        && let Some(value_type) = context_type(&context, "value_type")
        && value_type.is_nullable()
    {
        return Ok(Value::Null);
    }
    // the key and value types describe the collection holding this object, not its attributes
    context.unset("key_type");
    context.unset("value_type");
    let mut data = data;
    // an empty element can stand for null, other scalars go to the "#" key
    if format == Some(XML)
        && !matches!(data, Value::Array(_))
        && (data != Value::from("")
            || !context
                .get_str("_union_member")
                .is_some_and(Value::is_truthy))
    {
        let mut wrapped = PhpArray::new();
        wrapped.insert("#", data);
        data = Value::Array(wrapped);
    } else if context.isset("_union_member") && !matches!(data, Value::Array(_) | Value::Object(_))
    {
        return Err(Error::new(
            Class::Unsupported,
            format!(
                "Data expected to be an array or an object to denormalize \"{ty}\" as a member of a union type, \"{}\" given.",
                data.debug_type()
            ),
        ));
    }
    context.unset("_union_member");
    if !context.isset(ENABLE_TYPE_CONVERSION) {
        context.insert(
            ENABLE_TYPE_CONVERSION,
            Value::Bool(format == Some(XML) || format == Some(CSV)),
        );
    }
    let mut normalized_data = this.prepare_for_denormalization(&data)?;
    let mut extra_attributes: Vec<String> = Vec::new();
    if let Some(work) = UnionWork::of(&context) {
        work.update(|work| {
            work.objects += 1;
            work.size += 1 + i64::try_from(normalized_data.len()).unwrap_or(i64::MAX - 1);
        });
    }
    let mut mapped_class = state.get_mapped_class(&normalized_data, ty, format, &context)?;

    // the parent normalizer passes the generic type of this object so that its template types can be resolved
    let template_types = state.get_template_types(
        &mapped_class,
        context_type(&context, "generic_type").as_ref(),
    )?;
    context.unset("generic_type");
    if template_types.is_empty() {
        context.unset("template_types");
    } else {
        let mut types = PhpArray::new();
        for (name, ty) in &template_types {
            types.insert(name.as_str(), Value::new_object(TypeValue(ty.clone())));
        }
        context.insert("template_types", Value::Array(types));
    }

    let nested_attributes = state.get_nested_attributes(&mapped_class, &context)?;
    let mut nested_data = PhpArray::new();
    let mut original_nested_data = PhpArray::new();
    let property_accessor = PropertyAccess::create_property_accessor_builder()
        .enable_exception_on_invalid_index()
        .get_property_accessor();
    for (property, serialized_path) in &nested_attributes {
        let value = match property_accessor.get_value(
            &Value::Array(normalized_data.clone()),
            PathArg::Path(serialized_path),
        ) {
            Ok(value) => value,
            Err(error) if error.class == symfony_property_access::Class::NoSuchIndex => continue,
            Err(error) => return Err(error.into()),
        };
        let converted_property = match &base.name_converter {
            Some(converter) => {
                converter.normalize(property, Some(&mapped_class), format, &context)?
            }
            None => property.clone(),
        };
        nested_data.insert(converted_property.as_str(), value.clone());
        original_nested_data.insert(property.as_str(), value);
        normalized_data = remove_nested_value(&serialized_path.get_elements(), normalized_data);
    }
    let mut merged = nested_data.clone();
    merged.union(&normalized_data);
    let mut normalized_data = merged;

    // Nested discriminator maps pick the class one level at a time
    let mut visited_classes = vec![mapped_class.clone()];
    loop {
        let next_class =
            state.get_mapped_class(&normalized_data, &mapped_class, format, &context)?;
        if visited_classes.contains(&next_class) {
            break;
        }
        visited_classes.push(next_class.clone());
        mapped_class = next_class;
    }

    let mut allowed_attributes = base_fns::names(
        &this.get_allowed_attributes(ClassOrObject::Class(&mapped_class), &context)?,
    );
    let mut excluded_type_properties: Vec<String> = Vec::new();
    if let (Some(allowed), Some(resolver)) = (
        allowed_attributes.as_mut(),
        &state.class_discriminator_resolver,
    ) {
        let mut type_properties: Vec<String> = state
            .get_discriminator_types(ClassOrObject::Class(&mapped_class))?
            .into_iter()
            .map(|(property, _)| property)
            .collect();
        for declaring_class in class_and_ancestors(&mapped_class) {
            if php::is_a(&declaring_class, ty)
                && let Some(mapping) = resolver.get_mapping_for_class(&declaring_class)?
            {
                allowed.push(mapping.get_type_property().to_owned());
                type_properties.push(mapping.get_type_property().to_owned());
            }
        }
        // A type property is read to pick the class, but it's written only when the metadata of the class and the context allow it
        // as in getAllowedAttributes(), ungrouped attributes belong to the synthesized groups
        let enable_default_groups = base.flag(&context, ENABLE_DEFAULT_GROUPS, false);
        let default_groups = base_fns::default_groups(&mapped_class);
        let groups = base_fns::with_default_groups(
            base.get_groups(&context),
            enable_default_groups,
            &default_groups,
        );
        let ignored_groups = base.get_ignored_groups(&context);
        // The type property doesn't pick the class of an existing object, so it needs a group like the other attributes
        let is_group_required =
            extract_object_to_populate(ty, &context, Some(OBJECT_TO_POPULATE)).is_some();
        for type_property in &type_properties {
            let attribute_metadata =
                base.get_attribute_metadata(ClassOrObject::Class(&mapped_class), type_property)?;
            let mut attribute_groups: &[String] = attribute_metadata
                .as_ref()
                .map_or(&[], |metadata| metadata.get_groups());
            if attribute_groups.is_empty() && enable_default_groups {
                attribute_groups = &default_groups;
            }
            let excluded = !this.is_allowed_attribute(
                ClassOrObject::Class(&mapped_class),
                type_property,
                format,
                &context,
            )? || attribute_metadata.as_ref().is_some_and(|metadata| {
                metadata.is_ignored() || attribute_groups.iter().any(|g| ignored_groups.contains(g))
            }) || (!groups.is_empty()
                && (is_group_required
                    || (attribute_metadata.is_some() && !attribute_groups.is_empty()))
                && !attribute_groups
                    .iter()
                    .map(String::as_str)
                    .chain(["*"])
                    .any(|g| groups.iter().any(|x| x == g)));
            if excluded && !excluded_type_properties.contains(type_property) {
                excluded_type_properties.push(type_property.clone());
            }
        }
        allowed.retain(|a| !excluded_type_properties.contains(a));
    }

    let original_normalized_data = normalized_data.clone();
    let allowed_metadata: AllowedAttributes = allowed_attributes
        .as_ref()
        .map(|names| names.iter().map(|n| AttributeMetadata::new(n)).collect());
    let info = reflection_class(&mapped_class)?;
    context.unset(DENORMALIZED_CONSTRUCTOR_ARGUMENTS);
    let object = this.instantiate_object(
        &mut normalized_data,
        &mapped_class,
        &mut context,
        &info,
        &allowed_metadata,
        format,
    )?;
    context.unset("template_types");
    let resolved_class = state.object_class(&object)?;
    let skip_invalid_attributes = base.flag(&context, SKIP_INVALID_ATTRIBUTES, false);
    // the arguments of a constructor that failed are denormalized already
    let denormalized_arguments = match context.get_str(DENORMALIZED_CONSTRUCTOR_ARGUMENTS) {
        Some(Value::Array(arguments)) => arguments.clone(),
        _ => PhpArray::new(),
    };
    context.unset(DENORMALIZED_CONSTRUCTOR_ARGUMENTS);
    let in_allowed = |attribute: &str, is_int: bool| {
        allowed_attributes
            .as_ref()
            .is_some_and(|allowed| !is_int && allowed.iter().any(|a| a == attribute))
    };

    let entries: Vec<(Key, Value)> = normalized_data
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (key, value) in entries {
        if has_enough_errors(&context) {
            break;
        }
        let mut converted_key: Option<String> = None;
        let denormalized = denormalized_arguments.get(&key).cloned();
        let mut attribute = key_name(&key);
        let mut is_int = matches!(key, Key::Int(_));
        if let Some(converter) = &base.name_converter {
            let not_converted = attribute.clone();
            attribute =
                converter.denormalize(&attribute, Some(&resolved_class), format, &context)?;
            is_int = false;
            if nested_data.isset(&not_converted) && !original_nested_data.isset(&attribute) {
                let elements = nested_attributes
                    .iter()
                    .find(|(p, _)| *p == not_converted)
                    .map_or_default(|(_, path)| path.get_elements().join("->"));
                return Err(Error::logic(format!(
                    "Duplicate values for key \"{not_converted}\" found. One value is set via the SerializedPath attribute: \"{elements}\", the other one is set via the SerializedName attribute: \"{attribute}\"."
                )));
            }
            if attribute == not_converted {
                let normalized_attribute =
                    converter.normalize(&attribute, Some(&resolved_class), format, &context)?;
                if normalized_attribute != attribute {
                    if !base.flag(&context, ALLOW_EXTRA_ATTRIBUTES, false)
                        && (allowed_attributes.is_none() || in_allowed(&attribute, false))
                    {
                        // Input was in wrong format (e.g., camelCase when snake_case expected)
                        extra_attributes.push(not_converted);
                        continue;
                    }
                    if original_normalized_data
                        .contains_key(&Key::from(normalized_attribute.as_str()))
                    {
                        // The key matching the serialized name is more specific, it wins over the one matching the property name
                        continue;
                    }

                    // In 9.0, skip the key like any other unknown one: report it as extra when extra attributes are not allowed, ignore it otherwise
                    converted_key = Some(normalized_attribute);
                }
            }
        }

        if (allowed_attributes.is_some() && !in_allowed(&attribute, is_int))
            || !this.is_allowed_attribute(
                ClassOrObject::Class(&resolved_class),
                &attribute,
                format,
                &context,
            )?
        {
            if !base.flag(&context, ALLOW_EXTRA_ATTRIBUTES, false)
                && !excluded_type_properties.contains(&attribute)
            {
                extra_attributes.push(attribute);
            }
            continue;
        }

        if let Some(converted_key) = converted_key {
            trigger_deprecation(
                b"symfony/serializer",
                b"8.2",
                format!("Denormalizing the \"{attribute}\" property of class \"{resolved_class}\" from its PHP name is deprecated and the key will be ignored in 9.0, use the \"{converted_key}\" key instead.").as_bytes(),
            );
        }

        let declared_attribute =
            state.get_attribute_for_metadata(&resolved_class, &attribute, &context)?;
        let mut attribute_context = base.get_attribute_denormalization_context(
            &resolved_class,
            &declared_attribute,
            &context,
        )?;
        // errors report the key as it was sent
        attribute_context.insert(
            "deserialization_path",
            Value::from(match deserialization_path(&context) {
                Some(path) if !path.is_empty() && path != "0" => format!("{path}.{attribute}"),
                _ => attribute.clone(),
            }),
        );

        let attribute_type = state.get_type(&resolved_class, &attribute)?;
        // normalizers without a type extractor may resolve types themselves and use the current value;
        // ObjectNormalizer doesn't use it untyped, and reading it could call any method named after the attribute
        if (attribute_type.is_some()
            || (state.property_type_extractor.is_none() && !this.is_object_normalizer()))
            && php::flag(
                &attribute_context,
                &base.default_context,
                DEEP_OBJECT_TO_POPULATE,
                false,
            )
        {
            let discriminator_mapping = match &state.class_discriminator_resolver {
                Some(resolver) => {
                    resolver.get_mapping_for_mapped_object(ClassOrObject::Object(&object))?
                }
                None => None,
            };
            let populate = match discriminator_mapping {
                Some(mapping) if mapping.get_type_property() == attribute => {
                    Ok(Value::new_object(mapping))
                }
                _ => this.get_attribute_value(&object, &attribute, format, &attribute_context),
            };
            match populate {
                Ok(value) => attribute_context.insert(OBJECT_TO_POPULATE, value),
                Err(error) if error.is_property_access("NoSuchPropertyException") => {}
                Err(error) if error.is_property_access("UninitializedPropertyException") => {
                    if !base.flag(&context, SKIP_UNINITIALIZED_VALUES, true) {
                        return Err(error);
                    }
                }
                Err(error) => return Err(error),
            }
        }

        let is_denormalized = denormalized.is_some();
        let mut value = denormalized.unwrap_or(value);
        let attribute_type = attribute_type.filter(|ty| {
            !matches!(value, Value::Null)
                || ty.is_nullable()
                || !is_null_allowed(&resolved_class, &attribute)
        });
        if let Some(attribute_type) = &attribute_type
            && !is_denormalized
        {
            let mut attribute_type = replace_template_types(attribute_type, &template_types)?;
            // a collection class becomes a plain array of its elements when the attribute is written into a target that accepts an array, so that only targets rejecting arrays get the collection object
            if let Some(array_type) = create_array_of_elements(&attribute_type)
                && this.accepts_array_for_attribute(
                    &resolved_class,
                    &attribute,
                    &attribute_context,
                )?
            {
                attribute_type = array_type;
            }
            match validate_and_denormalize(
                this,
                &attribute_type,
                &resolved_class,
                &attribute,
                value,
                format,
                &attribute_context,
            ) {
                Ok(denormalized) => value = denormalized,
                Err(exception) if base_fns::is_not_normalizable(&exception) => {
                    if skip_invalid_attributes {
                        continue;
                    }
                    if let Some(errors) = collector(&context, NOT_NORMALIZABLE_VALUE_EXCEPTIONS) {
                        errors.push(exception);
                        continue;
                    }
                    return Err(exception);
                }
                Err(error) => return Err(error),
            }
        }

        if !is_denormalized {
            value = base.apply_callbacks(
                value,
                ClassOrObject::Class(&resolved_class),
                &declared_attribute,
                format,
                &attribute_context,
            )?;
        }
        match this.set_attribute_value(&object, &attribute, value, format, &attribute_context) {
            Ok(()) => {}
            Err(exception) if base_fns::is_not_normalizable(&exception) => {
                if skip_invalid_attributes {
                    continue;
                }
                if let Some(errors) = collector(&context, NOT_NORMALIZABLE_VALUE_EXCEPTIONS) {
                    errors.push(exception);
                    continue;
                }
                return Err(exception);
            }
            Err(error) => return Err(error),
        }
    }

    let extra_attributes_collector = collector(&context, EXTRA_ATTRIBUTES_EXCEPTIONS);
    if !extra_attributes.is_empty()
        && (extra_attributes_collector.is_none() || !has_enough_errors(&context))
    {
        let path = deserialization_path(&context).unwrap_or_default();
        let extra_attribute_exception = Error::extra_attributes(
            extra_attributes
                .iter()
                .map(|extra_attribute| PropertyPath::append(&path, extra_attribute))
                .collect(),
        );
        match extra_attributes_collector {
            Some(errors) => errors.push(extra_attribute_exception),
            None => return Err(extra_attribute_exception),
        }
    }
    Ok(Value::Object(object))
}

/// `$context[$key]` when it is a `Type`.
fn context_type(context: &Context, key: &str) -> Option<Type> {
    match context.get_str(key) {
        Some(Value::Object(object)) => object.downcast_ref::<TypeValue>().map(|t| t.0.clone()),
        _ => None,
    }
}

/// `ctype_digit($text)`.
fn ctype_digit(text: &[u8]) -> bool {
    !text.is_empty() && text.iter().all(u8::is_ascii_digit)
}

/// `$type->isIdentifiedBy($identifier)`.
fn identified_by(ty: &Type, identifier: TypeIdentifier) -> bool {
    ty.is_identified_by(&[Identifier::Type(identifier)])
}

/// `while ($type instanceof WrappingTypeInterface) $type =
/// $type->getWrappedType();`
fn base_type(ty: &Type) -> &Type {
    let mut ty = ty;
    while let Some(wrapped) = ty.get_wrapped_type() {
        ty = wrapped;
    }
    ty
}

/// `hasScalarElements($collectionValueBaseType, $collectionValueType)`.
fn has_scalar_elements(collection_value_base_type: &Type, collection_value_type: &Type) -> bool {
    let mut base = collection_value_base_type.clone();
    if base.get_type_identifier() == Some(TypeIdentifier::Array) && matches!(base, Type::Builtin(_))
    {
        let mut value_type = collection_value_type.clone();
        loop {
            value_type = match &value_type {
                Type::Nullable(nullable) => nullable.get_wrapped_type().clone(),
                other => match other.as_collection() {
                    Some(collection) => collection.get_collection_value_type(),
                    None => break,
                },
            };
        }
        base = value_type;
    }
    matches!(base, Type::Builtin(_))
        && matches!(
            base.get_type_identifier(),
            Some(
                TypeIdentifier::Bool
                    | TypeIdentifier::Float
                    | TypeIdentifier::Int
                    | TypeIdentifier::String
            )
        )
}

/// `$path ? sprintf('%s[%s]', $path, $key) : "[$key]"`.
fn element_path(path: Option<&str>, key: &str) -> String {
    match path {
        Some(path) if !path.is_empty() && path != "0" => format!("{path}[{key}]"),
        _ => format!("[{key}]"),
    }
}

/// `$failedMember`: what the first type of a union that collected errors
/// gave, and these errors with the list they belong to.
struct FailedMember {
    value: Value,
    errors: Vec<(Arc<ErrorCollector>, Vec<Error>)>,
}

/// What the type loop of `validateAndDenormalize()` does after one try.
enum Step {
    Return(Value),
    /// `continue 2`: the next type of the union.
    Next,
    /// The data did not match: the loop goes on.
    Mismatch,
}

/// `validateAndDenormalize($type, $currentClass, $attribute, $data,
/// $format, $context)`.
///
/// # Errors
///
/// `NotNormalizableValueException`, `LogicException` and what
/// denormalizing the value throws.
#[expect(clippy::too_many_lines, reason = "upstream's method")]
pub fn validate_and_denormalize<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    ty: &Type,
    current_class: &str,
    attribute: &str,
    data: Value,
    format: Option<&str>,
    context: &Context,
) -> Result<Value> {
    let state = this.abstract_object_normalizer();
    let base = &state.base;
    let mut expected_types: Vec<String> = Vec::new();
    let add_expected = |expected: &mut Vec<String>, name: String| {
        if !expected.contains(&name) {
            expected.push(name);
        }
    };
    let mut ty = ty;
    while let Type::Template(template) = ty {
        ty = template.get_wrapped_type();
    }
    let ty = ty;
    let is_union = ty.as_union().is_some();
    let mut types: Vec<Type> = Vec::new();
    let mut queue: VecDeque<Type> = VecDeque::from([ty.clone()]);
    while let Some(candidate) = queue.pop_front() {
        if let Type::Template(template) = &candidate {
            queue.push_front(template.get_wrapped_type().clone());
            continue;
        }
        if let Some(union) = candidate.as_union() {
            for member in union.get_types().iter().rev() {
                queue.push_front(member.clone());
            }
            continue;
        }
        types.push(candidate);
    }

    let mut e: Option<Error> = None;
    let mut extra_attributes_exception: Option<Error> = None;
    let mut missing_constructor_arguments_exception: Option<Error> = None;
    let mut filter_bool_failed = false;
    let mut failed_member: Option<FailedMember> = None;
    let enforce_types = !base.flag(context, DISABLE_TYPE_ENFORCEMENT, false);
    let type_conversion = base.flag(context, ENABLE_TYPE_CONVERSION, false);
    let filter_bool = context.get_str(FILTER_BOOL).is_some_and(Value::is_truthy);
    let path = deserialization_path(context);
    let original_data = data;
    let mut data = original_data.clone();

    let is_union_type = types.len()
        > if matches!(ty, Type::Nullable(_)) {
            2
        } else {
            1
        };
    let work = is_union_type.then(|| UnionWork::of(context).unwrap_or_default());
    let union_context = work.as_ref().map(|work| {
        let object: Object = work.clone();
        let mut shared = context.clone();
        shared.insert(UNION_WORK, Value::Object(object));
        shared
    });
    let context = union_context.as_ref().unwrap_or(context);
    let counts = || work.as_ref().map_or_default(|work| work.get());
    let start = counts();
    let mut redo = 0;

    for candidate in &types {
        // each type of a union gets the data as given, not as changed for the previous type
        data = original_data.clone();
        if matches!(data, Value::Null) && ty.is_nullable() {
            return Ok(Value::Null);
        }
        let before = counts();
        // A type is skipped when a nested union skipped one, or when too many nested values were denormalized again
        let skip = redo != 0
            && (before.skipped > start.skipped
                || before.redone - start.redone
                    > MAX_UNION_REDO_RATIO.max(i64::try_from(types.len()).unwrap_or(i64::MAX))
                        * before.new_size_since(start));
        let (collection_key_type, collection_value_type) = match candidate.as_collection() {
            Some(collection) => (
                Some(collection.get_collection_key_type()),
                Some(collection.get_collection_value_type()),
            ),
            None => (None, None),
        };
        let is_list = candidate
            .as_collection()
            .is_some_and(CollectionType::is_list);
        let mut generic_type = find_generic_type(candidate).cloned();
        let t = base_type(candidate);

        if let Type::Intersection(intersection) = t {
            if let Value::Object(object) = &data {
                let matches_intersection = intersection.get_types().iter().all(|intersected| {
                    intersected.is_object_type()
                        && intersected
                            .get_class_name()
                            .is_some_and(|class| php::instance_of(object, class))
                });
                if matches_intersection {
                    return Ok(data);
                }
            }
            add_expected(&mut expected_types, t.to_string());
            continue;
        }

        // the class of a collection of known elements, e.g. "Collection" for "Collection<int, User>", is built from the elements once they are denormalized
        let collection_class = collection_value_type
            .as_ref()
            .filter(|value_type| !identified_by(value_type, TypeIdentifier::Mixed))
            .and_then(|_| t.get_class_name());
        let build = |elements: Value| -> Result<Step> {
            build_collection(
                this,
                collection_class,
                elements,
                attribute,
                format,
                context,
                collection_key_type.as_ref(),
                collection_value_type.as_ref(),
            )
            .map(Step::Return)
        };

        // Fix a collection that contains the only one element
        // This is special to xml format only
        // An array with non-int keys is such an element only when the collection accepts int keys, and either rejects string keys or accepts array or object elements
        if format == Some(XML)
            && let (Some(key_type), Some(value_type)) =
                (&collection_key_type, &collection_value_type)
            && !identified_by(value_type, TypeIdentifier::Mixed)
        {
            let single = match &data {
                Value::Array(array) => {
                    !matches!(array.first(), Some((Key::Int(_), _)))
                        && identified_by(key_type, TypeIdentifier::Int)
                        && (!identified_by(key_type, TypeIdentifier::String)
                            || value_type.is_identified_by(&[
                                Identifier::Type(TypeIdentifier::Array),
                                Identifier::Type(TypeIdentifier::Iterable),
                                Identifier::Type(TypeIdentifier::Object),
                            ]))
                }
                _ => true,
            };
            if single {
                data = Value::Array(if data == Value::from("") {
                    PhpArray::new()
                } else {
                    PhpArray::list([data])
                });
            }
        }

        let mut type_identifier = t.get_type_identifier().unwrap_or(TypeIdentifier::Mixed);
        let mut class: Option<String> = None;
        let attempt = (|| -> Result<Step> {
            // In XML and CSV all basic datatypes are represented as strings, it is e.g. not possible to determine,
            // if a value is meant to be a string, float, int or a boolean value from the serialized representation.
            // That's why we have to transform the values, if one of these non-string basic datatypes is expected.
            if let Value::String(text) = &data
                && type_conversion
            {
                let text = text.clone();
                let bytes = text.as_bytes();
                if bytes.is_empty() {
                    if type_identifier == TypeIdentifier::Array {
                        return Ok(Step::Return(Value::Array(PhpArray::new())));
                    }
                    if type_identifier == TypeIdentifier::String {
                        return Ok(Step::Return(Value::from("")));
                    }
                }
                let shown = text.to_string_lossy().into_owned();
                match type_identifier {
                    TypeIdentifier::Bool => {
                        // according to https://www.w3.org/TR/xmlschema-2/#boolean, valid representations are "false", "true", "0" and "1"
                        if bytes == b"false" || bytes == b"0" {
                            data = Value::Bool(false);
                        } else if bytes == b"true" || bytes == b"1" {
                            data = Value::Bool(true);
                        } else if filter_bool {
                            // defer to the FILTER_BOOL handling below, which accepts more representations (e.g. "on"/"off")
                        } else if enforce_types {
                            return Err(Error::for_unexpected_data_type(
                                format!(
                                    "The type of the \"{attribute}\" attribute for class \"{current_class}\" must be bool (\"{shown}\" given)."
                                ),
                                &data,
                                &["bool"],
                                path.as_deref(),
                                false,
                            ));
                        }
                    }
                    TypeIdentifier::Int => {
                        let digits = bytes.strip_prefix(b"-").unwrap_or(bytes);
                        if ctype_digit(digits)
                            && matches!(
                                php2rs_compatibility_tools::value::ops::add(&data, &Value::Int(0)),
                                Ok(Value::Int(_))
                            )
                        {
                            data =
                                Value::Int(php2rs_compatibility_tools::value::ops::to_int(&data));
                        } else if enforce_types {
                            return Err(Error::for_unexpected_data_type(
                                format!(
                                    "The type of the \"{attribute}\" attribute for class \"{current_class}\" must be int (\"{shown}\" given)."
                                ),
                                &data,
                                &["int"],
                                path.as_deref(),
                                false,
                            ));
                        }
                    }
                    TypeIdentifier::Float => {
                        if php::is_numeric(&data) {
                            let unsigned: &[u8] = {
                                let mut b = bytes;
                                while let Some(rest) = b.strip_prefix(b"-") {
                                    b = rest;
                                }
                                b
                            };
                            if identified_by(ty, TypeIdentifier::Int)
                                && ctype_digit(unsigned)
                                && matches!(
                                    php2rs_compatibility_tools::value::ops::add(
                                        &data,
                                        &Value::Int(0)
                                    ),
                                    Ok(Value::Int(_))
                                )
                            {
                                // an integer string goes to the int member of the union, like a JSON integer
                                return Ok(Step::Next);
                            }
                            return Ok(Step::Return(Value::Float(
                                php2rs_compatibility_tools::value::ops::to_float(&data),
                            )));
                        }
                        data = match bytes {
                            b"NaN" => Value::Float(f64::NAN),
                            b"INF" => Value::Float(f64::INFINITY),
                            b"-INF" => Value::Float(f64::NEG_INFINITY),
                            _ if enforce_types => {
                                return Err(Error::for_unexpected_data_type(
                                    format!(
                                        "The type of the \"{attribute}\" attribute for class \"{current_class}\" must be float (\"{shown}\" given)."
                                    ),
                                    &data,
                                    &["float"],
                                    path.as_deref(),
                                    false,
                                ));
                            }
                            _ => data.clone(),
                        };
                    }
                    _ => {}
                }
            }

            if php::is_numeric(&data) && format == Some(XML) {
                // encoder parsed them wrong, so they might need to be transformed back
                match type_identifier {
                    TypeIdentifier::String => {
                        return Ok(Step::Return(Value::from(
                            php2rs_compatibility_tools::value::ops::to_string(&data)
                                .map_err(Error::php)?,
                        )));
                    }
                    TypeIdentifier::Float => {
                        if matches!(data, Value::Int(_)) && identified_by(ty, TypeIdentifier::Int) {
                            return Ok(Step::Next);
                        }
                        return Ok(Step::Return(Value::Float(
                            php2rs_compatibility_tools::value::ops::to_float(&data),
                        )));
                    }
                    _ => {}
                }
            }

            if is_list && matches!(&data, Value::Array(array) if !array.is_list()) {
                // In 9.0, throw a NotNormalizableValueException instead of triggering a deprecation
                trigger_deprecation(
                    b"symfony/serializer",
                    b"8.2",
                    format!("Denormalizing an array that is not a list into the \"{attribute}\" property of class \"{current_class}\" is deprecated.").as_bytes(),
                );
            }

            let mut child_context_extra: Vec<(&str, Value)> = Vec::new();
            let object_or_builtin = |t: &Type| -> (TypeIdentifier, Option<String>) {
                if t.is_object_type() {
                    (
                        TypeIdentifier::Object,
                        t.get_class_name().map(str::to_owned),
                    )
                } else {
                    (
                        t.get_type_identifier().unwrap_or(TypeIdentifier::Mixed),
                        None,
                    )
                }
            };
            if let Some(collection_value_type) = &collection_value_type {
                let collection_value_base_type = base_type(collection_value_type);
                if collection_value_base_type.is_object_type() {
                    type_identifier = TypeIdentifier::Object;
                    class = Some(format!(
                        "{}[]",
                        collection_value_base_type
                            .get_class_name()
                            .unwrap_or_default()
                    ));
                    child_context_extra.push((
                        "key_type",
                        collection_key_type
                            .clone()
                            .map_or(Value::Null, |t| Value::new_object(TypeValue(t))),
                    ));
                    child_context_extra.push((
                        "value_type",
                        Value::new_object(TypeValue(collection_value_type.clone())),
                    ));
                    generic_type = find_generic_type(collection_value_type).cloned();
                } else if let (Some(_), Some(collection_key_type)) =
                    (collection_value_base_type.as_union(), &collection_key_type)
                {
                    let Value::Array(elements) = &data else {
                        return Err(Error::for_unexpected_data_type(
                            format!(
                                "The type of the \"{attribute}\" attribute for class \"{current_class}\" must be one of \"array\" (\"{}\" given).",
                                data.debug_type()
                            ),
                            &data,
                            &["array"],
                            path.as_deref(),
                            false,
                        ));
                    };
                    if skip {
                        if let Some(work) = &work {
                            work.update(|work| work.skipped += 1);
                        }
                        add_expected(&mut expected_types, type_identifier.value().to_owned());
                        return Ok(Step::Next);
                    }
                    let key_types: Vec<String> = match collection_key_type.as_union() {
                        Some(union) => union.get_types().iter().map(ToString::to_string).collect(),
                        None => vec![collection_key_type.to_string()],
                    };
                    let mut result = PhpArray::new();
                    for (key, value) in elements.iter() {
                        let mut child = this.create_child_context(context, attribute, format)?;
                        let key_text = key_name(key);
                        let element_path = element_path(path.as_deref(), &key_text);
                        child.insert("deserialization_path", Value::from(element_path.as_str()));
                        let key_value = key.to_value();
                        if !collection_key_type
                            .accepts(&key_value)
                            .map_err(Error::php)?
                        {
                            return Err(Error::for_unexpected_data_type(
                                format!(
                                    "The type of the key \"{key_text}\" must be \"{}\" (\"{}\" given).",
                                    key_types.join("\", \""),
                                    key_value.debug_type()
                                ),
                                &key_value,
                                &key_types.iter().map(String::as_str).collect::<Vec<_>>(),
                                Some(&element_path),
                                true,
                            ));
                        }
                        // the wrapped type is passed on so that a nullable element type keeps accepting null
                        let denormalized = validate_and_denormalize(
                            this,
                            collection_value_type,
                            current_class,
                            attribute,
                            value.clone(),
                            format,
                            &child,
                        )?;
                        result.insert(key.clone(), denormalized);
                    }
                    if let Some(work) = &work {
                        work.update(|work| work.redone += redo.min(work.new_size_since(before)));
                    }
                    return build(Value::Array(result));
                } else if let Value::Array(elements) = &data
                    && has_scalar_elements(collection_value_base_type, collection_value_type)
                {
                    // elements of a scalar collection are converted and enforced with the very same rules as any other value
                    let mut result = PhpArray::new();
                    let mut child_context: Option<Context> = None;
                    let value_type_identifier = collection_value_base_type.get_type_identifier();
                    let value_is_nullable = collection_value_type.is_nullable();
                    // a union that still has another viable member must fail over to it instead of reporting elements,
                    // and nothing is reported when the attribute is skipped
                    let errors = collector(context, NOT_NORMALIZABLE_VALUE_EXCEPTIONS);
                    let collect_element_errors = errors.is_some()
                        && !base.flag(context, SKIP_INVALID_ATTRIBUTES, false)
                        && types
                            .iter()
                            .filter(|t| !identified_by(t, TypeIdentifier::Null))
                            .count()
                            == 1;
                    for (key, value) in elements.iter() {
                        if collect_element_errors && has_enough_errors(context) {
                            // the errors collected so far are reported without denormalizing the remaining items
                            break;
                        }
                        // values that already have the expected type are the common case, keep them as is
                        let keep = if matches!(value, Value::Null) {
                            value_is_nullable
                        } else {
                            match value_type_identifier {
                                Some(TypeIdentifier::Bool) => matches!(value, Value::Bool(_)),
                                Some(TypeIdentifier::Float) => matches!(value, Value::Float(_)),
                                Some(TypeIdentifier::Int) => matches!(value, Value::Int(_)),
                                // a nested collection is an array already, its own elements still have to be checked
                                Some(TypeIdentifier::Array) => false,
                                _ => matches!(value, Value::String(_)),
                            }
                        };
                        if keep {
                            result.insert(key.clone(), value.clone());
                            continue;
                        }
                        let child = match child_context.take() {
                            Some(child) => child,
                            None => this.create_child_context(context, attribute, format)?,
                        };
                        let mut child = child;
                        let key_text = key_name(key);
                        let element_path = element_path(path.as_deref(), &key_text);
                        child.insert("deserialization_path", Value::from(element_path));
                        // the wrapped type is passed on so that a nullable element type keeps accepting null
                        match validate_and_denormalize(
                            this,
                            collection_value_type,
                            current_class,
                            attribute,
                            value.clone(),
                            format,
                            &child,
                        ) {
                            Ok(denormalized) => result.insert(key.clone(), denormalized),
                            Err(exception) => {
                                if !collect_element_errors
                                    || !base_fns::is_not_normalizable(&exception)
                                {
                                    return Err(exception);
                                }
                                // report every offending element, the way nested objects already do
                                if let Some(errors) = &errors {
                                    errors.push(exception);
                                }
                            }
                        }
                        child_context = Some(child);
                    }
                    return build(Value::Array(result));
                } else if matches!(collection_value_base_type, Type::Builtin(_))
                    && collection_value_base_type.get_type_identifier()
                        == Some(TypeIdentifier::Array)
                {
                    // get inner type for any nested array
                    let unwrap_nullable = |t: Type| match t {
                        Type::Nullable(nullable) => nullable.get_wrapped_type().clone(),
                        other => other,
                    };
                    let mut inner_type = unwrap_nullable(collection_value_type.clone());
                    // note that it will break for any other builtinType
                    let mut dimensions = "[]".to_owned();
                    while let Some(collection) = inner_type.as_collection() {
                        dimensions.push_str("[]");
                        inner_type = unwrap_nullable(collection.get_collection_value_type());
                    }
                    let inner_generic_type = find_generic_type(&inner_type).cloned();
                    let inner_type = base_type(&inner_type).clone();
                    if inner_type.is_object_type() {
                        // the builtinType is the inner one and the class is the class followed by []...[]
                        type_identifier = TypeIdentifier::Object;
                        class = Some(format!(
                            "{}{dimensions}",
                            inner_type.get_class_name().unwrap_or_default()
                        ));
                        child_context_extra.push((
                            "key_type",
                            collection_key_type
                                .clone()
                                .map_or(Value::Null, |t| Value::new_object(TypeValue(t))),
                        ));
                        child_context_extra.push((
                            "value_type",
                            Value::new_object(TypeValue(collection_value_type.clone())),
                        ));
                        generic_type = inner_generic_type;
                    } else {
                        // default fallback (keep it as array)
                        (type_identifier, class) = object_or_builtin(t);
                    }
                } else {
                    (type_identifier, class) = object_or_builtin(t);
                }
            } else {
                (type_identifier, class) = object_or_builtin(t);
            }

            add_expected(
                &mut expected_types,
                match (&class, type_identifier) {
                    (Some(class), TypeIdentifier::Object) if !class.is_empty() => class.clone(),
                    _ => type_identifier.value().to_owned(),
                },
            );
            if type_identifier == TypeIdentifier::Object
                && let Some(class) = &class
            {
                if php::value_instance_of(&data, class) {
                    return Ok(Step::Return(data.clone()));
                }
                let serializer = base.serializer.get();
                let Some(denormalizer) = serializer.as_ref().and_then(|s| s.as_denormalizer())
                else {
                    return Err(Error::logic(format!(
                        "Cannot denormalize attribute \"{attribute}\" for class \"{class}\" because injected serializer is not a denormalizer."
                    )));
                };
                let mut child_context = context.clone();
                for (key, value) in &child_context_extra {
                    child_context.insert(*key, value.clone());
                }
                let mut child_context =
                    this.create_child_context(&child_context, attribute, format)?;
                if let Some(generic_type) = generic_type.take() {
                    child_context
                        .insert("generic_type", Value::new_object(TypeValue(generic_type)));
                }
                if is_union && !matches!(data, Value::Array(_) | Value::Object(_)) {
                    // object normalizers leave a scalar to the other types of the union instead of building an empty object from it
                    child_context.insert("_union_member", Value::Bool(ty.is_nullable()));
                }
                if skip {
                    if let Some(work) = &work {
                        work.update(|work| work.skipped += 1);
                    }
                } else if denormalizer.supports_denormalization(
                    &data,
                    class,
                    format,
                    &child_context,
                )? {
                    let collectors: Vec<(Arc<ErrorCollector>, usize)> = if is_union_type {
                        [
                            NOT_NORMALIZABLE_VALUE_EXCEPTIONS,
                            EXTRA_ATTRIBUTES_EXCEPTIONS,
                        ]
                        .into_iter()
                        .filter_map(|key| collector(context, key))
                        .map(|errors| {
                            let count = errors.len();
                            (errors, count)
                        })
                        .collect()
                    } else {
                        Vec::new()
                    };
                    let value =
                        denormalizer.denormalize(data.clone(), class, format, &child_context)?;
                    // the errors that a type of a union collects make it fail, so that the next types are tried
                    let errors: Vec<_> = collectors
                        .into_iter()
                        .map(|(collector, count)| {
                            let errors = collector.split_off(count);
                            (collector, errors)
                        })
                        .collect();
                    let first = errors
                        .iter()
                        .find_map(|(_, errors)| errors.first())
                        .cloned();
                    if let Some(error) = first {
                        failed_member.get_or_insert(FailedMember { value, errors });
                        return Err(error);
                    }
                    if let Some(work) = &work {
                        work.update(|work| work.redone += redo.min(work.new_size_since(before)));
                    }
                    return build(value);
                }
            }

            // JSON only has a Number type corresponding to both int and float PHP types.
            // PHP's json_encode, JavaScript's JSON.stringify, Go's json.Marshal as well as most other JSON encoders convert
            // floating-point numbers like 12.0 to 12 (the decimal part is dropped when possible).
            // PHP's json_decode automatically converts Numbers without a decimal part to integers.
            // To circumvent this behavior, integers are converted to floats when denormalizing JSON based formats and when
            // a float is expected, unless int is accepted as well.
            if type_identifier == TypeIdentifier::Float
                && let Value::Int(int) = data
                && !identified_by(ty, TypeIdentifier::Int)
                && format.is_some_and(|f| f.contains(JSON))
            {
                #[expect(clippy::cast_precision_loss, reason = "PHP's (float) cast")]
                return Ok(Step::Return(Value::Float(int as f64)));
            }

            if type_identifier == TypeIdentifier::Bool
                && matches!(data, Value::String(_) | Value::Int(_))
                && filter_bool
            {
                if let Some(filtered) = php::filter_bool(&data) {
                    return Ok(Step::Return(Value::Bool(filtered)));
                }
                filter_bool_failed = true;
            }

            let data_matches_expected_type = match type_identifier {
                TypeIdentifier::Array => matches!(data, Value::Array(_)),
                TypeIdentifier::Bool => matches!(data, Value::Bool(_)),
                TypeIdentifier::Callable => php::is_callable(&data),
                TypeIdentifier::False => data == Value::Bool(false),
                TypeIdentifier::Float => matches!(data, Value::Float(_)),
                TypeIdentifier::Int => matches!(data, Value::Int(_)),
                TypeIdentifier::Iterable => php::is_iterable(&data),
                TypeIdentifier::Mixed => true,
                TypeIdentifier::Null => matches!(data, Value::Null),
                TypeIdentifier::Object => {
                    matches!(data, Value::Object(_)) && !identified_by(t, TypeIdentifier::Array)
                }
                TypeIdentifier::Resource => matches!(data, Value::Resource(_)),
                TypeIdentifier::String => matches!(data, Value::String(_)),
                TypeIdentifier::True => data == Value::Bool(true),
                _ => false,
            };
            if data_matches_expected_type {
                return Ok(Step::Return(data.clone()));
            }
            Ok(Step::Mismatch)
        })();
        match attempt {
            Ok(Step::Return(value)) => return Ok(value),
            Ok(Step::Next | Step::Mismatch) => {}
            Err(unsupported) if matches!(unsupported.class, Class::Unsupported) => {
                // a type that does not accept the data has no error of its own to report
                if !is_union {
                    return Err(unsupported);
                }
            }
            Err(error)
                if base_fns::is_not_normalizable(&error)
                    || error.is_a(
                        "Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException",
                    ) =>
            {
                if !is_union {
                    return Err(error);
                }
                add_expected(
                    &mut expected_types,
                    match (&class, type_identifier) {
                        (Some(class), TypeIdentifier::Object) if !class.is_empty() => class.clone(),
                        _ => type_identifier.value().to_owned(),
                    },
                );
                e = Some(error);
            }
            Err(error) if matches!(error.class, Class::ExtraAttributes { .. }) => {
                if !is_union {
                    return Err(error);
                }
                if extra_attributes_exception.is_none() {
                    extra_attributes_exception = Some(error.clone());
                }
                e = Some(error);
            }
            Err(error) if matches!(error.class, Class::MissingConstructorArguments { .. }) => {
                if !is_union {
                    return Err(error);
                }
                if missing_constructor_arguments_exception.is_none() {
                    missing_constructor_arguments_exception = Some(error.clone());
                }
                e = Some(error);
            }
            Err(error) => return Err(error),
        }

        if let Some(work) = &work {
            let after = work.get();
            let size = after.new_size_since(before);
            work.update(|work| work.redone += redo.min(size));
            if after.objects - before.objects > 1 {
                // This type failed after it denormalized nested objects, so the next types denormalize these objects again
                redo = redo.max(size);
            }
        }
    }

    if let Some(failed) = failed_member {
        // no type accepts the data: report the errors of the first one that collected some
        for (collector, errors) in failed.errors {
            for error in errors {
                collector.push(error);
            }
        }
        return Ok(failed.value);
    }
    if data == Value::from("") && (format == Some(XML) || format == Some(CSV)) && ty.is_nullable() {
        return Ok(Value::Null);
    }
    if let Some(exception) = extra_attributes_exception {
        return Err(exception);
    }
    if let Some(exception) = missing_constructor_arguments_exception {
        return Err(exception);
    }
    if let Some(exception) = e
        && (!is_union || matches!(ty, Type::Nullable(_)))
    {
        return Err(exception);
    }
    if !enforce_types {
        return Ok(data);
    }
    if filter_bool_failed && ty.is_nullable() {
        return Ok(Value::Null);
    }
    let expected: Vec<&str> = expected_types.iter().map(String::as_str).collect();
    Err(Error::for_unexpected_data_type(
        format!(
            "The type of the \"{attribute}\" attribute for class \"{current_class}\" must be one of \"{}\" (\"{}\" given).",
            expected.join("\", \""),
            data.debug_type()
        ),
        &data,
        &expected,
        Some(path.as_deref().unwrap_or(attribute)),
        false,
    ))
}

/// `AbstractObjectNormalizer::denormalizeParameter()`.
///
/// # Errors
///
/// What denormalizing the argument throws.
pub fn denormalize_parameter<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    class: &ClassInfo,
    parameter: &ParameterInfo,
    parameter_name: &str,
    parameter_data: Value,
    context: &Context,
    format: Option<&str>,
) -> Result<Value> {
    let state = this.abstract_object_normalizer();
    let ty = if state.property_type_extractor.is_none() {
        None
    } else if parameter.kind == ParameterKind::Variadic {
        // the type of the property describes the whole list, each item is checked against the type of the parameter below
        parameter.ty.as_ref().map(|_| Type::mixed())
    } else {
        state.get_type(&class.name, parameter_name)?
    };
    let Some(mut ty) = ty else {
        return base_fns::denormalize_parameter(
            this,
            class,
            parameter,
            parameter_name,
            parameter_data,
            context,
            format,
        );
    };
    ty = replace_template_types(&ty, &context_template_types(context))?;
    if let Some(parameter_type) = &parameter.ty {
        let declaring_class = class
            .constructor()
            .map_or(class.name.as_str(), |c| c.class.as_str());
        // resolving "self" and "parent" needs only the class names
        let type_context = TypeContext::new(declaring_class, declaring_class);
        let resolved_parameter_type =
            ReflectionTypeResolver.resolve(&Subject::Type(parameter_type), Some(&type_context))?;
        let current = ty.clone();
        if resolved_parameter_type.is_satisfied_by(&|t: &Type| match t {
            Type::Builtin(builtin)
                if matches!(
                    builtin.get_type_identifier(),
                    TypeIdentifier::Array | TypeIdentifier::Iterable
                ) =>
            {
                !identified_by(&current, TypeIdentifier::Array)
                    && !identified_by(&current, TypeIdentifier::Iterable)
                    && !current.is_satisfied_by(&|c: &Type| c.as_collection().is_some())
            }
            Type::Builtin(builtin)
                if !matches!(
                    builtin.get_type_identifier(),
                    TypeIdentifier::Null | TypeIdentifier::Mixed
                ) =>
            {
                !identified_by(&current, builtin.get_type_identifier())
            }
            other if other.is_object_type() => other
                .get_class_name()
                .is_some_and(|name| !current.is_identified_by(&[Identifier::Name(name)])),
            _ => false,
        }) {
            ty = resolved_parameter_type;
        }
    }
    // The constructor builds the collection itself when its parameter accepts a plain array: denormalize the elements into an array instead of building the collection class.
    if accepts_array_in_type(parameter.ty.as_ref())
        && let Some(array_type) = create_array_of_elements(&ty)
    {
        ty = array_type;
    }
    let parameter_data = validate_and_denormalize(
        this,
        &ty,
        &class.name,
        parameter_name,
        parameter_data,
        format,
        context,
    )?;
    let parameter_data = state.base.apply_callbacks(
        parameter_data,
        ClassOrObject::Class(&class.name),
        parameter_name,
        format,
        context,
    )?;
    Ok(base_fns::apply_filter_bool(
        parameter,
        parameter_data,
        context,
    ))
}

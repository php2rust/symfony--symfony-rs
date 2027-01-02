//! Port of Symfony\Component\ObjectMapper\ObjectMapper.php: the object to
//! object mapper.
//!
//! PHP's `WeakMap`s become identity maps: the objects already mapped
//! during one `map()` call (the recursion cache), and the lazy ghosts
//! whose constructor has not run yet. A nested object is mapped into a
//! lazy ghost ([`php::new_lazy_ghost`]) that maps on first access.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper ObjectMapper.php

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::args::{self, Parameter};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, MethodInfo, ParameterKind, PropertyInfo, Visibility, engine,
};
use php2rs_compatibility_tools::value::value::same_object;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use psr_container::ContainerInterface;
#[cfg(feature = "property-access")]
use symfony_property_access::{PathArg, PropertyAccessorInterface};

use crate::class_hierarchy::{get_all_properties, get_property_from_hierarchy};
use crate::condition::class_rule_condition_callable_interface;
use crate::exception::{Class, Error, Result};
use crate::metadata::{
    ClassMetadata, ClassMetadataFactoryInterface, ConstructorParameterMetadata,
    EnumMappingMetadataFactory, Mapping, ObjectMapperMetadataFactoryInterface, PropertyMetadata,
    PropertyMetadataFactoryInterface, PropertyNameCollectionFactoryInterface, PropertyReadability,
    PropertyTypeMappingMetadataFactory, ReflectionClassMetadataFactory,
    ReflectionObjectMapperMetadataFactory, ReflectionPropertyMetadataFactory,
    ReflectionPropertyNameCollectionFactory,
};
use crate::object_mapper_interface::{ObjectMapperInterface, Target, mapper_value};
use crate::{
    condition_callable_interface, mapping_aware_transform_callable_interface,
    object_mapper_aware_interface, php, transform_callable_interface,
};

/// `Symfony\Component\ObjectMapper\ObjectMapper`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapper";

/// `Symfony\Component\VarExporter\LazyObjectInterface`.
const LAZY_OBJECT_INTERFACE: &str = "Symfony\\Component\\VarExporter\\LazyObjectInterface";

/// The property accessor a mapper reads and writes with.
#[cfg(feature = "property-access")]
pub type PropertyAccessor = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// A service locator (`Psr\Container\ContainerInterface`).
pub type Locator = Arc<dyn ContainerInterface>;

/// An identity map from source objects to what they were mapped to
/// (`\WeakMap`).
///
/// A lazy ghost holds the map until it is initialized, so the map does not
/// keep the mapped objects alive: a mapped object that nothing else holds
/// is mapped again.
#[derive(Clone, Default)]
struct ObjectMap(Arc<Mutex<Vec<(Object, WeakObject)>>>);

type WeakObject = Weak<dyn PhpObject>;

impl ObjectMap {
    fn get(&self, key: &Object) -> Option<Object> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(k, _)| same_object(k, key))
            .and_then(|(_, v)| v.upgrade())
    }

    fn insert(&self, key: &Object, value: &Object) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let value = Arc::downgrade(value);
        match entries.iter_mut().find(|(k, _)| same_object(k, key)) {
            Some(entry) => entry.1 = value,
            None => entries.push((key.clone(), value)),
        }
    }
}

/// The property of the target a value is mapped into.
struct Destination<'a> {
    /// The target before the transforms of its class.
    declared_target: &'a Object,
    property: &'a str,
    /// The class the property is typed with.
    property_class: Option<&'a str>,
    /// The class the constructor parameter is typed with, when the value is
    /// passed to the constructor.
    parameter_class: Option<&'a str>,
    ctor_arguments: &'a [(String, Value)],
    /// Whether the mapper can write the property with an assignment.
    writable: bool,
    /// What an earlier mapping gave the property.
    merge_into: Option<&'a Object>,
}

/// What a mapper is built from (`ObjectMapper::__construct()`'s
/// arguments).
#[derive(Default, Clone)]
pub struct Config {
    /// `$metadataFactory` (default: a [`ReflectionObjectMapperMetadataFactory`]
    /// in an [`EnumMappingMetadataFactory`] in a
    /// [`PropertyTypeMappingMetadataFactory`]).
    pub metadata_factory: Option<Arc<dyn ObjectMapperMetadataFactoryInterface>>,
    /// `$propertyAccessor`.
    #[cfg(feature = "property-access")]
    pub property_accessor: Option<PropertyAccessor>,
    /// `$transformCallableLocator`.
    pub transform_callable_locator: Option<Locator>,
    /// `$conditionCallableLocator`.
    pub condition_callable_locator: Option<Locator>,
    /// `$objectMapper`: the mapper nested objects are mapped with.
    pub object_mapper: Option<Arc<dyn ObjectMapperInterface>>,
    /// `$classMetadataFactory`.
    pub class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
    /// `$propertyNameCollectionFactory`.
    pub property_name_collection_factory: Option<Arc<dyn PropertyNameCollectionFactoryInterface>>,
    /// `$propertyMetadataFactory`.
    pub property_metadata_factory: Option<Arc<dyn PropertyMetadataFactoryInterface>>,
}

/// The values that no mapping gives, by target property: the value,
/// whether the property is writable, and its metadata.
type ImplicitValues = Vec<(String, (Value, bool, Arc<PropertyMetadata>))>;

/// The metadata of the properties of one source and target pair by name.
type PairMetadata = Arc<Mutex<HashMap<String, Arc<PropertyMetadata>>>>;

/// The pairs by source and target class.
type PropertyMetadataMap = Arc<Mutex<HashMap<(String, String), PairMetadata>>>;

/// `final class ObjectMapper implements ObjectMapperInterface,
/// ObjectMapperAwareInterface`.
pub struct ObjectMapper {
    metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    #[cfg(feature = "property-access")]
    property_accessor: Option<PropertyAccessor>,
    transform_callable_locator: Option<Locator>,
    condition_callable_locator: Option<Locator>,
    #[expect(clippy::struct_field_names, reason = "upstream's $objectMapper")]
    object_mapper: Option<Arc<dyn ObjectMapperInterface>>,
    class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
    property_name_collection_factory: Arc<dyn PropertyNameCollectionFactoryInterface>,
    property_metadata_factory: Arc<dyn PropertyMetadataFactoryInterface>,
    /// Saves a call to the property metadata factory for each property of
    /// each mapped object.
    property_metadata: PropertyMetadataMap,
    /// Tracks recursive references.
    object_map: Mutex<Option<ObjectMap>>,
    /// Lazy ghosts created by this mapper whose constructor has not run
    /// yet.
    pending_construction: Mutex<Vec<Object>>,
    me: Weak<Self>,
}

impl ObjectMapper {
    /// `new ObjectMapper()`.
    pub fn new() -> Arc<Self> {
        Self::with_config(Config::default())
    }

    /// `new ObjectMapper(...)` with the given arguments.
    pub fn with_config(config: Config) -> Arc<Self> {
        let metadata_factory = config.metadata_factory.unwrap_or_else(|| {
            let factory = EnumMappingMetadataFactory::new(Arc::new(
                ReflectionObjectMapperMetadataFactory::new(),
            ));
            #[cfg(feature = "property-access")]
            let factory =
                factory.with_property_accessor(config.property_accessor.as_ref(), None, None);
            Arc::new(PropertyTypeMappingMetadataFactory::new(Arc::new(factory)))
        });
        let class_metadata_factory = config.class_metadata_factory.unwrap_or_else(|| {
            Arc::new(ReflectionClassMetadataFactory::new(Arc::clone(
                &metadata_factory,
            )))
        });
        let property_metadata_factory = config.property_metadata_factory.unwrap_or_else(|| {
            let factory = ReflectionPropertyMetadataFactory::new(
                Arc::clone(&metadata_factory),
                Arc::clone(&class_metadata_factory),
            );
            #[cfg(feature = "property-access")]
            let factory =
                factory.with_property_accessor(config.property_accessor.clone(), None, None);
            Arc::new(factory)
        });
        Arc::new_cyclic(|me| Self {
            metadata_factory,
            #[cfg(feature = "property-access")]
            property_accessor: config.property_accessor,
            transform_callable_locator: config.transform_callable_locator,
            condition_callable_locator: config.condition_callable_locator,
            object_mapper: config.object_mapper,
            class_metadata_factory,
            property_name_collection_factory: config
                .property_name_collection_factory
                .unwrap_or_else(|| Arc::new(ReflectionPropertyNameCollectionFactory::new())),
            property_metadata_factory,
            property_metadata: Arc::default(),
            object_map: Mutex::new(None),
            pending_construction: Mutex::new(Vec::new()),
            me: me.clone(),
        })
    }

    fn this(&self) -> Arc<Self> {
        #[expect(
            clippy::expect_used,
            reason = "a mapper is only reachable through its Arc"
        )]
        self.me.upgrade().expect("the mapper is alive")
    }

    /// `$this->objectMapper ?? $this`.
    fn mapper(&self) -> Arc<dyn ObjectMapperInterface> {
        self.object_mapper
            .clone()
            .unwrap_or_else(|| self.this() as Arc<dyn ObjectMapperInterface>)
    }

    /// `withObjectMapper($objectMapper)`: a clone that maps nested objects
    /// with `object_mapper`.
    pub fn with_object_mapper(&self, object_mapper: Arc<dyn ObjectMapperInterface>) -> Arc<Self> {
        let object_map = self
            .object_map
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Arc::new_cyclic(|me| Self {
            metadata_factory: self.metadata_factory.clone(),
            #[cfg(feature = "property-access")]
            property_accessor: self.property_accessor.clone(),
            transform_callable_locator: self.transform_callable_locator.clone(),
            condition_callable_locator: self.condition_callable_locator.clone(),
            object_mapper: Some(object_mapper),
            class_metadata_factory: self.class_metadata_factory.clone(),
            property_name_collection_factory: self.property_name_collection_factory.clone(),
            property_metadata_factory: self.property_metadata_factory.clone(),
            property_metadata: self.property_metadata.clone(),
            object_map: Mutex::new(object_map),
            pending_construction: Mutex::new(Vec::new()),
            me: me.clone(),
        })
    }

    /// `map($source, $target)`.
    ///
    /// # Errors
    ///
    /// See [`ObjectMapperInterface::map`].
    pub fn map(&self, source: &Object, target: Target) -> Result<Object> {
        let mut construct_target = false;
        if let Target::Object(target) = &target {
            let mut pending = self
                .pending_construction
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(index) = pending.iter().position(|o| same_object(o, target)) {
                pending.remove(index);
                construct_target = true;
            }
        }
        let current = self
            .object_map
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(object_map) = current {
            return self.do_map(source, target, &object_map, construct_target);
        }
        let object_map = ObjectMap::default();
        *self
            .object_map
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(object_map.clone());
        let result = self.do_map(source, target, &object_map, construct_target);
        *self
            .object_map
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        result
    }

    /// The metadata of the properties of `source` for `target`, as this
    /// mapper has read it so far.
    fn pair_metadata(&self, source: &Object, target: &Object) -> PairMetadata {
        let key = (source.class().to_owned(), target.class().to_owned());
        Arc::clone(
            self.property_metadata
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(key)
                .or_default(),
        )
    }

    /// `$pairMetadata[$property] ??= $this->propertyMetadataFactory->create(…)`.
    fn property_metadata(
        &self,
        pair: &PairMetadata,
        source: &Object,
        target: &Object,
        property: &str,
    ) -> Result<Arc<PropertyMetadata>> {
        let known = pair
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(property)
            .cloned();
        if let Some(metadata) = known {
            return Ok(metadata);
        }
        let metadata = self
            .property_metadata_factory
            .create(source, target, property)?;
        pair.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(property.to_owned(), Arc::clone(&metadata));
        Ok(metadata)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one method upstream, kept in its order"
    )]
    fn do_map(
        &self,
        source: &Object,
        target: Target,
        object_map: &ObjectMap,
        construct_target: bool,
    ) -> Result<Object> {
        // the class metadata is keyed by the target too: resolving it from
        // the source alone still needs the metadata factory
        let mut metadata = None;
        let mut map = None;
        let target = match target {
            Target::None => {
                let mappings = self
                    .metadata_factory
                    .create(source, None, &PhpArray::new())?;
                map = self.get_map_target(&mappings, &Value::Null, source, None, true)?;
                metadata = Some(mappings);
                map.as_ref()
                    .and_then(|m| m.target.clone())
                    .filter(|t| !t.is_empty() && t != "0")
                    .map_or(Target::None, Target::Class)
            }
            other => other,
        };
        let mapping_to_object = matches!(target, Target::Object(_));
        let target_refl: ClassInfo = match &target {
            Target::None => {
                return Err(Error::mapping(format!(
                    "Mapping target not found for source \"{}\".",
                    php::debug_type(source)
                )));
            }
            Target::Class(class) => {
                if !php::class_exists(class) {
                    return Err(Error::mapping(format!(
                        "Mapping target class \"{class}\" does not exist for source \"{}\".",
                        php::debug_type(source)
                    )));
                }
                // a transform can map an object that is already mapped, or
                // that is being mapped
                if let Some(mapped) = object_map.get(source)
                    && php::instance_of(&mapped, class)
                {
                    return Ok(mapped);
                }
                php::class_info(class)
                    .ok_or_else(|| Error::mapping(format!("Class \"{class}\" does not exist")))?
            }
            Target::Object(object) => php::object_info(object),
        };
        let declared_target = match &target {
            Target::Object(object) => object.clone(),
            _ => php::new_instance_without_constructor(&target_refl.name)?,
        };
        let mut mapped_target = declared_target.clone();
        let class_metadata = self
            .class_metadata_factory
            .create(source, &declared_target)?;
        let pair = self.pair_metadata(source, &declared_target);
        let property_metadata =
            |name: &str| self.property_metadata(&pair, source, &declared_target, name);

        let has_metadata = if let Some(metadata) = &metadata {
            !metadata.is_empty()
        } else {
            map = self.get_map_target(
                &filter_metadata_by_target(&class_metadata.class_mappings, &target),
                &Value::Null,
                source,
                None,
                false,
            )?;
            !class_metadata.class_mappings.is_empty()
        };
        if !has_metadata && !class_metadata.class_mappings_from_target.is_empty() {
            map = self.get_map_target(
                &class_metadata.class_mappings_from_target,
                &Value::Null,
                source,
                None,
                false,
            )?;
        }

        if let Some(m) = map.as_ref().filter(|m| m.has_transform()) {
            let values_before = Value::Array(php::object_vars(&mapped_target));
            mapped_target =
                match self.apply_transforms(m, Value::Object(mapped_target), source, None)? {
                    Value::Object(object) => object,
                    other => {
                        return Err(Error::new(
                            Class::MappingTransform,
                            format!(
                                "Cannot map \"{}\" to a non-object target of type \"{}\".",
                                php::debug_type(source),
                                other.debug_type()
                            ),
                        ));
                    }
                };
            if same_object(&mapped_target, &declared_target)
                && target_refl.constructor().is_some_and(MethodInfo::is_public)
                && Value::Array(php::object_vars(&mapped_target)).identical(&values_before)
            {
                map = None;
            }
        }
        let has_transform = map.as_ref().is_some_and(Mapping::has_transform);

        if !php::instance_of(&mapped_target, &target_refl.name) {
            return Err(Error::mapping(format!(
                "Expected the mapped object to be an instance of \"{}\" but got \"{}\".",
                target_refl.name,
                php::debug_type(&mapped_target)
            )));
        }

        // a child class returned by a transform can have setters that the
        // metadata of the declared target does not know about
        let same_class = mapped_target
            .class()
            .eq_ignore_ascii_case(declared_target.class());
        let write_directly = !self.has_property_accessor() || same_class;

        object_map.insert(source, &mapped_target);
        initialize_lazy_object(source)?;
        let source_vars = OnceCell::new();
        let construct_target = construct_target || !mapping_to_object;
        let mut ctor_arguments: Vec<(String, Value)> = Vec::new();
        // the parameters whose argument the source gives
        let mut source_arguments: Vec<(&str, &ConstructorParameterMetadata)> = Vec::new();
        let mut ctor_parameter_classes: HashMap<&str, &str> = HashMap::new();
        let mut merged_into_target = false;
        let mut property_parameters: Vec<&str> = Vec::new();
        if construct_target {
            for (name, parameter) in &class_metadata.constructor_parameters {
                if has_transform && parameter.is_property() {
                    property_parameters.push(name);
                    continue;
                }
                if parameter.read_only && php::is_initialized(&mapped_target, name) {
                    continue;
                }
                if let Some(class) = &parameter.class {
                    ctor_parameter_classes.insert(name, class);
                }
                let metadata = property_metadata(name)?;
                let value = if self.is_readable(source, name, metadata.readability, &source_vars)? {
                    source_arguments.push((name, parameter));
                    self.get_raw_value(
                        source,
                        name,
                        metadata.source_declared,
                        metadata.readability,
                    )?
                } else if parameter.has_default {
                    get_default_value(&target_refl, name, parameter)?
                } else if parameter.variadic {
                    Value::Array(PhpArray::new())
                } else {
                    Value::Null
                };
                set(&mut ctor_arguments, name, value);
            }
        }

        // the properties of a virtual proxy are unset, their values are in
        // the proxied instance
        let real_source = if php::instance_of(source, LAZY_OBJECT_INTERFACE) {
            match engine::call(source, "initializeLazyObject", &[])? {
                Value::Object(instance) => instance,
                _ => source.clone(),
            }
        } else {
            source.clone()
        };

        let mut map_to_properties: Vec<(String, (Value, bool))> = Vec::new();
        let target_name = target_refl.name.as_str();
        let mut explicit_targets: HashSet<String> = HashSet::new();
        let mut merge_targets: HashMap<String, Object> = HashMap::new();
        let mut mapped_properties: HashSet<String> = HashSet::new();
        let mut implicit_values: ImplicitValues = Vec::new();
        let mut rejected_targets: Vec<&str> = Vec::new();
        let iterated = if class_metadata.read_metadata_from_target {
            &declared_target
        } else {
            source
        };
        let property_names = self.property_name_collection_factory.create(iterated)?;
        let all_metadata = property_names
            .iter()
            .map(|name| property_metadata(name))
            .collect::<Result<Vec<_>>>()?;
        for (property_name, metadata) in property_names.iter().zip(&all_metadata) {
            for property_mapping in &metadata.mappings {
                let mapping = &property_mapping.mapping;
                let source_property_name = property_mapping.source_property.as_str();
                let target_property_name = property_mapping.target_property.as_str();
                if mapping.for_target_class().is_some() {
                    // like when metadata is read from the target, a target
                    // property that has mappings isn't copied by name
                    mapped_properties.insert(target_property_name.to_owned());
                }
                if matches!(mapping.if_, Value::Bool(false)) {
                    rejected_targets.push(target_property_name);
                    continue;
                }
                let mut condition = None;
                if mapping.has_condition() {
                    let f = self.get_callable(
                        &mapping.if_,
                        self.condition_callable_locator.as_ref(),
                        Some(condition_callable_interface::INTERFACE),
                    )?;
                    let is_class_rule = matches!(&f, Value::Object(o) if php::instance_of(o, class_rule_condition_callable_interface::INTERFACE));
                    if !is_class_rule {
                        condition = Some(f);
                    } else if !call(&f, Value::Null, source, Some(&mapped_target))?.is_truthy() {
                        rejected_targets.push(target_property_name);
                        continue;
                    }
                }
                if property_mapping.source_declared
                    && !self.is_readable(
                        source,
                        source_property_name,
                        property_mapping.source_readability,
                        &source_vars,
                    )?
                {
                    continue;
                }
                let source_value = self.get_raw_value(
                    source,
                    source_property_name,
                    property_mapping.source_declared,
                    property_mapping.source_readability,
                )?;
                if let Some(f) = &condition
                    && !call(f, source_value.clone(), source, Some(&mapped_target))?.is_truthy()
                {
                    rejected_targets.push(target_property_name);
                    continue;
                }
                let writable = write_directly && property_mapping.target_writable;
                let value = self.get_source_value(
                    (source, &mapped_target),
                    source_value.clone(),
                    object_map,
                    Some(mapping),
                    &Destination {
                        declared_target: &declared_target,
                        property: target_property_name,
                        property_class: property_mapping.target_property_class.as_deref(),
                        parameter_class: ctor_parameter_classes.get(target_property_name).copied(),
                        ctor_arguments: &ctor_arguments,
                        writable,
                        merge_into: merge_targets.get(target_property_name),
                    },
                )?;
                // a later mapping of the same property must not write into
                // an object copied as is from the source
                match (&value, &source_value) {
                    (Value::Object(o), Value::Object(from)) if same_object(o, from) => {
                        merge_targets.remove(target_property_name);
                    }
                    (Value::Object(object), _) => {
                        merge_targets.insert(target_property_name.to_owned(), object.clone());
                    }
                    _ => {
                        merge_targets.remove(target_property_name);
                    }
                }
                explicit_targets.insert(target_property_name.to_owned());
                self.store_value(
                    (target_name, target_property_name),
                    &mut map_to_properties,
                    &mut ctor_arguments,
                    value,
                    writable,
                    property_mapping.target_setter.as_deref(),
                )?;
            }

            // a mapping that a target class declares doesn't rename this
            // property
            if metadata
                .mappings
                .iter()
                .any(|m| m.mapping.for_target_class().is_none())
            {
                mapped_properties.insert(property_name.clone());
                continue;
            }

            if metadata.target_has_property {
                if mapped_properties.contains(property_name)
                    || !self.is_readable(
                        source,
                        property_name,
                        metadata.readability,
                        &source_vars,
                    )?
                {
                    continue;
                }
                if metadata.initialized_key.is_some()
                    && !php::is_initialized(source, property_name)
                    && !php::is_initialized(&real_source, property_name)
                {
                    continue;
                }
                let writable = write_directly && metadata.target_writable;
                let raw = self.get_raw_value(
                    source,
                    property_name,
                    metadata.source_declared,
                    metadata.readability,
                )?;
                let value = self.get_source_value(
                    (source, &mapped_target),
                    raw,
                    object_map,
                    metadata.same_name_mapping.as_ref(),
                    &Destination {
                        declared_target: &declared_target,
                        property: property_name,
                        property_class: metadata.target_property_class.as_deref(),
                        parameter_class: ctor_parameter_classes
                            .get(property_name.as_str())
                            .copied(),
                        ctor_arguments: &ctor_arguments,
                        writable,
                        merge_into: None,
                    },
                )?;
                set(
                    &mut implicit_values,
                    property_name,
                    (value, writable, Arc::clone(metadata)),
                );
                continue;
            }

            if !metadata.mappings.is_empty()
                || !self.may_hold_nested_source(
                    source,
                    get_property_from_hierarchy(&php::object_info(iterated), property_name)
                        .as_ref(),
                    target_name,
                )?
                || !self.is_readable(
                    source,
                    property_name,
                    metadata.merge_readability,
                    &source_vars,
                )?
            {
                continue;
            }

            let raw_value = self.get_raw_value(
                source,
                property_name,
                metadata.source_declared,
                metadata.merge_readability,
            )?;
            if let Value::Object(raw) = &raw_value
                // a self-referencing relation maps to the same target by
                // definition, merging it would overwrite the target with
                // the related object's values
                && !php::instance_of(raw, source.class())
                // a lazy ghost created by another property doesn't map the
                // object until it's initialized
                && object_map.get(raw).is_none_or(|mapped| {
                    !same_object(&mapped, &mapped_target)
                        && php::is_uninitialized_lazy_object(&mapped)
                })
                && self.maps_to(raw, target_name)?
            {
                merged_into_target = true;
                self.mapper()
                    .map(raw, Target::Object(mapped_target.clone()))?;
            }
        }

        // a target property can be mapped from a source property that comes
        // after the one of the same name
        implicit_values.retain(|(name, _)| !mapped_properties.contains(name));
        let is_implicit = |name: &str| implicit_values.iter().any(|(n, _)| n == name);

        // another mapping can provide the constructor argument of a rejected
        // target, so it's removed only now
        for name in &rejected_targets {
            if !explicit_targets.contains(*name) && !is_implicit(name) {
                remove(&mut ctor_arguments, name);
            }
        }

        for (name, (value, writable, metadata)) in &implicit_values {
            if !explicit_targets.contains(name) {
                self.store_value(
                    (target_name, name),
                    &mut map_to_properties,
                    &mut ctor_arguments,
                    value.clone(),
                    *writable,
                    metadata.target_setter.as_deref(),
                )?;
            }
        }

        for (name, parameter) in &source_arguments {
            let (name, parameter) = (*name, *parameter);
            if has_transform
                || explicit_targets.contains(name)
                || mapped_properties.contains(name)
                || is_implicit(name)
            {
                continue;
            }
            let Some((_, value)) = ctor_arguments.iter().find(|(n, _)| n == name) else {
                continue;
            };
            let metadata = property_metadata(name)?;
            let (mapping, parameter_class) = if parameter.is_property() {
                let mapping = metadata.same_name_mapping.as_ref();
                if !matches!(value, Value::Object(_))
                    && !mapping.is_some_and(Mapping::has_transform)
                {
                    continue;
                }
                (mapping, None)
            } else {
                // only a value that the declared types reject is mapped
                let is_rejected = metadata.target_has_property
                    && matches!(value, Value::Object(object)
                        if [&parameter.class, &metadata.target_property_class]
                            .into_iter()
                            .flatten()
                            .any(|class| !php::instance_of(object, class)));
                if !is_rejected {
                    continue;
                }
                // the transform of the property is left out because it
                // expects a value of the property's type
                (None, parameter.class.as_deref())
            };
            let value = self.get_source_value(
                (source, &mapped_target),
                value.clone(),
                object_map,
                mapping,
                &Destination {
                    declared_target: &declared_target,
                    property: name,
                    property_class: metadata.target_property_class.as_deref(),
                    parameter_class,
                    ctor_arguments: &ctor_arguments,
                    writable: write_directly && metadata.target_writable,
                    merge_into: None,
                },
            )?;
            set(&mut ctor_arguments, name, value);
        }

        for name in property_parameters {
            let metadata = property_metadata(name)?;
            if !explicit_targets.contains(name)
                && !rejected_targets.contains(&name)
                && !mapped_properties.contains(name)
                && !is_implicit(name)
                && self
                    .is_writable_by_accessor(&mapped_target, name)?
                    .unwrap_or(metadata.target_writable)
                && self.is_readable(source, name, metadata.readability, &source_vars)?
            {
                let mut value = self.get_raw_value(
                    source,
                    name,
                    metadata.source_declared,
                    metadata.readability,
                )?;
                let mapping = metadata.same_name_mapping.as_ref();
                if matches!(value, Value::Object(_)) || mapping.is_some_and(Mapping::has_transform)
                {
                    value = self.get_source_value(
                        (source, &mapped_target),
                        value,
                        object_map,
                        mapping,
                        &Destination {
                            declared_target: &declared_target,
                            property: name,
                            property_class: metadata.target_property_class.as_deref(),
                            parameter_class: None,
                            ctor_arguments: &ctor_arguments,
                            writable: write_directly && metadata.target_writable,
                            merge_into: None,
                        },
                    )?;
                }
                self.store_value(
                    (target_name, name),
                    &mut map_to_properties,
                    &mut ctor_arguments,
                    value,
                    write_directly && metadata.target_writable,
                    metadata.target_setter.as_deref(),
                )?;
            }
        }

        // like for properties, a property that has mappings isn't copied by
        // name, unless the constructor requires it
        for (name, parameter) in &class_metadata.constructor_parameters {
            if (parameter.has_default || parameter.variadic)
                && mapped_properties.contains(name)
                && !explicit_targets.contains(name)
            {
                remove(&mut ctor_arguments, name);
            }
        }

        if construct_target
            && !has_transform
            && class_metadata.has_constructor
            && let Some(constructor) = target_refl.constructor()
        {
            if merged_into_target {
                for (name, parameter) in &class_metadata.constructor_parameters {
                    let given_by_source = ctor_arguments.iter().any(|(n, _)| n == name)
                        && (source_arguments.iter().any(|(n, _)| n == name)
                            || explicit_targets.contains(name));
                    if !parameter.promoted || given_by_source {
                        continue;
                    }
                    if let Some(value) =
                        merged_value(&target_refl, constructor, &mapped_target, name)
                    {
                        set(&mut ctor_arguments, name, value);
                    }
                }
            }
            if !ctor_arguments.is_empty() || class_metadata.required_constructor_parameters == 0 {
                construct(
                    &mapped_target,
                    target_name,
                    constructor,
                    &class_metadata.constructor_parameters,
                    ctor_arguments,
                )?;
            }
        }

        for (property, (value, writable)) in map_to_properties {
            if !writable {
                // the metadata of the declared target cannot tell for the
                // child class a transform returned
                let accessor_writable = if same_class {
                    property_metadata(&property)?.target_accessor_writable
                } else {
                    None
                };
                let accessor_writable = match accessor_writable {
                    Some(writable) => Some(writable),
                    None => self.is_writable_by_accessor(&mapped_target, &property)?,
                };
                if accessor_writable == Some(true) {
                    self.set_by_accessor(&mapped_target, &property, value)?;
                }
                continue;
            }
            self.write_property(&class_metadata, &mapped_target, &property, value)?;
        }

        Ok(mapped_target)
    }

    /// `$mappedTarget->{$property} = $value`.
    fn write_property(
        &self,
        metadata: &ClassMetadata,
        target: &Object,
        property: &str,
        value: Value,
    ) -> Result<()> {
        // a public(set) readonly property can be written only once
        if metadata.read_only_properties.iter().any(|p| p == property)
            && php::is_initialized(target, property)
        {
            return Ok(());
        }
        match php::write_property(target, property, value.clone()) {
            // the accessor converts a DateTime to a DateTimeImmutable and
            // back, or throws its own exception
            Err(thrown) if thrown.class == "TypeError" && self.has_property_accessor() => {
                self.set_by_accessor(target, property, value)
            }
            result => Ok(result?),
        }
    }

    #[cfg(feature = "property-access")]
    const fn has_property_accessor(&self) -> bool {
        self.property_accessor.is_some()
    }

    #[cfg(not(feature = "property-access"))]
    #[expect(clippy::unused_self, reason = "the property accessor is a feature")]
    const fn has_property_accessor(&self) -> bool {
        false
    }

    /// `$this->propertyAccessor?->isWritable($target, $property)`.
    #[cfg_attr(
        not(feature = "property-access"),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "the property accessor is a feature"
        )
    )]
    fn is_writable_by_accessor(&self, target: &Object, property: &str) -> Result<Option<bool>> {
        #[cfg(feature = "property-access")]
        if let Some(accessor) = &self.property_accessor {
            return accessor
                .is_writable(&Value::Object(target.clone()), PathArg::from(property))
                .map(Some)
                .map_err(|e| accessor_error(&e));
        }
        let _ = (target, property);
        Ok(None)
    }

    /// `$this->propertyAccessor->setValue($target, $property, $value)`.
    #[cfg_attr(
        not(feature = "property-access"),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "the property accessor is a feature"
        )
    )]
    fn set_by_accessor(&self, target: &Object, property: &str, value: Value) -> Result<()> {
        #[cfg(feature = "property-access")]
        if let Some(accessor) = &self.property_accessor {
            return accessor
                .set_value(
                    &mut Value::Object(target.clone()),
                    PathArg::from(property),
                    value,
                )
                .map_err(|e| accessor_error(&e));
        }
        let _ = (target, property, value);
        Ok(())
    }

    /// Stores the value as a constructor argument or as a property to map.
    ///
    /// A property that cannot be written with an assignment is written by
    /// the property accessor, or dropped right away when there is none.
    /// Without a property accessor, a property that only a setter can write
    /// is an error.
    fn store_value(
        &self,
        (target_class, property_name): (&str, &str),
        map_to_properties: &mut Vec<(String, (Value, bool))>,
        ctor_arguments: &mut Vec<(String, Value)>,
        value: Value,
        writable: bool,
        setter: Option<&str>,
    ) -> Result<()> {
        if ctor_arguments.iter().any(|(n, _)| n == property_name) {
            set(ctor_arguments, property_name, value);
        } else if writable || self.has_property_accessor() {
            set(map_to_properties, property_name, (value, writable));
        } else if let Some(setter) = setter {
            return Err(requires_property_accessor(
                (target_class, property_name),
                setter,
                cfg!(feature = "property-access"),
            ));
        }
        Ok(())
    }

    /// Whether a mapping of `object`'s class leads to the class
    /// `target_name` or one of its parents.
    fn maps_to(&self, object: &Object, target_name: &str) -> Result<bool> {
        let mappings = self
            .metadata_factory
            .create(object, None, &PhpArray::new())?;
        Ok(mappings.iter().any(|m| {
            m.target
                .as_deref()
                .is_some_and(|t| php::is_a(target_name, t))
        }))
    }

    /// Whether reading the source property that the target does not have
    /// can give an object to merge into the target.
    fn may_hold_nested_source(
        &self,
        source: &Object,
        property: Option<&PropertyInfo>,
        target_name: &str,
    ) -> Result<bool> {
        let Some(property) = property else {
            return Ok(true);
        };
        if property.hooks != Hooks::None || !php::instance_of(source, &property.class) {
            return Ok(true);
        }
        match php::raw_value(source, &property.name) {
            Some(Value::Object(value)) => self.maps_to(&value, target_name),
            _ => Ok(false),
        }
    }

    fn is_readable(
        &self,
        source: &Object,
        property_name: &str,
        readability: PropertyReadability,
        source_vars: &OnceCell<PhpArray>,
    ) -> Result<bool> {
        Ok(match readability {
            PropertyReadability::Accessor => self.is_readable_by_accessor(source, property_name)?,
            PropertyReadability::Always => true,
            PropertyReadability::Never => false,
            PropertyReadability::Initialized => {
                source_vars
                    .get_or_init(|| php::object_vars(source))
                    .contains_key(&Key::from(property_name))
                    || engine::isset_property(source, property_name)?
            }
            PropertyReadability::Dynamic => {
                property_exists(source, property_name)
                    || engine::isset_property(source, property_name)?
            }
        })
    }

    #[cfg_attr(
        not(feature = "property-access"),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "the property accessor is a feature"
        )
    )]
    fn is_readable_by_accessor(&self, source: &Object, property_name: &str) -> Result<bool> {
        #[cfg(feature = "property-access")]
        if let Some(accessor) = &self.property_accessor {
            return accessor
                .is_readable(&Value::Object(source.clone()), PathArg::from(property_name))
                .map_err(|e| accessor_error(&e));
        }
        let _ = (source, property_name);
        Ok(false)
    }

    #[cfg_attr(
        not(feature = "property-access"),
        expect(clippy::unused_self, reason = "the property accessor is a feature")
    )]
    fn get_raw_value(
        &self,
        source: &Object,
        property_name: &str,
        declared: bool,
        readability: PropertyReadability,
    ) -> Result<Value> {
        #[cfg(feature = "property-access")]
        if readability == PropertyReadability::Accessor
            && let Some(accessor) = &self.property_accessor
        {
            return accessor
                .get_value(&Value::Object(source.clone()), PathArg::from(property_name))
                .map_err(|e| {
                    let no_such_property =
                        e.class == symfony_property_access::Class::NoSuchProperty;
                    let error = accessor_error(&e);
                    if no_such_property {
                        Error::wrap(Class::NoSuchProperty, error)
                    } else {
                        error
                    }
                });
        }
        let _ = readability;
        if !declared
            && !property_exists(source, property_name)
            && !engine::isset_property(source, property_name)?
        {
            return Err(Error::new(
                Class::NoSuchProperty,
                format!(
                    "The property \"{property_name}\" does not exist on \"{}\".",
                    php::debug_type(source)
                ),
            ));
        }
        Ok(engine::read_property(source, property_name)?)
    }

    fn get_source_value(
        &self,
        (source, target): (&Object, &Object),
        value: Value,
        object_map: &ObjectMap,
        mapping: Option<&Mapping>,
        destination: &Destination<'_>,
    ) -> Result<Value> {
        let mut value = value;
        if let Some(mapping) = mapping.filter(|m| m.has_transform()) {
            value = self.apply_transforms(mapping, value, source, Some(target))?;
        }
        let Value::Object(object) = &value else {
            return Ok(value);
        };
        let context = self.get_destination_context(target, destination)?;
        let inner_metadata = filter_metadata_by_property_type(
            self.metadata_factory.create(object, None, &context)?,
            destination.property_class,
            destination.parameter_class,
        );
        if inner_metadata.is_empty() {
            return Ok(value);
        }
        let Some(map_to) =
            self.get_map_target(&inner_metadata, &value, source, Some(target), true)?
        else {
            return Ok(value);
        };
        let Some(map_target) = map_to.target.clone().filter(|t| php::class_exists(t)) else {
            return Ok(value);
        };
        let value = self.apply_transforms(&map_to, value, source, Some(target))?;
        // an already mapped source is reusable only when it matches the
        // target resolved for this property
        let Value::Object(object) = &value else {
            return Err(Thrown::new("TypeError", "WeakMap key must be an object", 0).into());
        };
        if same_object(object, source) && php::instance_of(target, &map_target) {
            return Ok(Value::Object(target.clone()));
        }
        if let Some(mapped) = object_map.get(object)
            && php::instance_of(&mapped, &map_target)
        {
            return Ok(Value::Object(mapped));
        }
        if map_to.has_transform() {
            return Ok(value);
        }
        let mapper = self.mapper();
        // readonly properties cannot be written after the constructor ran,
        // so an object with readonly properties is replaced instead
        if let Some(merge_into) = destination.merge_into
            && php::instance_of(merge_into, &map_target)
            && !get_all_properties(&php::object_info(merge_into))
                .iter()
                .any(PropertyInfo::is_readonly)
        {
            // mapping the previous source first lets a reference to the
            // previous source resolve to the merged object
            initialize_lazy_object(merge_into)?;
            return mapper
                .map(object, Target::Object(merge_into.clone()))
                .map(Value::Object);
        }
        let map_target_refl = php::class_info(&map_target)
            .ok_or_else(|| Error::mapping(format!("Class \"{map_target}\" does not exist")))?;
        if !php::can_be_lazy(&map_target_refl) {
            return mapper
                .map(object, Target::Class(map_target))
                .map(Value::Object);
        }
        let ghost = self.new_ghost(&mapper, object, &map_target, object_map)?;
        // the ghost doesn't replace the target of an object that is already
        // mapped to another class
        if object_map.get(object).is_none() {
            object_map.insert(object, &ghost);
        }
        Ok(Value::Object(ghost))
    }

    /// A lazy object of the class `map_target` that maps `object` on first
    /// access.
    fn new_ghost(
        &self,
        mapper: &Arc<dyn ObjectMapperInterface>,
        object: &Object,
        map_target: &str,
        object_map: &ObjectMap,
    ) -> Result<Object> {
        let this = self.this();
        let mapper = Arc::clone(mapper);
        let is_this = std::ptr::addr_eq(Arc::as_ptr(&mapper), Arc::as_ptr(&this));
        let nested = object.clone();
        let initializer_map = object_map.clone();
        Ok(php::new_lazy_ghost(
            map_target,
            Box::new(move |ghost: &Object| {
                let previous = this
                    .object_map
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .replace(initializer_map.clone());
                // the ghost has not run a constructor yet, unlike a
                // caller-supplied target
                let result = if is_this {
                    this.do_map(
                        &nested,
                        Target::Object(ghost.clone()),
                        &initializer_map,
                        true,
                    )
                } else {
                    // the decorator calls back into map(), which must
                    // still construct the ghost
                    this.pending_construction
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(ghost.clone());
                    mapper.map(&nested, Target::Object(ghost.clone()))
                };
                if let Ok(mapped) = &result {
                    initializer_map.insert(&nested, mapped);
                }
                this.pending_construction
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .retain(|o| !same_object(o, ghost));
                *this
                    .object_map
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = previous;
                result.map(drop).map_err(Error::into_thrown)
            }),
        )?)
    }

    /// Tells the metadata factory which property the nested value is
    /// written into, so that a factory can resolve a mapping from the type
    /// of that property.
    ///
    /// The context is left empty when the mapper cannot write the property:
    /// a value that is thrown away must not report a mapping error.
    fn get_destination_context(
        &self,
        mapped_target: &Object,
        destination: &Destination<'_>,
    ) -> Result<PhpArray> {
        let property = destination.property;
        let mut context = PhpArray::new();
        if destination.writable
            || destination
                .ctor_arguments
                .iter()
                .any(|(n, _)| n == property)
            || self.is_writable_by_accessor(mapped_target, property)? == Some(true)
        {
            context.insert("target", destination.declared_target.class().into());
            context.insert("target_property", property.into());
        }
        Ok(context)
    }

    fn get_map_target(
        &self,
        metadata: &[Mapping],
        value: &Value,
        source: &Object,
        target: Option<&Object>,
        enforce_unique: bool,
    ) -> Result<Option<Mapping>> {
        let mut map_to: Option<Mapping> = None;
        for map_attribute in metadata {
            if matches!(map_attribute.if_, Value::Bool(false)) {
                continue;
            }
            if map_attribute.has_condition() {
                let f = self.get_callable(
                    &map_attribute.if_,
                    self.condition_callable_locator.as_ref(),
                    Some(condition_callable_interface::INTERFACE),
                )?;
                if !call(&f, value.clone(), source, target)?.is_truthy() {
                    continue;
                }
            }
            if enforce_unique && map_to.is_some() {
                let subject = match value {
                    Value::Null => php::debug_type(source),
                    other => other.debug_type(),
                };
                return Err(Error::mapping(format!(
                    "Ambiguous mapping for \"{subject}\". Multiple #[Map] attributes match. Use the \"if\" parameter to specify conditions."
                )));
            }
            map_to = Some(map_attribute.clone());
        }
        Ok(map_to)
    }

    fn apply_transforms(
        &self,
        map: &Mapping,
        value: Value,
        source: &Object,
        target: Option<&Object>,
    ) -> Result<Value> {
        if !map.has_transform() {
            return Ok(value);
        }
        let transforms: Vec<Value> = match &map.transform {
            t if php::is_callable(t) => vec![t.clone()],
            Value::Array(list) => list.values().cloned().collect(),
            other => vec![other.clone()],
        };
        let mut value = value;
        for transform in &transforms {
            let mut f = self.get_callable(
                transform,
                self.transform_callable_locator.as_ref(),
                Some(transform_callable_interface::INTERFACE),
            )?;
            if let Value::Object(object) = &f
                && php::instance_of(object, object_mapper_aware_interface::INTERFACE)
            {
                f = engine::call(object, "withObjectMapper", &[mapper_value(self.mapper())])?;
            }
            value = if matches!(&f, Value::Object(o) if php::instance_of(o, mapping_aware_transform_callable_interface::INTERFACE))
            {
                php::call(
                    &f,
                    &[
                        value,
                        Value::Object(source.clone()),
                        target.map_or(Value::Null, |t| Value::Object(t.clone())),
                        map.to_value(),
                    ],
                )?
            } else {
                call(&f, value, source, target)?
            };
        }
        Ok(value)
    }

    #[expect(clippy::unused_self, reason = "upstream's private method")]
    fn get_callable(
        &self,
        f: &Value,
        locator: Option<&Locator>,
        expected_interface: Option<&str>,
    ) -> Result<Value> {
        if php::is_callable(f) {
            if let (Some(interface), Value::Object(object)) = (expected_interface, f)
                && !object.class().eq_ignore_ascii_case("Closure")
                && !php::instance_of(object, interface)
            {
                return Err(Error::new(
                    Class::NoSuchCallable,
                    format!(
                        "\"{}\" is not a valid callable. Make sure it implements \"{interface}\".",
                        php::debug_type(object)
                    ),
                ));
            }
            return Ok(f.clone());
        }
        let Some(id) = f.to_php_string() else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::getCallable(): Argument #1 ($fn) must be of type callable|string, {} given",
                    f.value_name()
                ),
                0,
            )
            .into());
        };
        let id_text = id.to_string_lossy().into_owned();
        if let Some(locator) = locator
            && locator.has(id.as_bytes())
        {
            let callable = locator.get(id.as_bytes()).map_err(|e| {
                Error::from(Thrown::new(
                    "Psr\\Container\\NotFoundExceptionInterface",
                    e.to_string(),
                    0,
                ))
            })?;
            if let Some(interface) = expected_interface
                && !matches!(&callable, Value::Object(o) if php::instance_of(o, interface))
            {
                return Err(Error::new(
                    Class::NoSuchCallable,
                    format!(
                        "\"{id_text}\" is not a valid callable. Make sure it implements \"{interface}\"."
                    ),
                ));
            }
            return Ok(callable);
        }
        Err(Error::new(
            Class::NoSuchCallable,
            format!(
                "\"{id_text}\" is not a valid callable.{}",
                expected_interface.map_or_else(String::new, |i| format!(
                    " If you use a class, make sure it implements \"{i}\"."
                ))
            ),
        ))
    }
}

impl ObjectMapperInterface for ObjectMapper {
    fn map(&self, source: &Object, target: Target) -> Result<Object> {
        Self::map(self, source, target)
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn with_object_mapper(
        &self,
        object_mapper: Arc<dyn ObjectMapperInterface>,
    ) -> Option<Arc<dyn ObjectMapperInterface>> {
        Some(Self::with_object_mapper(self, object_mapper))
    }
}

/// `initializeLazyObject($source)`.
fn initialize_lazy_object(object: &Object) -> Result<()> {
    if php::instance_of(object, LAZY_OBJECT_INTERFACE) {
        engine::call(object, "initializeLazyObject", &[])?;
    } else if php::is_uninitialized_lazy_object(object) {
        php::initialize_lazy_object(object)?;
    }
    Ok(())
}

#[cfg(feature = "property-access")]
pub(crate) fn accessor_error(error: &symfony_property_access::Error) -> Error {
    Error::from(error.to_thrown())
}

/// The error for a property that only `$setter` can write, when the mapper
/// has no property accessor; `available`: whether the component of the
/// accessor is there (`class_exists(PropertyAccessor::class)`, here a build
/// feature).
fn requires_property_accessor(
    (target_class, property_name): (&str, &str),
    setter: &str,
    available: bool,
) -> Error {
    let advice = if available {
        "Pass a property accessor to the object mapper, or enable \"property_access\" in your configuration."
    } else {
        "Try running \"composer require symfony/property-access\"."
    };
    Error::new(
        Class::Logic,
        format!(
            "The \"{target_class}::${property_name}\" property can only be written with \"{setter}()\", which requires a property accessor. {advice}"
        ),
    )
}

/// `$array[$name] = $value` on an ordered map.
fn set<T>(entries: &mut Vec<(String, T)>, name: &str, value: T) {
    match entries.iter_mut().find(|(n, _)| n == name) {
        Some(entry) => entry.1 = value,
        None => entries.push((name.to_owned(), value)),
    }
}

/// `unset($array[$name])` on an ordered map.
fn remove(entries: &mut Vec<(String, Value)>, name: &str) {
    entries.retain(|(n, _)| n != name);
}

/// `$fn($value, $source, $target)`, or `call_user_func($fn, $value)` for
/// a function name.
fn call(f: &Value, value: Value, source: &Object, target: Option<&Object>) -> Result<Value> {
    if matches!(f, Value::String(_)) {
        return Ok(php::call(f, &[value])?);
    }
    Ok(php::call(
        f,
        &[
            value,
            Value::Object(source.clone()),
            target.map_or(Value::Null, |t| Value::Object(t.clone())),
        ],
    )?)
}

/// `property_exists($object, $name)`: a property the class declares (any
/// visibility; a parent's private one is not) or a dynamic one the object
/// holds.
fn property_exists(object: &Object, name: &str) -> bool {
    let info = object.class_info();
    if info.is_some_and(|i| i.has_property(name)) {
        return true;
    }
    let parent_private =
        info.is_some_and(|i| i.parent_private_properties.iter().any(|p| p.name == name));
    if parent_private {
        return false;
    }
    match object.property_store() {
        Some(store) => store.contains(name),
        None => object
            .properties()
            .contains_key(&php2rs_compatibility_tools::value::Key::from(name)),
    }
}

/// The value that a nested source gave to the promoted property `name` of
/// the target before its constructor runs.
fn merged_value(
    target_refl: &ClassInfo,
    constructor: &MethodInfo,
    target: &Object,
    name: &str,
) -> Option<Value> {
    let declaring = php::class_info(&constructor.class)?;
    let mut property = declaring.get_property(name)?;
    if property.visibility != Visibility::Private {
        // a child class can redeclare the property with a set hook
        property = target_refl.get_property(name)?;
    }
    if property.hooks.has_set() || !php::is_initialized(target, name) {
        return None;
    }
    // an untyped property is null until a value is written to it
    php::raw_value(target, name).filter(|v| !v.is_null() || property.ty.is_some())
}

/// `$target->__construct(...$arguments)`, a variadic argument expanded
/// (`expandVariadicArgument()`).
fn construct(
    target: &Object,
    class: &str,
    constructor: &MethodInfo,
    metadata: &[(String, ConstructorParameterMetadata)],
    mut arguments: Vec<(String, Value)>,
) -> Result<()> {
    if let Some(((variadic, last), others)) = metadata.split_last()
        && last.variadic
        && let Some(index) = arguments.iter().position(|(n, _)| n == variadic)
    {
        let (_, values) = arguments.remove(index);
        let class = php2rs_compatibility_tools::value::reflection::display_class_name(class);
        let Value::Array(values) = values else {
            return Err(Error::mapping(format!(
                "The variadic parameter \"${variadic}\" of \"{class}::__construct()\" expects an array, \"{}\" given.",
                values.debug_type()
            )));
        };
        if !values.is_empty() {
            let mut positional = Vec::with_capacity(others.len() + values.len());
            for (name, parameter) in others {
                if let Some((_, value)) = arguments.iter().find(|(n, _)| n == name) {
                    positional.push(value.clone());
                } else if parameter.has_default {
                    positional.push(parameter.default.clone());
                } else {
                    return Err(Error::mapping(format!(
                        "Cannot pass variadic arguments to \"{class}::__construct()\" because the required parameter \"${name}\" is missing."
                    )));
                }
            }
            let mut named = Vec::new();
            for (key, value) in values.iter() {
                match key {
                    Key::Int(_) if named.is_empty() => positional.push(value.clone()),
                    Key::Int(_) => {
                        return Err(Thrown::new(
                            "Error",
                            "Cannot use positional argument after named argument during unpacking",
                            0,
                        )
                        .into());
                    }
                    Key::Str(name) => {
                        named.push((name.to_string_lossy().into_owned(), value.clone()));
                    }
                }
            }
            php::call_with_names(target, "__construct", &positional, &named)?;
            return Ok(());
        }
    }
    let parameters: Vec<Parameter> = constructor
        .parameters
        .iter()
        .filter(|p| p.kind != ParameterKind::Variadic)
        .map(|p| match p.kind {
            ParameterKind::Optional => {
                Parameter::optional(&p.name, p.default.clone().unwrap_or(Value::Null))
            }
            _ => Parameter::required(&p.name),
        })
        .collect();
    let mut named = PhpArray::new();
    for parameter in &constructor.parameters {
        if let Some(create) = php::created_default(&constructor.class, &parameter.name) {
            named.insert(parameter.name.as_str(), create()?);
        }
    }
    for (name, value) in arguments {
        named.insert(name.as_str(), value);
    }
    let label = format!(
        "{}::__construct",
        php2rs_compatibility_tools::value::reflection::display_class_name(&constructor.class)
    );
    let arguments = args::bind(&label, &parameters, &named)?;
    engine::call(target, "__construct", &arguments)?;
    Ok(())
}

/// `getDefaultValue()`: the default of the constructor parameter `name`,
/// with new objects when it creates them.
fn get_default_value(
    class: &ClassInfo,
    name: &str,
    parameter: &ConstructorParameterMetadata,
) -> Result<Value> {
    let create = class
        .constructor()
        .filter(|_| parameter.default_creates_object)
        .and_then(|constructor| php::created_default(&constructor.class, name));
    match create {
        Some(create) => Ok(create()?),
        None => Ok(parameter.default.clone()),
    }
}

/// Narrows the class-level mappings of a source to the ones related to
/// the target the caller asked for; a mapping declaring a subclass of
/// that target is kept, as its transform can still produce an instance
/// the caller accepts.
fn filter_metadata_by_target(metadata: &[Mapping], target: &Target) -> Vec<Mapping> {
    let target_class = match target {
        Target::None => return metadata.to_vec(),
        Target::Class(class) => class.clone(),
        Target::Object(object) => object.class().to_owned(),
    };
    metadata
        .iter()
        .filter(|m| match m.target.as_deref() {
            None => true,
            Some(t) => php::is_a(&target_class, t) || php::is_a(t, &target_class),
        })
        .cloned()
        .collect()
}

/// Narrows the mappings of a nested object to the one matching the
/// declared types of its destination.
///
/// The destination is the property the object is mapped into, and the
/// constructor parameter it is passed to, if any. A nested class declaring
/// several `#[Map]` targets yields one mapping per target. When the
/// destination is typed, the target that fits every declared type is
/// picked. When none fits, no mapping applies and the value is passed as it
/// is. Mappings carrying a transform are kept: what lands in the
/// destination is the transform's return value, not the declared target.
fn filter_metadata_by_property_type(
    metadata: Vec<Mapping>,
    property_class: Option<&str>,
    parameter_class: Option<&str>,
) -> Vec<Mapping> {
    let expected_classes = [property_class, parameter_class];
    let mut expected_classes = expected_classes.iter().flatten().peekable();
    if expected_classes.peek().is_none() {
        return metadata;
    }
    let filtered: Vec<Mapping> = metadata
        .iter()
        .filter(|m| {
            m.has_transform()
                || m.target
                    .as_deref()
                    .filter(|t| php::class_exists(t))
                    .is_some_and(|t| expected_classes.clone().all(|class| php::is_a(t, class)))
        })
        .cloned()
        .collect();
    if filtered.len() > 1 {
        metadata
    } else {
        filtered
    }
}

#[cfg(test)]
mod tests {
    use super::requires_property_accessor;

    #[test]
    #[expect(non_snake_case, reason = "the name of upstream's test")]
    fn testPropertyWrittenBySetterSuggestsInstallingThePropertyAccessComponent() {
        let class = "Symfony\\Component\\ObjectMapper\\Tests\\Fixtures\\WriteBySetter\\Activity";
        let error = requires_property_accessor((class, "name"), "setName", false);
        assert!(error.is_a("Symfony\\Component\\ObjectMapper\\Exception\\LogicException"));
        assert_eq!(
            format!(
                "The \"{class}::$name\" property can only be written with \"setName()\", which requires a property accessor. Try running \"composer require symfony/property-access\"."
            ),
            error.message()
        );
    }
}

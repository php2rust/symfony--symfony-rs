//! Port of Symfony\Component\ObjectMapper\ObjectMapper.php and
//! ClassHierarchyTrait.php: the object to object mapper.
//!
//! PHP's `WeakMap`s become identity maps: the objects already mapped
//! during one `map()` call (the recursion cache), and the lazy ghosts
//! whose constructor has not run yet. A nested object is mapped into a
//! lazy ghost ([`php::new_lazy_ghost`]) that maps on first access.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper ObjectMapper.php ClassHierarchyTrait.php

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php_value::args::{self, Parameter};
use php_value::reflection::{
    ClassInfo, Hooks, MethodInfo, ParameterInfo, ParameterKind, PropertyInfo, Type, Visibility,
    engine,
};
use php_value::value::same_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use psr_container::ContainerInterface;
#[cfg(feature = "property-access")]
use symfony_property_access::{PathArg, PropertyAccessorInterface};

use crate::condition::class_rule_condition_callable_interface;
use crate::exception::{Class, Error, Result};
use crate::metadata::reflection_object_mapper_metadata_factory::{
    get_all_properties, get_property_from_hierarchy,
};
use crate::metadata::{
    Mapping, ObjectMapperMetadataFactoryInterface, ReflectionObjectMapperMetadataFactory,
};
use crate::object_mapper_interface::{ObjectMapperInterface, Target, mapper_value};
use crate::{
    condition_callable_interface, object_mapper_aware_interface, php, transform_callable_interface,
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

/// What a mapper is built from (`ObjectMapper::__construct()`'s
/// arguments).
#[derive(Default, Clone)]
pub struct Config {
    /// `$metadataFactory` (default: a [`ReflectionObjectMapperMetadataFactory`]).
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
}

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
        Arc::new_cyclic(|me| Self {
            metadata_factory: config
                .metadata_factory
                .unwrap_or_else(|| Arc::new(ReflectionObjectMapperMetadataFactory::new())),
            #[cfg(feature = "property-access")]
            property_accessor: config.property_accessor,
            transform_callable_locator: config.transform_callable_locator,
            condition_callable_locator: config.condition_callable_locator,
            object_mapper: config.object_mapper,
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

    fn create(&self, object: &Object, property: Option<&str>) -> Result<Vec<Mapping>> {
        self.metadata_factory
            .create(object, property, &PhpArray::new())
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
        let mut metadata = filter_metadata_by_target_class(self.create(source, None)?, &target);
        let mut map = self.get_map_target(
            &filter_metadata_by_target(&metadata, &target),
            &Value::Null,
            source,
            None,
            matches!(target, Target::None),
        )?;
        let target = match target {
            Target::None => map
                .as_ref()
                .and_then(|m| m.target.clone())
                .filter(|t| !t.is_empty() && t != "0")
                .map_or(Target::None, Target::Class),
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
        let mut mapped_target = match &target {
            Target::Object(object) => object.clone(),
            _ => php::new_instance_without_constructor(&target_refl.name)?,
        };

        if metadata.is_empty() {
            metadata = filter_metadata_by_source(
                filter_metadata_by_target_class(
                    self.create(&mapped_target, None)?,
                    &Target::Class(target_refl.name.clone()),
                ),
                source,
            );
            if !metadata.is_empty() {
                map = self.get_map_target(&metadata, &Value::Null, source, None, false)?;
            }
        }

        let target_constructor = target_refl.constructor().cloned();
        if let Some(m) = map.as_ref().filter(|m| m.has_transform()) {
            let before = mapped_target.clone();
            let values_before = Value::Array(php::object_vars(&before));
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
            if same_object(&mapped_target, &before)
                && target_constructor
                    .as_ref()
                    .is_some_and(MethodInfo::is_public)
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

        object_map.insert(source, &mapped_target);
        let construct_target = construct_target || !mapping_to_object;
        let target_parameters: &[ParameterInfo] = target_constructor
            .as_ref()
            .map_or(&[], |c| c.parameters.as_slice());
        let is_promoted = |parameter: &ParameterInfo| {
            target_constructor
                .as_ref()
                .is_some_and(|c| php::is_promoted(&c.class, &parameter.name))
        };
        let mut ctor_arguments: Vec<(String, Value)> = Vec::new();
        let mut source_arguments: HashSet<String> = HashSet::new();
        let mut merged_into_target = false;
        let mut promoted_names: Vec<String> = Vec::new();
        if construct_target {
            for parameter in target_parameters {
                let name = parameter.name.as_str();
                if has_transform && is_promoted(parameter) {
                    promoted_names.push(name.to_owned());
                    continue;
                }
                if let Some(property) = target_refl.get_property(name)
                    && property.is_readonly()
                    && php::is_initialized(&mapped_target, name)
                {
                    continue;
                }
                let value = if self.is_readable(source, name, None)? {
                    source_arguments.insert(name.to_owned());
                    self.get_raw_value(source, name)?
                } else if parameter.kind == ParameterKind::Variadic {
                    Value::Array(PhpArray::new())
                } else {
                    default_value(parameter).unwrap_or(Value::Null)
                };
                set(&mut ctor_arguments, name, value);
            }
        }

        let source_refl = self.get_source_reflection_class(source, &target_refl.name)?;
        // When the source holds no metadata, the metadata is read on the
        // target instead.
        let read_metadata_from_target = source_refl.is_none();
        let refl = source_refl.unwrap_or_else(|| target_refl.clone());
        let read_metadata_from = if read_metadata_from_target {
            mapped_target.clone()
        } else {
            source.clone()
        };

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
        let real_refl = if same_object(&real_source, source) {
            refl.clone()
        } else {
            php::object_info(&real_source)
        };

        let mut map_to_properties: Vec<(String, Value)> = Vec::new();
        let target_name = target_refl.name.clone();
        let mut explicit_targets: HashSet<String> = HashSet::new();
        let mut mapped_properties: HashSet<String> = HashSet::new();
        let mut implicit_values: Vec<(String, Value)> = Vec::new();
        let mut rejected_targets: Vec<String> = Vec::new();
        for property in get_all_properties(&refl) {
            if property.is_static() {
                continue;
            }
            let property_name = property.name.as_str();
            let mappings: Vec<Mapping> = self
                .create(&read_metadata_from, Some(property_name))?
                .into_iter()
                .filter(|m| {
                    target_class(m).is_none_or(|c| php::is_a(&target_name, c))
                        && (!read_metadata_from_target
                            || m.source.is_some()
                            || m.target.as_deref().unwrap_or(property_name) == property_name)
                })
                .collect();
            for mapping in &mappings {
                // When metadata is read from the source, $mapping->source
                // describes the reverse mapping and must not be resolved
                // against $source, unless the mapping comes from a target
                // class.
                let from_target_class = target_class(mapping).is_some();
                let source_property_name = if read_metadata_from_target || from_target_class {
                    mapping.source.as_deref().unwrap_or(property_name)
                } else {
                    property_name
                };
                let target_property_name = mapping
                    .target
                    .as_deref()
                    .unwrap_or(property_name)
                    .to_owned();
                if from_target_class {
                    // like when metadata is read from the target, a target
                    // property that has mappings isn't copied by name
                    mapped_properties.insert(target_property_name.clone());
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
                if !self.is_readable(source, source_property_name, None)?
                    && get_property_from_hierarchy(&php::object_info(source), source_property_name)
                        .is_some()
                {
                    continue;
                }
                let value = self.get_raw_value(source, source_property_name)?;
                if let Some(f) = &condition
                    && !call(f, value.clone(), source, Some(&mapped_target))?.is_truthy()
                {
                    rejected_targets.push(target_property_name);
                    continue;
                }
                let value = self.get_source_value(
                    source,
                    &mapped_target,
                    value,
                    object_map,
                    Some(mapping),
                    Some(&target_property_name),
                )?;
                store_value(
                    &target_property_name,
                    &mut map_to_properties,
                    &mut ctor_arguments,
                    value,
                );
                explicit_targets.insert(target_property_name);
            }

            // a mapping that a target class declares doesn't rename this
            // property
            if mappings.iter().any(|m| target_class(m).is_none()) {
                mapped_properties.insert(property_name.to_owned());
                continue;
            }

            if get_property_from_hierarchy(&target_refl, property_name).is_some() {
                if mapped_properties.contains(property_name)
                    || !self.is_readable(source, property_name, None)?
                {
                    continue;
                }
                if get_property_from_hierarchy(&real_refl, property_name).is_some()
                    && php::instance_of(source, &refl.name)
                    && !php::is_initialized(&real_source, property_name)
                {
                    continue;
                }
                // When metadata is read from the source, an explicitly
                // inbound #[Map] declared on the target property itself is
                // never surfaced above, so its transform is honored here.
                let same_name_mapping = if read_metadata_from_target {
                    None
                } else {
                    self.get_same_name_target_mapping(&mapped_target, property_name)?
                };
                let raw = self.get_raw_value(source, property_name)?;
                let value = self.get_source_value(
                    source,
                    &mapped_target,
                    raw,
                    object_map,
                    same_name_mapping.as_ref(),
                    Some(property_name),
                )?;
                set(&mut implicit_values, property_name, value);
                continue;
            }

            if !mappings.is_empty()
                || !self.may_hold_nested_source(source, &property, &target_name)?
            {
                continue;
            }

            if !self.is_readable(source, property_name, Some(&refl))? {
                continue;
            }

            let raw_value = self.get_raw_value(source, property_name)?;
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
                && self.maps_to(raw, &target_name)?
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
            if !explicit_targets.contains(name) && !is_implicit(name) {
                remove(&mut ctor_arguments, name);
            }
        }

        for (name, value) in &implicit_values {
            if !explicit_targets.contains(name) {
                store_value(
                    name,
                    &mut map_to_properties,
                    &mut ctor_arguments,
                    value.clone(),
                );
            }
        }

        for name in &promoted_names {
            if !explicit_targets.contains(name)
                && !rejected_targets.contains(name)
                && !mapped_properties.contains(name)
                && !is_implicit(name)
                && self.is_writable(&target_refl, &mapped_target, name)?
                && self.is_readable(source, name, None)?
            {
                let value = self.get_raw_value(source, name)?;
                store_value(name, &mut map_to_properties, &mut ctor_arguments, value);
            }
        }

        // like for properties, a property that has mappings isn't copied by
        // name, unless the constructor requires it
        for parameter in target_parameters {
            if parameter.kind != ParameterKind::Required
                && mapped_properties.contains(&parameter.name)
                && !explicit_targets.contains(&parameter.name)
            {
                remove(&mut ctor_arguments, &parameter.name);
            }
        }

        if merged_into_target
            && construct_target
            && !has_transform
            && let Some(constructor) = &target_constructor
        {
            for parameter in &constructor.parameters {
                let name = parameter.name.as_str();
                let given_by_source = ctor_arguments.iter().any(|(n, _)| n == name)
                    && (source_arguments.contains(name) || explicit_targets.contains(name));
                if !is_promoted(parameter) || given_by_source {
                    continue;
                }
                if let Some(value) = merged_value(&target_refl, constructor, &mapped_target, name) {
                    set(&mut ctor_arguments, name, value);
                }
            }
        }

        if construct_target
            && !has_transform
            && let Some(constructor) = &target_constructor
            && (!ctor_arguments.is_empty() || constructor.number_of_required_parameters() == 0)
        {
            construct(&mapped_target, constructor, ctor_arguments)?;
        }

        for (property, value) in map_to_properties {
            if !self.is_writable(&target_refl, &mapped_target, &property)? {
                continue;
            }
            #[cfg(feature = "property-access")]
            if let Some(accessor) = &self.property_accessor {
                accessor
                    .set_value(
                        &mut Value::Object(mapped_target.clone()),
                        PathArg::from(property.as_str()),
                        value,
                    )
                    .map_err(|e| accessor_error(&e))?;
                continue;
            }
            engine::write_property(&mapped_target, &property, value)?;
        }

        Ok(mapped_target)
    }

    /// Whether the mapper can write `property` of the target: as the
    /// property accessor says, or a property that code outside the class
    /// can write.
    #[cfg_attr(
        not(feature = "property-access"),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "the property accessor is a feature"
        )
    )]
    fn is_writable(
        &self,
        target_refl: &ClassInfo,
        target: &Object,
        property: &str,
    ) -> Result<bool> {
        #[cfg(feature = "property-access")]
        if let Some(accessor) = &self.property_accessor {
            return accessor
                .is_writable(&Value::Object(target.clone()), PathArg::from(property))
                .map_err(|e| accessor_error(&e));
        }
        Ok(property_is_mappable(target_refl, target, property))
    }

    /// Whether a mapping of `object`'s class leads to the class
    /// `target_name` or one of its parents.
    fn maps_to(&self, object: &Object, target_name: &str) -> Result<bool> {
        Ok(self.create(object, None)?.iter().any(|m| {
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
        property: &PropertyInfo,
        target_name: &str,
    ) -> Result<bool> {
        if property.hooks != Hooks::None || !php::instance_of(source, &property.class) {
            return Ok(true);
        }
        match php::raw_value(source, &property.name) {
            Some(Value::Object(value)) => self.maps_to(&value, target_name),
            _ => Ok(false),
        }
    }

    #[cfg_attr(
        not(feature = "property-access"),
        expect(clippy::unused_self, reason = "the property accessor is a feature")
    )]
    fn is_readable(
        &self,
        source: &Object,
        property_name: &str,
        refl: Option<&ClassInfo>,
    ) -> Result<bool> {
        #[cfg(feature = "property-access")]
        if let Some(accessor) = &self.property_accessor {
            return accessor
                .is_readable(&Value::Object(source.clone()), PathArg::from(property_name))
                .map_err(|e| accessor_error(&e));
        }
        let source_refl;
        let refl = if let Some(refl) = refl {
            refl
        } else {
            source_refl = php::object_info(source);
            &source_refl
        };
        if !property_exists(source, property_name) {
            // only a private property declared by a parent class is
            // invisible to property_exists(); like any other non-public
            // property, it can only be read through magic __get()
            if get_property_from_hierarchy(refl, property_name).is_some() {
                return Ok(php::method_exists(source, "__get"));
            }
            return Ok(engine::isset_property(source, property_name)?);
        }
        let Some(property) = refl.get_property(property_name) else {
            // ReflectionClass doesn't see dynamic properties:
            // property_exists() matched one, and those are always public
            return Ok(true);
        };
        if !php::is_public(property) || property.is_static() {
            // a non-public or static property can only be read through
            // magic __get()
            return Ok(php::method_exists(source, "__get"));
        }
        if property.is_virtual() {
            return Ok(property.hooks.has_get());
        }
        // an uninitialized property is not readable, unless unset()
        // re-enabled magic methods on it
        Ok(php::is_initialized(source, property_name)
            || engine::isset_property(source, property_name)?)
    }

    #[cfg_attr(
        not(feature = "property-access"),
        expect(clippy::unused_self, reason = "the property accessor is a feature")
    )]
    fn get_raw_value(&self, source: &Object, property_name: &str) -> Result<Value> {
        #[cfg(feature = "property-access")]
        if let Some(accessor) = &self.property_accessor {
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
        if !property_exists(source, property_name)
            && !engine::isset_property(source, property_name)?
            && get_property_from_hierarchy(&php::object_info(source), property_name).is_none()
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

    /// The unconditional `#[Map]` declared on the target's own property
    /// when it explicitly describes an inbound same-name copy, so its
    /// transform still applies when the metadata is read from the source.
    fn get_same_name_target_mapping(
        &self,
        target: &Object,
        property_name: &str,
    ) -> Result<Option<Mapping>> {
        Ok(self
            .create(target, Some(property_name))?
            .into_iter()
            .find(|m| {
                matches!(m.if_, Value::Null)
                    && target_class(m).is_none()
                    && m.source.as_deref() == Some(property_name)
                    && m.target.as_deref().unwrap_or(property_name) == property_name
            }))
    }

    fn get_source_value(
        &self,
        source: &Object,
        target: &Object,
        value: Value,
        object_map: &ObjectMap,
        mapping: Option<&Mapping>,
        target_property_name: Option<&str>,
    ) -> Result<Value> {
        let mut value = value;
        if let Some(mapping) = mapping.filter(|m| m.has_transform()) {
            value = self.apply_transforms(mapping, value, source, Some(target))?;
        }
        let Value::Object(object) = &value else {
            return Ok(value);
        };
        let inner_metadata = self.create(object, None)?;
        if inner_metadata.is_empty() {
            return Ok(value);
        }
        let inner_metadata =
            filter_metadata_by_property_type(inner_metadata, target, target_property_name);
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
        let map_target_refl = php::class_info(&map_target)
            .ok_or_else(|| Error::mapping(format!("Class \"{map_target}\" does not exist")))?;
        if !php::can_be_lazy(&map_target_refl) {
            return mapper
                .map(object, Target::Class(map_target))
                .map(Value::Object);
        }
        let this = self.this();
        let is_this = std::ptr::addr_eq(Arc::as_ptr(&mapper), Arc::as_ptr(&this));
        let nested = object.clone();
        let initializer_map = object_map.clone();
        let ghost = php::new_lazy_ghost(
            &map_target,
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
        )?;
        // the ghost doesn't replace the target of an object that is already
        // mapped to another class
        if object_map.get(object).is_none() {
            object_map.insert(object, &ghost);
        }
        Ok(Value::Object(ghost))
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
            value = call(&f, value, source, target)?;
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

    fn get_source_reflection_class(
        &self,
        source: &Object,
        target: &str,
    ) -> Result<Option<ClassInfo>> {
        let target = Target::Class(target.to_owned());
        let metadata = filter_metadata_by_target_class(self.create(source, None)?, &target);
        let refl = php::object_info(source);
        if php::instance_of(source, LAZY_OBJECT_INTERFACE) {
            engine::call(source, "initializeLazyObject", &[])?;
        } else if php::is_uninitialized_lazy_object(source) {
            php::initialize_lazy_object(source)?;
        }
        if !metadata.is_empty() {
            return Ok(Some(refl));
        }
        for property in get_all_properties(&refl) {
            let mappings = self.create(source, Some(&property.name))?;
            if !filter_metadata_by_target_class(mappings, &target).is_empty() {
                return Ok(Some(refl));
            }
        }
        Ok(None)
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

#[cfg(feature = "property-access")]
fn accessor_error(error: &symfony_property_access::Error) -> Error {
    Error::from(error.to_thrown())
}

/// `$array[$name] = $value` on an ordered map.
fn set(entries: &mut Vec<(String, Value)>, name: &str, value: Value) {
    match entries.iter_mut().find(|(n, _)| n == name) {
        Some(entry) => entry.1 = value,
        None => entries.push((name.to_owned(), value)),
    }
}

/// `unset($array[$name])` on an ordered map.
fn remove(entries: &mut Vec<(String, Value)>, name: &str) {
    entries.retain(|(n, _)| n != name);
}

/// Stores the value as a constructor argument or as a property to map.
fn store_value(
    property_name: &str,
    map_to_properties: &mut Vec<(String, Value)>,
    ctor_arguments: &mut Vec<(String, Value)>,
    value: Value,
) {
    if ctor_arguments.iter().any(|(n, _)| n == property_name) {
        set(ctor_arguments, property_name, value);
        return;
    }
    set(map_to_properties, property_name, value);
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
            .contains_key(&php_value::Key::from(name)),
    }
}

fn property_is_mappable(target_refl: &ClassInfo, target: &Object, property: &str) -> bool {
    let Some(property) = target_refl.get_property(property) else {
        return false;
    };
    if !php::is_public(property) || property.is_static() {
        return false;
    }
    // readonly properties are also protected(set), unless declared
    // public(set)
    if property.is_private_set() || property.is_protected_set() {
        return false;
    }
    if property.is_virtual() {
        return property.hooks.has_set();
    }
    !property.is_readonly() || !php::is_initialized(target, &property.name)
}

/// `$parameter->getDefaultValue()`, when it is available.
fn default_value(parameter: &ParameterInfo) -> Option<Value> {
    parameter
        .default
        .clone()
        .filter(|_| parameter.kind == ParameterKind::Optional)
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

/// `$target->__construct(...$arguments)`.
fn construct(
    target: &Object,
    constructor: &MethodInfo,
    mut arguments: Vec<(String, Value)>,
) -> Result<()> {
    if let Some((variadic, others)) = constructor.parameters.split_last()
        && variadic.kind == ParameterKind::Variadic
        && let Some(index) = arguments.iter().position(|(n, _)| *n == variadic.name)
    {
        let (_, values) = arguments.remove(index);
        let class = php_value::reflection::display_class_name(&constructor.class);
        let Value::Array(values) = values else {
            return Err(Error::mapping(format!(
                "The variadic parameter \"${}\" of \"{class}::__construct()\" expects an array, \"{}\" given.",
                variadic.name,
                values.debug_type()
            )));
        };
        if !values.is_empty() {
            let mut positional = Vec::with_capacity(others.len() + values.len());
            for parameter in others {
                let given = arguments
                    .iter()
                    .find(|(n, _)| *n == parameter.name)
                    .map(|(_, v)| v.clone());
                positional.push(given.or_else(|| default_value(parameter)).ok_or_else(|| {
                    Error::mapping(format!(
                        "Cannot pass variadic arguments to \"{class}::__construct()\" because the required parameter \"${}\" is missing.",
                        parameter.name
                    ))
                })?);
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
    for (name, value) in arguments {
        named.insert(name.as_str(), value);
    }
    let label = format!(
        "{}::__construct",
        php_value::reflection::display_class_name(&constructor.class)
    );
    let arguments = args::bind(&label, &parameters, &named)?;
    engine::call(target, "__construct", &arguments)?;
    Ok(())
}

/// `$m->targetClass`, when it is not empty.
fn target_class(mapping: &Mapping) -> Option<&str> {
    mapping.target_class.as_deref().filter(|c| !c.is_empty())
}

/// Removes the mappings that the metadata factory created for another
/// target class.
fn filter_metadata_by_target_class(metadata: Vec<Mapping>, target: &Target) -> Vec<Mapping> {
    let applies = |class: &str| match target {
        Target::None => true,
        Target::Class(target) => php::is_a(target, class),
        Target::Object(target) => php::instance_of(target, class),
    };
    metadata
        .into_iter()
        .filter(|m| target_class(m).is_none_or(applies))
        .collect()
}

/// Narrows the class-level mappings of a target to the ones describing a
/// mapping from the given source: a mapping declaring a source class
/// applies when the source is an instance of it, one declaring only a
/// target describes the mapping from the target class to that target, and
/// one declaring neither applies to any source.
fn filter_metadata_by_source(metadata: Vec<Mapping>, source: &Object) -> Vec<Mapping> {
    metadata
        .into_iter()
        .filter(|m| match &m.source {
            Some(class) => php::instance_of(source, class),
            None => m.target.is_none(),
        })
        .collect()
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

/// The class of a `ReflectionNamedType` that is not built in: `Foo` or
/// `?Foo`.
fn named_class(ty: &Type) -> Option<&str> {
    match ty {
        Type::Named(name) if !ty.is_builtin() => Some(name),
        Type::Union(members) if members.len() == 2 => {
            let mut class = None;
            let mut null = false;
            for member in members {
                match member {
                    Type::Named(n) if n == "null" => null = true,
                    Type::Named(n) if !member.is_builtin() => class = Some(n.as_str()),
                    _ => return None,
                }
            }
            class.filter(|_| null)
        }
        _ => None,
    }
}

/// Narrows the mappings of a nested object to the one matching the
/// declared type of the property it is mapped into.
fn filter_metadata_by_property_type(
    metadata: Vec<Mapping>,
    target: &Object,
    target_property_name: Option<&str>,
) -> Vec<Mapping> {
    let Some(target_property_name) = target_property_name else {
        return metadata;
    };
    if metadata.is_empty() {
        return metadata;
    }
    let Some(property) =
        get_property_from_hierarchy(&php::object_info(target), target_property_name)
    else {
        return metadata;
    };
    let Some(named) = property.ty.as_ref().and_then(named_class) else {
        return metadata;
    };
    let property_class = match named {
        "self" => property.class.clone(),
        "parent" => php::class_info(&property.class)
            .and_then(|info| info.parent().map(str::to_owned))
            .unwrap_or_else(|| named.to_owned()),
        _ => named.to_owned(),
    };
    let filtered: Vec<Mapping> = metadata
        .iter()
        .filter(|m| {
            m.has_transform()
                || m.target
                    .as_deref()
                    .is_some_and(|t| php::class_exists(t) && php::is_a(t, &property_class))
        })
        .cloned()
        .collect();
    if filtered.len() > 1 {
        metadata
    } else {
        filtered
    }
}

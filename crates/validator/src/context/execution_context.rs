//! Port of Symfony\Component\Validator\Context\ExecutionContext.php: the
//! state of one validation run (the root, the node being validated, the
//! violations so far, and what was validated already).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Context/ExecutionContext.php Context/ExecutionContextInterface.php

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use symfony_translation_contracts::TranslatorInterface;

use crate::constraint::ConstraintRef;
use crate::constraint_violation::{ConstraintViolation, Message};
use crate::constraint_violation_list::ConstraintViolationList;
use crate::exception::Error;
use crate::groups::Group;
use crate::mapping::MetadataRef;
use crate::util::property_path;
use crate::validator::{LazyProperty, ValidatorInterface};
use crate::violation::constraint_violation_builder::{
    ConstraintViolationBuilder, TranslationDomain,
};

/// The value of the node being validated: a value, or a getter's value
/// read on demand (`LazyProperty`).
#[derive(Debug, Clone)]
pub enum NodeValue {
    Value(Value),
    Lazy(LazyProperty),
}

impl NodeValue {
    /// The value (a lazy property is read).
    pub fn get(&self) -> Result<Value, Error> {
        match self {
            Self::Value(value) => Ok(value.clone()),
            Self::Lazy(lazy) => lazy.get_property_value(),
        }
    }
}

impl From<Value> for NodeValue {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

/// A shared validator.
pub type ValidatorRef = Arc<dyn ValidatorInterface>;

/// A shared translator.
pub type TranslatorRef = Arc<dyn TranslatorInterface>;

/// `ExecutionContext`.
pub struct ExecutionContext {
    validator: ValidatorRef,
    root: Value,
    translator: TranslatorRef,
    translation_domain: TranslationDomain,
    violations: ConstraintViolationList,
    value: NodeValue,
    object: Option<Object>,
    property_path: String,
    metadata: Option<MetadataRef>,
    group: Option<String>,
    constraint: Option<ConstraintRef>,
    /// `$cascadedGroups`: the groups that nested objects are validated
    /// against.
    cascaded_groups: Option<Vec<Group>>,
    validated_objects: HashMap<String, HashSet<String>>,
    validated_constraints: HashSet<String>,
    initialized_objects: HashSet<String>,
    /// `$cachedObjectsRefs`: the objects that got a cache key, kept alive
    /// so that their keys are not reused.
    cached_objects: Vec<Object>,
}

impl std::fmt::Debug for ExecutionContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecutionContext")
            .field("root", &self.root)
            .field("property_path", &self.property_path)
            .field("group", &self.group)
            .field("violations", &self.violations)
            .finish_non_exhaustive()
    }
}

impl ExecutionContext {
    /// `new ExecutionContext($validator, $root, $translator,
    /// $translationDomain)`.
    pub fn new(
        validator: ValidatorRef,
        root: Value,
        translator: TranslatorRef,
        translation_domain: TranslationDomain,
    ) -> Self {
        Self {
            validator,
            root,
            translator,
            translation_domain,
            violations: ConstraintViolationList::new(),
            value: NodeValue::Value(Value::Null),
            object: None,
            property_path: String::new(),
            metadata: None,
            group: None,
            constraint: None,
            cascaded_groups: None,
            validated_objects: HashMap::new(),
            validated_constraints: HashSet::new(),
            initialized_objects: HashSet::new(),
            cached_objects: Vec::new(),
        }
    }

    /// `setNode($value, $object, $metadata, $propertyPath)`.
    pub fn set_node(
        &mut self,
        value: impl Into<NodeValue>,
        object: Option<Object>,
        metadata: Option<MetadataRef>,
        property_path: &str,
    ) {
        self.value = value.into();
        self.object = object;
        self.metadata = metadata;
        property_path.clone_into(&mut self.property_path);
    }

    /// `setGroup($group)`.
    pub fn set_group(&mut self, group: Option<&str>) {
        self.group = group.map(str::to_owned);
    }

    /// `setConstraint($constraint)`.
    pub fn set_constraint(&mut self, constraint: ConstraintRef) {
        self.constraint = Some(constraint);
    }

    /// `setCascadedGroups($cascadedGroups)`.
    pub fn set_cascaded_groups(&mut self, cascaded_groups: Option<Vec<Group>>) {
        self.cascaded_groups = cascaded_groups;
    }

    /// `getCascadedGroups()`.
    pub fn get_cascaded_groups(&self) -> Option<&[Group]> {
        self.cascaded_groups.as_deref()
    }

    /// `addViolation($message, $parameters)`.
    pub fn add_violation(
        &mut self,
        message: impl Into<Message>,
        parameters: PhpArray,
    ) -> Result<(), Error> {
        let message = message.into();
        let translated =
            self.translation_domain
                .translate(&*self.translator, &message, &parameters)?;
        let invalid_value = self.get_value()?;
        self.violations.push(
            ConstraintViolation::new(
                translated,
                Some(message.to_php_string()),
                parameters,
                self.root.clone(),
                Some(self.property_path.clone()),
                invalid_value,
            )
            .with_constraint(self.constraint.clone()),
        );
        Ok(())
    }

    /// `buildViolation($message, $parameters)`.
    pub fn build_violation(
        &mut self,
        message: impl Into<Message>,
    ) -> Result<ConstraintViolationBuilder<'_>, Error> {
        self.build_violation_with(message, PhpArray::new())
    }

    /// `buildViolation($message, $parameters)` with parameters.
    pub fn build_violation_with(
        &mut self,
        message: impl Into<Message>,
        parameters: PhpArray,
    ) -> Result<ConstraintViolationBuilder<'_>, Error> {
        let invalid_value = self.get_value()?;
        Ok(ConstraintViolationBuilder::new(
            &mut self.violations,
            self.constraint.clone(),
            message,
            parameters,
            self.root.clone(),
            Some(&self.property_path),
            invalid_value,
            &*self.translator,
            self.translation_domain.clone(),
        ))
    }

    /// `getViolations()`.
    pub const fn get_violations(&self) -> &ConstraintViolationList {
        &self.violations
    }

    /// The violations, to change them.
    pub const fn violations_mut(&mut self) -> &mut ConstraintViolationList {
        &mut self.violations
    }

    /// `getValidator()`.
    pub fn get_validator(&self) -> ValidatorRef {
        self.validator.clone()
    }

    /// `getRoot()`.
    pub const fn get_root(&self) -> &Value {
        &self.root
    }

    /// `getValue()`: a lazy property is read.
    pub fn get_value(&self) -> Result<Value, Error> {
        self.value.get()
    }

    /// The node's value as set, without reading a lazy property.
    pub const fn node_value(&self) -> &NodeValue {
        &self.value
    }

    /// `getObject()`.
    pub const fn get_object(&self) -> Option<&Object> {
        self.object.as_ref()
    }

    /// `getMetadata()`.
    pub const fn get_metadata(&self) -> Option<&MetadataRef> {
        self.metadata.as_ref()
    }

    /// `getGroup()`.
    pub fn get_group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// `getConstraint()`.
    pub const fn get_constraint(&self) -> Option<&ConstraintRef> {
        self.constraint.as_ref()
    }

    /// `getClassName()`.
    pub fn get_class_name(&self) -> Option<&str> {
        self.metadata
            .as_ref()
            .and_then(|metadata| metadata.class_name())
    }

    /// `getPropertyName()`.
    pub fn get_property_name(&self) -> Option<&str> {
        self.metadata
            .as_ref()
            .and_then(|metadata| metadata.property_name())
    }

    /// `getPropertyPath($subPath)`.
    pub fn get_property_path(&self, sub_path: &str) -> String {
        property_path::append(&self.property_path, sub_path)
    }

    /// `markGroupAsValidated($cacheKey, $groupHash)`.
    pub fn mark_group_as_validated(&mut self, cache_key: &str, group_hash: &str) {
        self.validated_objects
            .entry(cache_key.to_owned())
            .or_default()
            .insert(group_hash.to_owned());
    }

    /// `isGroupValidated($cacheKey, $groupHash)`.
    pub fn is_group_validated(&self, cache_key: &str, group_hash: &str) -> bool {
        self.validated_objects
            .get(cache_key)
            .is_some_and(|groups| groups.contains(group_hash))
    }

    /// `markConstraintAsValidated($cacheKey, $constraintHash)`.
    pub fn mark_constraint_as_validated(&mut self, cache_key: &str, constraint_hash: &str) {
        self.validated_constraints
            .insert(format!("{cache_key}:{constraint_hash}"));
    }

    /// `isConstraintValidated($cacheKey, $constraintHash)`.
    pub fn is_constraint_validated(&self, cache_key: &str, constraint_hash: &str) -> bool {
        self.validated_constraints
            .contains(&format!("{cache_key}:{constraint_hash}"))
    }

    /// `markObjectAsInitialized($cacheKey)`.
    pub fn mark_object_as_initialized(&mut self, cache_key: &str) {
        self.initialized_objects.insert(cache_key.to_owned());
    }

    /// `isObjectInitialized($cacheKey)`.
    pub fn is_object_initialized(&self, cache_key: &str) -> bool {
        self.initialized_objects.contains(cache_key)
    }

    /// `generateCacheKey($object)`: a key that stays the object's while
    /// the context lives (PHP's `spl_object_id()`, the object kept
    /// alive).
    pub fn generate_cache_key(&mut self, object: &Object) -> String {
        let at = object_id(object);
        if !self
            .cached_objects
            .iter()
            .any(|kept| php2rs_compatibility_tools::value::value::same_object(kept, object))
        {
            self.cached_objects.push(object.clone());
        }
        at.to_string()
    }

    /// The translator.
    pub fn translator(&self) -> &dyn TranslatorInterface {
        &*self.translator
    }

    /// The translation domain.
    pub const fn translation_domain(&self) -> &TranslationDomain {
        &self.translation_domain
    }
}

/// `clone $context`: the clone has its own copy of the violations.
impl Clone for ExecutionContext {
    fn clone(&self) -> Self {
        Self {
            validator: self.validator.clone(),
            root: self.root.clone(),
            translator: self.translator.clone(),
            translation_domain: self.translation_domain.clone(),
            violations: self.violations.clone(),
            value: self.value.clone(),
            object: self.object.clone(),
            property_path: self.property_path.clone(),
            metadata: self.metadata.clone(),
            group: self.group.clone(),
            constraint: self.constraint.clone(),
            cascaded_groups: self.cascaded_groups.clone(),
            validated_objects: self.validated_objects.clone(),
            validated_constraints: self.validated_constraints.clone(),
            initialized_objects: self.initialized_objects.clone(),
            cached_objects: self.cached_objects.clone(),
        }
    }
}

/// An id for `object` while it is alive: its address.
pub fn object_id(object: &Object) -> usize {
    Arc::as_ptr(object).cast::<()>().addr()
}

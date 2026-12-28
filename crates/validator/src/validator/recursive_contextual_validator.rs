//! Port of Symfony\Component\Validator\Validator\RecursiveContextualValidator.php:
//! walks a value, its class metadata, its properties and getters and the
//! objects it cascades to, and runs the constraint validators in a
//! context.
//!
//! Group sequences are told apart by content in the validated-groups
//! cache, where PHP uses the object id (`spl_object_id()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! `GroupProviderInterface` (`getGroups($object)`, a list of groups or a
//! `GroupSequence`) is what a [`GroupProviderLocator`] answers for the
//! provider service a class names.
//!
//! Upstream: symfony/validator Validator/RecursiveContextualValidator.php GroupProviderInterface.php

use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use symfony_php_call_stack::with_room;

use crate::constraint::{ConstraintRef, DEFAULT_GROUP};
use crate::constraint_validator_factory::ConstraintValidatorFactoryInterface;
use crate::constraint_violation_list::ConstraintViolationList;
use crate::constraints::group_sequence::GroupSequence;
use crate::constraints::valid::Valid;
use crate::context::execution_context::{ExecutionContext, NodeValue};
use crate::exception::{Class, Error};
use crate::groups::{Group, Groups};
use crate::mapping::class_metadata::SharedClassMetadata;
use crate::mapping::factory::MetadataFactoryInterface;
use crate::mapping::generic_metadata::GenericMetadata;
use crate::mapping::member_metadata::MemberKind;
use crate::mapping::{CascadingStrategy, MetadataInterface, MetadataRef, TraversalStrategy};
use crate::object_initializer_interface::ObjectInitializerInterface;
use crate::util::property_path;
use crate::validator::{Constraints, ContextualValidatorInterface, LazyProperty};

/// The group provider service locator (`ContainerInterface`): the
/// `GroupProviderInterface` service named by a class's group provider.
pub trait GroupProviderLocator: Send + Sync {
    /// `$locator->get($provider)->getGroups($object)`: a list of groups or
    /// a `GroupSequence`.
    fn get_groups(&self, provider: &str, object: &Object) -> Result<ProvidedGroups, Error>;
}

/// What a group provider returns (`array|GroupSequence`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvidedGroups {
    /// An array: the class says if the current group is cascaded.
    List(GroupSequence),
    /// A `GroupSequence`, with its own flag.
    Sequence(GroupSequence),
}

impl ProvidedGroups {
    /// What a provider returned, `None` for a value that is neither an
    /// array nor a `GroupSequence`.
    pub fn from_value(groups: &Value) -> Option<Self> {
        if let Value::Object(returned) = groups {
            return returned
                .downcast_ref::<GroupSequence>()
                .cloned()
                .map(Self::Sequence);
        }
        GroupSequence::from_value(groups).map(Self::List)
    }

    /// The sequence, with the class's flag for an array.
    fn into_sequence(self, cascade_current_group: bool) -> GroupSequence {
        match self {
            Self::List(sequence) => sequence.with_cascade_current_group(cascade_current_group),
            Self::Sequence(sequence) => sequence,
        }
    }
}

impl From<GroupSequence> for ProvidedGroups {
    fn from(sequence: GroupSequence) -> Self {
        Self::Sequence(sequence)
    }
}

/// The context of a contextual validator: its own (`startContext()`) or
/// one it adds to (`inContext()`).
pub enum ContextHolder<'a> {
    Owned(Box<ExecutionContext>),
    Borrowed(&'a mut ExecutionContext),
}

impl Deref for ContextHolder<'_> {
    type Target = ExecutionContext;

    fn deref(&self) -> &ExecutionContext {
        match self {
            Self::Owned(context) => context,
            Self::Borrowed(context) => context,
        }
    }
}

impl DerefMut for ContextHolder<'_> {
    fn deref_mut(&mut self) -> &mut ExecutionContext {
        match self {
            Self::Owned(context) => context,
            Self::Borrowed(context) => context,
        }
    }
}

/// `RecursiveContextualValidator`.
pub struct RecursiveContextualValidator<'a> {
    context: ContextHolder<'a>,
    metadata_factory: Arc<dyn MetadataFactoryInterface>,
    validator_factory: Arc<dyn ConstraintValidatorFactoryInterface>,
    object_initializers: Vec<Arc<dyn ObjectInitializerInterface>>,
    group_provider_locator: Option<Arc<dyn GroupProviderLocator>>,
    property_metadata_existence_check: bool,
    default_property_path: String,
    default_groups: Vec<Group>,
}

/// The node state that `validate()` puts back when it is done.
struct SavedNode {
    value: NodeValue,
    object: Option<Object>,
    metadata: Option<MetadataRef>,
    path: String,
    group: Option<String>,
    constraint: Option<ConstraintRef>,
}

/// `$propertyValueCount`: how often `validatePropertyValue()` was called.
static PROPERTY_VALUE_COUNT: AtomicU64 = AtomicU64::new(0);

/// `$cacheKey.':'.$class.':'.$propertyName` with PHP's `null.':'` (an
/// empty string).
fn member_cache_key(cache_key: Option<&str>, class: &str, property: &str) -> String {
    format!("{}:{class}:{property}", cache_key.unwrap_or(""))
}

/// `$constraint instanceof Existence` (`Required`, `Optional`).
fn is_existence(constraint: &ConstraintRef) -> bool {
    constraint.is_a("Symfony\\Component\\Validator\\Constraints\\Existence")
}

/// `$object instanceof \Traversable`.
fn is_traversable(object: &Object) -> bool {
    object.instance_of("Traversable")
}

/// `$metadata` as a `ClassMetadataInterface`.
fn as_class_metadata(metadata: &MetadataRef) -> Option<Arc<SharedClassMetadata>> {
    let any: Arc<dyn std::any::Any + Send + Sync> = metadata.clone();
    any.downcast::<SharedClassMetadata>().ok()
}

/// The `get_debug_type()` of a metadata object, for messages.
fn metadata_type(metadata: &MetadataRef) -> &'static str {
    if (**metadata).downcast_ref::<GenericMetadata>().is_some() {
        "Symfony\\Component\\Validator\\Mapping\\GenericMetadata"
    } else {
        "Symfony\\Component\\Validator\\Mapping\\MetadataInterface"
    }
}

impl<'a> RecursiveContextualValidator<'a> {
    /// `new RecursiveContextualValidator($context, $metadataFactory,
    /// $validatorFactory, $objectInitializers, $groupProviderLocator,
    /// $propertyMetadataExistenceCheck)`.
    pub fn new(
        context: ContextHolder<'a>,
        metadata_factory: Arc<dyn MetadataFactoryInterface>,
        validator_factory: Arc<dyn ConstraintValidatorFactoryInterface>,
        object_initializers: Vec<Arc<dyn ObjectInitializerInterface>>,
        group_provider_locator: Option<Arc<dyn GroupProviderLocator>>,
        property_metadata_existence_check: bool,
    ) -> Self {
        let default_property_path = context.get_property_path("");
        let default_group = context
            .get_group()
            .filter(|group| !group.is_empty())
            .unwrap_or(DEFAULT_GROUP)
            .to_owned();
        Self {
            context,
            metadata_factory,
            validator_factory,
            object_initializers,
            group_provider_locator,
            property_metadata_existence_check,
            default_property_path,
            default_groups: vec![Group::Name(default_group)],
        }
    }

    /// The context.
    pub fn context(&self) -> &ExecutionContext {
        &self.context
    }

    /// The context, owned again (the context of `startContext()`).
    pub fn into_context(self) -> Option<ExecutionContext> {
        match self.context {
            ContextHolder::Owned(context) => Some(*context),
            ContextHolder::Borrowed(_) => None,
        }
    }

    fn save_node(&self) -> SavedNode {
        SavedNode {
            value: self.context.node_value().clone(),
            object: self.context.get_object().cloned(),
            metadata: self.context.get_metadata().cloned(),
            path: self.context.get_property_path(""),
            group: self.context.get_group().map(str::to_owned),
            constraint: self.context.get_constraint().cloned(),
        }
    }

    fn restore_node(&mut self, saved: SavedNode, with_constraint: bool) {
        self.context
            .set_node(saved.value, saved.object, saved.metadata, &saved.path);
        self.context.set_group(saved.group.as_deref());
        if with_constraint && let Some(constraint) = saved.constraint {
            self.context.set_constraint(constraint);
        }
    }

    /// `$groups ? $this->normalizeGroups($groups) : $this->defaultGroups`.
    fn groups_or_default(&self, groups: Option<Groups>) -> Vec<Group> {
        match groups {
            Some(groups) if !is_falsy(&groups) => groups.normalize(),
            _ => self.default_groups.clone(),
        }
    }

    /// `generateCacheKey($object, $dependsOnPropertyPath)`.
    fn generate_cache_key(&mut self, object: &Object, depends_on_property_path: bool) -> String {
        let mut cache_key = self.context.generate_cache_key(object);
        if depends_on_property_path {
            cache_key.push('\0');
            cache_key.push_str(&self.context.get_property_path(""));
        }
        cache_key
    }

    /// The cache key of a group: the group's name, or for a group sequence
    /// its content and the property path.
    fn group_hash(&self, group: &Group) -> String {
        match group {
            Group::Name(name) => name.clone(),
            Group::Sequence(sequence) => {
                format!("{sequence:?}\0{}", self.context.get_property_path(""))
            }
        }
    }

    fn class_metadata_for(&self, value: &Value) -> Result<Arc<SharedClassMetadata>, Error> {
        let metadata = self.metadata_factory.get_metadata_for(value)?;
        as_class_metadata(&metadata).ok_or_else(|| {
            Error::new(
                Class::Validator,
                format!(
                    "The metadata factory should return instances of \"\\Symfony\\Component\\Validator\\Mapping\\ClassMetadataInterface\", got: \"{}\".",
                    metadata_type(&metadata)
                ),
            )
        })
    }

    fn validate_object(
        &mut self,
        object: &Object,
        property_path: &str,
        groups: &[Group],
        traversal_strategy: TraversalStrategy,
    ) -> Result<(), Error> {
        // An object in an object comes back here: PHP's stack grows
        with_room(|| self.validate_object_node(object, property_path, groups, traversal_strategy))
    }

    /// The body of `validateObject()`.
    fn validate_object_node(
        &mut self,
        object: &Object,
        property_path: &str,
        groups: &[Group],
        traversal_strategy: TraversalStrategy,
    ) -> Result<(), Error> {
        let value = Value::Object(object.clone());
        let metadata = match self.metadata_factory.get_metadata_for(&value) {
            Ok(metadata) => metadata,
            Err(error) if error.class == Class::NoSuchMetadata => {
                // Rethrow if not Traversable
                if !is_traversable(object) {
                    return Err(error);
                }
                // Rethrow unless IMPLICIT or TRAVERSE
                if !traversal_strategy.has(TraversalStrategy(
                    TraversalStrategy::IMPLICIT.0 | TraversalStrategy::TRAVERSE.0,
                )) {
                    return Err(error);
                }
                let items = traverse(object)?;
                return self.validate_each_object_in(&items, property_path, groups);
            }
            Err(error) => return Err(error),
        };

        let Some(class_metadata) = as_class_metadata(&metadata) else {
            return Err(Error::new(
                Class::UnsupportedMetadata,
                format!(
                    "The metadata factory should return instances of \"Symfony\\Component\\Validator\\Mapping\\ClassMetadataInterface\", got: \"{}\".",
                    metadata_type(&metadata)
                ),
            ));
        };

        let cache_key = self.generate_cache_key(object, false);
        self.validate_class_node(
            object,
            Some(&cache_key),
            &class_metadata,
            property_path,
            groups.to_vec(),
            None,
            traversal_strategy,
        )
    }

    fn validate_each_object_in(
        &mut self,
        collection: &[(Value, Value)],
        property_path: &str,
        groups: &[Group],
    ) -> Result<(), Error> {
        for (key, value) in collection {
            let key = key
                .to_php_string()
                .map_or_else(String::new, |k| k.to_string_lossy().into_owned());
            let path = format!("{property_path}[{key}]");
            match value {
                // Also traverse nested arrays
                Value::Array(array) => {
                    let items = array_items(array);
                    // An array in an array: PHP's stack grows
                    with_room(|| self.validate_each_object_in(&items, &path, groups))?;
                }
                // Scalar and null values in the collection are ignored
                Value::Object(object) => {
                    self.validate_object(object, &path, groups, TraversalStrategy::IMPLICIT)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments of upstream's validateClassNode()"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept whole to compare"
    )]
    fn validate_class_node(
        &mut self,
        object: &Object,
        cache_key: Option<&str>,
        metadata: &Arc<SharedClassMetadata>,
        property_path: &str,
        groups: Vec<Group>,
        cascaded_groups: Option<&[Group]>,
        traversal_strategy: TraversalStrategy,
    ) -> Result<(), Error> {
        let metadata_ref: MetadataRef = metadata.clone();
        let object_value = Value::Object(object.clone());
        self.context.set_node(
            object_value.clone(),
            Some(object.clone()),
            Some(metadata_ref.clone()),
            property_path,
        );

        let key = cache_key.unwrap_or("");
        if !self.context.is_object_initialized(key) {
            for initializer in &self.object_initializers {
                initializer.initialize(object)?;
            }
            self.context.mark_object_as_initialized(key);
        }

        let mut remaining = Vec::new();
        for group in groups {
            // If the "Default" group is replaced by a group sequence, remember
            // to cascade the "Default" group when traversing the group
            // sequence
            let mut default_overridden = false;

            // Use the object hash for group sequences
            let group_hash = self.group_hash(&group);

            if self.context.is_group_validated(key, &group_hash) {
                // Skip this group when validating the properties and when
                // traversing the object
                continue;
            }

            // Mark the group as validated only if it's also cascaded: the
            // steps of the group sequence that replaces the "Default" group
            // cascade "Default", and the group must still be cascaded when
            // requested on its own
            if cascaded_groups.is_none_or(|cascaded| cascaded.contains(&group)) {
                self.context.mark_group_as_validated(key, &group_hash);
            }

            // Replace the "Default" group by the group sequence defined
            // for the class, if applicable.
            let mut group = group;
            if matches!(&group, Group::Name(name) if name == DEFAULT_GROUP) {
                let (sequence, service, is_provider, cascade_current_group) = {
                    let class_metadata = metadata.read();
                    (
                        class_metadata
                            .has_group_sequence()
                            .then(|| class_metadata.get_group_sequence().cloned())
                            .flatten(),
                        class_metadata.get_group_provider().map(str::to_owned),
                        class_metadata.is_group_sequence_provider(),
                        class_metadata.get_cascade_current_group(),
                    )
                };
                if let Some(sequence) = sequence {
                    // The group sequence is statically defined for the class
                    group = Group::Sequence(sequence);
                    default_overridden = true;
                } else if is_provider {
                    let provided = if let Some(service) = service {
                        let Some(locator) = &self.group_provider_locator else {
                            return Err(Error::php(
                                php2rs_compatibility_tools::value::Thrown::new(
                                    "LogicException",
                                    "A group provider locator is required when using group provider.",
                                    0,
                                ),
                            ));
                        };
                        locator.get_groups(&service, object)?
                    } else {
                        // The group sequence is dynamically obtained from the
                        // validated object
                        provided_groups(object)?
                    };
                    // a provider that returns an array has no flag of its
                    // own, so the one declared on the class applies
                    group = Group::Sequence(provided.into_sequence(cascade_current_group));
                    default_overridden = true;
                }
            }

            // If the groups (=[<G1,G2>,G3,G4]) contain a group sequence
            // (=<G1,G2>), then call validateClassNode() with each entry of the
            // group sequence and abort if necessary (G1, G2)
            match group {
                Group::Sequence(sequence) => {
                    self.step_through_group_sequence(
                        &object_value,
                        Some(object),
                        cache_key,
                        &metadata_ref,
                        property_path,
                        traversal_strategy,
                        &sequence,
                        default_overridden.then_some(DEFAULT_GROUP),
                    )?;
                    // Skip the group sequence when validating properties,
                    // because stepThroughGroupSequence() already validates
                    // the properties
                }
                Group::Name(name) => {
                    self.validate_in_group(
                        NodeValue::Value(object_value.clone()),
                        cache_key,
                        &metadata_ref,
                        &name,
                        cascaded_groups,
                    )?;
                    remaining.push(Group::Name(name));
                }
            }
        }

        // If no more groups should be validated for the property nodes,
        // we can safely quit
        if remaining.is_empty() {
            return Ok(());
        }

        // Validate all properties against their constraints
        let (properties, metadata_traversal) = {
            let class_metadata = metadata.read();
            let properties: Vec<_> = class_metadata
                .get_constrained_properties()
                .into_iter()
                .map(|name| {
                    let members = class_metadata.get_property_metadata_refs(&name);
                    (name, members)
                })
                .collect();
            (properties, class_metadata.get_traversal_strategy())
        };
        for (property_name, members) in properties {
            // If constraints are defined both on the getter of a property as
            // well as on the property itself, then getPropertyMetadata()
            // returns two metadata objects, not just one
            for property_metadata in members {
                let property_value = if *property_metadata.kind() == MemberKind::Getter {
                    let getter = property_metadata.clone();
                    let target = object_value.clone();
                    NodeValue::Lazy(LazyProperty::new(move || {
                        getter.get_property_value(&target)
                    }))
                } else {
                    NodeValue::Value(property_metadata.get_property_value(&object_value)?)
                };

                let member: MetadataRef = property_metadata;
                self.validate_generic_node(
                    property_value,
                    Some(object),
                    Some(&member_cache_key(cache_key, object.class(), &property_name)),
                    &member,
                    &property_path::append(property_path, &property_name),
                    remaining.clone(),
                    cascaded_groups,
                    cascaded_groups,
                    TraversalStrategy::IMPLICIT,
                )?;
            }
        }

        // If no specific traversal strategy was requested when this method
        // was called, use the traversal strategy of the class' metadata
        let traversal_strategy = if traversal_strategy.has(TraversalStrategy::IMPLICIT) {
            metadata_traversal
        } else {
            traversal_strategy
        };

        // Traverse only if IMPLICIT or TRAVERSE
        if !traversal_strategy.has(TraversalStrategy(
            TraversalStrategy::IMPLICIT.0 | TraversalStrategy::TRAVERSE.0,
        )) {
            return Ok(());
        }

        // If IMPLICIT, stop unless we deal with a Traversable
        if traversal_strategy.has(TraversalStrategy::IMPLICIT) && !is_traversable(object) {
            return Ok(());
        }

        // If TRAVERSE, fail if we have no Traversable
        if !is_traversable(object) {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "Traversal was enabled for \"{}\", but this class does not implement \"\\Traversable\".",
                    php2rs_compatibility_tools::value::value::debug_class_name(object.class())
                ),
            ));
        }

        let items = traverse(object)?;
        self.validate_each_object_in(&items, property_path, &remaining)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments of upstream's validateGenericNode()"
    )]
    fn validate_generic_node(
        &mut self,
        value: NodeValue,
        object: Option<&Object>,
        cache_key: Option<&str>,
        metadata: &MetadataRef,
        property_path: &str,
        groups: Vec<Group>,
        cascaded_groups: Option<&[Group]>,
        nested_cascaded_groups: Option<&[Group]>,
        traversal_strategy: TraversalStrategy,
    ) -> Result<(), Error> {
        self.context.set_node(
            value.clone(),
            object.cloned(),
            Some(metadata.clone()),
            property_path,
        );

        let mut remaining = Vec::new();
        for group in groups {
            match group {
                Group::Sequence(sequence) => {
                    let node = match &value {
                        NodeValue::Value(v) => v.clone(),
                        NodeValue::Lazy(lazy) => lazy.get_property_value()?,
                    };
                    self.step_through_group_sequence(
                        &node,
                        object,
                        cache_key,
                        metadata,
                        property_path,
                        traversal_strategy,
                        &sequence,
                        None,
                    )?;
                    // Skip the group sequence when cascading, as the cascading
                    // logic is already done in stepThroughGroupSequence()
                }
                Group::Name(name) => {
                    self.validate_in_group(
                        value.clone(),
                        cache_key,
                        metadata,
                        &name,
                        nested_cascaded_groups,
                    )?;
                    remaining.push(Group::Name(name));
                }
            }
        }

        if remaining.is_empty() {
            return Ok(());
        }

        if matches!(&value, NodeValue::Value(Value::Null)) {
            return Ok(());
        }

        let cascading_strategy = metadata.get_cascading_strategy();

        // Quit unless we cascade
        if cascading_strategy != CascadingStrategy::Cascade {
            return Ok(());
        }

        // A Valid constraint carrying groups only cascades when one of them
        // is being validated
        if let Some(cascade_groups) = metadata.get_cascade_groups()
            && !remaining
                .iter()
                .any(|group| matches!(group, Group::Name(name) if cascade_groups.contains(name)))
        {
            return Ok(());
        }

        // If no specific traversal strategy was requested when this method
        // was called, use the traversal strategy of the node's metadata
        let traversal_strategy = if traversal_strategy.has(TraversalStrategy::IMPLICIT) {
            metadata.get_traversal_strategy()
        } else {
            traversal_strategy
        };

        // The $cascadedGroups property is set, if the "Default" group is
        // overridden by a group sequence
        // See validateClassNode()
        let cascaded_groups = match cascaded_groups {
            Some(groups) if !groups.is_empty() => groups.to_vec(),
            _ => remaining,
        };

        let value = match value {
            NodeValue::Value(value) => value,
            NodeValue::Lazy(lazy) => {
                let value = lazy.get_property_value()?;
                if value.is_null() {
                    return Ok(());
                }
                value
            }
        };

        match &value {
            // Arrays are always traversed, independent of the specified
            // traversal strategy
            Value::Array(array) => {
                let items = array_items(array);
                self.validate_each_object_in(&items, property_path, &cascaded_groups)
            }
            Value::Object(object) => {
                // Currently, the traversal strategy can only be TRAVERSE for
                // a generic node if the cascading strategy is CASCADE. Thus,
                // traversable objects will always be handled within
                // validateObject() and there's nothing more to do here.
                self.validate_object(object, property_path, &cascaded_groups, traversal_strategy)
            }
            other => Err(Error::new(
                Class::NoSuchMetadata,
                format!(
                    "Cannot create metadata for non-objects. Got: \"{}\".",
                    gettype(other)
                ),
            )),
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments of upstream's stepThroughGroupSequence()"
    )]
    fn step_through_group_sequence(
        &mut self,
        value: &Value,
        object: Option<&Object>,
        cache_key: Option<&str>,
        metadata: &MetadataRef,
        property_path: &str,
        traversal_strategy: TraversalStrategy,
        group_sequence: &GroupSequence,
        cascaded_group: Option<&str>,
    ) -> Result<(), Error> {
        let violation_count = self.context.get_violations().count();
        let cascaded_groups = cascaded_group
            .filter(|group| !group.is_empty())
            .map(|group| vec![Group::Name(group.to_owned())]);

        for group_in_sequence in &group_sequence.groups {
            let groups: Vec<Group> = group_in_sequence
                .groups()
                .into_iter()
                .map(Group::Name)
                .collect();

            // The cascaded group is set only when the sequence replaced the
            // class's "Default" group
            let step_cascaded_groups = cascaded_groups.clone().map(|mut cascaded| {
                if group_sequence.cascade_current_group {
                    for group in &groups {
                        if !cascaded.contains(group) {
                            cascaded.push(group.clone());
                        }
                    }
                }
                cascaded
            });

            match (as_class_metadata(metadata), value) {
                (Some(class_metadata), Value::Object(class_object)) => {
                    self.validate_class_node(
                        class_object,
                        cache_key,
                        &class_metadata,
                        property_path,
                        groups,
                        step_cascaded_groups.as_deref(),
                        traversal_strategy,
                    )?;
                }
                _ => {
                    self.validate_generic_node(
                        NodeValue::Value(value.clone()),
                        object,
                        cache_key,
                        metadata,
                        property_path,
                        groups,
                        step_cascaded_groups.as_deref(),
                        step_cascaded_groups.as_deref(),
                        traversal_strategy,
                    )?;
                }
            }

            // Abort sequence validation if a violation was generated
            if self.context.get_violations().count() > violation_count {
                break;
            }
        }

        // Restore the node for the groups validated after the sequence, as
        // the steps leave the context on the last node they validated
        self.context.set_node(
            value.clone(),
            object.cloned(),
            Some(metadata.clone()),
            property_path,
        );
        Ok(())
    }

    fn validate_in_group(
        &mut self,
        value: NodeValue,
        cache_key: Option<&str>,
        metadata: &MetadataRef,
        group: &str,
        cascaded_groups: Option<&[Group]>,
    ) -> Result<(), Error> {
        self.context.set_group(Some(group));

        let mut value = value;
        for constraint in metadata.find_constraints(group) {
            if is_existence(&constraint) {
                continue;
            }

            // Prevent duplicate validation of constraints, in the case
            // that constraints belong to multiple validated groups
            if let Some(cache_key) = cache_key {
                let as_object: Object = constraint.clone();
                let mut constraint_hash = self.generate_cache_key(&as_object, true);
                // instanceof Valid: In case of using a Valid constraint with
                // many groups it makes a reference object get validated by
                // each group
                if constraint.is_composite() || constraint.downcast_ref::<Valid>().is_some() {
                    constraint_hash.push_str(group);
                }

                if self
                    .context
                    .is_constraint_validated(cache_key, &constraint_hash)
                {
                    continue;
                }

                self.context
                    .mark_constraint_as_validated(cache_key, &constraint_hash);
            }

            self.context.set_constraint(constraint.clone());

            let validator = self.validator_factory.get_instance(&*constraint)?;

            if let NodeValue::Lazy(lazy) = &value {
                value = NodeValue::Value(lazy.get_property_value()?);
            }
            let NodeValue::Value(current) = &value else {
                continue;
            };

            let previous_cascaded_groups =
                self.context.get_cascaded_groups().map(<[Group]>::to_vec);
            self.context
                .set_cascaded_groups(cascaded_groups.map(<[Group]>::to_vec));

            let result = validator.validate(current, &*constraint, &mut self.context);

            // PHP does this in a `finally` block, after the violation for an
            // unexpected value, which does not read the cascaded groups
            self.context.set_cascaded_groups(previous_cascaded_groups);

            match result {
                Err(Error {
                    class: Class::UnexpectedValue(expected_type),
                    ..
                }) => {
                    self.context
                        .build_violation("This value should be of type {{ type }}.")?
                        .set_parameter("{{ type }}", Value::string(expected_type.as_str()))
                        .add_violation()?;
                }
                other => other?,
            }
        }
        Ok(())
    }
}

/// PHP's falsy groups: `''`, `[]`.
fn is_falsy(groups: &Groups) -> bool {
    match groups {
        Groups::One(Group::Name(name)) => name.is_empty() || name == "0",
        Groups::One(Group::Sequence(_)) => false,
        Groups::List(list) => list.is_empty(),
    }
}

/// `gettype($value)`.
fn gettype(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        _ => "object",
    }
}

/// The entries of an array, in order.
fn array_items(array: &PhpArray) -> Vec<(Value, Value)> {
    array
        .iter()
        .map(|(key, value)| (Value::from(key.clone()), value.clone()))
        .collect()
}

/// `foreach ($object as $key => $value)`.
fn traverse(object: &Object) -> Result<Vec<(Value, Value)>, Error> {
    match object.traverse() {
        Some(result) => result.map_err(Error::php),
        None => Ok(Vec::new()),
    }
}

/// `$object->getGroupSequence()`.
fn provided_groups(object: &Object) -> Result<ProvidedGroups, Error> {
    let result = php2rs_compatibility_tools::value::reflection::engine::call(
        object,
        "getGroupSequence",
        &[],
    )
    .map_err(Error::php)?;
    ProvidedGroups::from_value(&result).ok_or_else(|| {
        Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "TypeError",
            format!(
                "Symfony\\Component\\Validator\\Constraints\\GroupSequence::__construct(): Argument #1 ($groups) must be of type array, {} given",
                result.debug_type()
            ),
            0,
        ))
    })
}

impl ContextualValidatorInterface for RecursiveContextualValidator<'_> {
    fn at_path(&mut self, path: &str) -> Result<(), Error> {
        self.default_property_path = self.context.get_property_path(path);
        Ok(())
    }

    fn validate(
        &mut self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> Result<(), Error> {
        let groups = self.groups_or_default(groups);
        let saved = self.save_node();
        let previous_object = self.context.get_object().cloned();

        // If explicit constraints are passed, validate the value against
        // those constraints
        if let Some(constraints) = constraints {
            let mut metadata = GenericMetadata::new();
            metadata.add_constraints(constraints.to_list())?;
            let metadata: MetadataRef = Arc::new(metadata);

            let cache_key = match value {
                Value::Object(object) => Some(self.generate_cache_key(object, false)),
                _ => None,
            };
            let path = self.default_property_path.clone();
            let cascaded_groups = self.context.get_cascaded_groups().map(<[Group]>::to_vec);
            let result = self.validate_generic_node(
                NodeValue::Value(value.clone()),
                previous_object.as_ref(),
                cache_key.as_deref(),
                &metadata,
                &path,
                groups,
                None,
                cascaded_groups.as_deref(),
                TraversalStrategy::IMPLICIT,
            );
            self.restore_node(saved, true);
            return result;
        }

        // If an object is passed without explicit constraints, validate that
        // object against the constraints defined for the object's class
        if let Value::Object(object) = value {
            let path = self.default_property_path.clone();
            let result = self.validate_object(object, &path, &groups, TraversalStrategy::IMPLICIT);
            self.restore_node(saved, false);
            return result;
        }

        // If an array is passed without explicit constraints, validate each
        // object in the array
        if let Value::Array(array) = value {
            let path = self.default_property_path.clone();
            let items = array_items(array);
            let result = self.validate_each_object_in(&items, &path, &groups);
            self.restore_node(saved, false);
            return result;
        }

        Err(Error::new(
            Class::Runtime,
            format!(
                "Cannot validate values of type \"{}\" automatically. Please provide a constraint.",
                value.debug_type()
            ),
        ))
    }

    fn validate_property(
        &mut self,
        object: &Object,
        property_name: &str,
        groups: Option<Groups>,
    ) -> Result<(), Error> {
        let object_value = Value::Object(object.clone());
        let class_metadata = self.class_metadata_for(&object_value)?;
        let (property_metadatas, class_name) = {
            let class_metadata = class_metadata.read();
            (
                class_metadata.get_property_metadata_refs(property_name),
                class_metadata.get_class_name().to_owned(),
            )
        };

        if self.property_metadata_existence_check && property_metadatas.is_empty() {
            return Err(Error::new(
                Class::Validator,
                format!(
                    "The property \"{property_name}\" does not exist in class \"{class_name}\"."
                ),
            ));
        }
        let groups = self.groups_or_default(groups);
        let cache_key = self.generate_cache_key(object, false);
        let property_path = property_path::append(&self.default_property_path, property_name);

        let saved = self.save_node();

        let mut result = Ok(());
        for property_metadata in property_metadatas {
            let property_value = match property_metadata.get_property_value(&object_value) {
                Ok(value) => value,
                Err(error) => {
                    result = Err(error);
                    break;
                }
            };
            let member: MetadataRef = property_metadata;
            result = self.validate_generic_node(
                NodeValue::Value(property_value),
                Some(object),
                Some(&member_cache_key(
                    Some(&cache_key),
                    object.class(),
                    property_name,
                )),
                &member,
                &property_path,
                groups.clone(),
                None,
                None,
                TraversalStrategy::IMPLICIT,
            );
            if result.is_err() {
                break;
            }
        }

        self.restore_node(saved, false);
        result
    }

    fn validate_property_value(
        &mut self,
        object_or_class: &Value,
        property_name: &str,
        value: &Value,
        groups: Option<Groups>,
    ) -> Result<(), Error> {
        let class_metadata = self.class_metadata_for(object_or_class)?;
        let (property_metadatas, class_name) = {
            let class_metadata = class_metadata.read();
            (
                class_metadata.get_property_metadata_refs(property_name),
                class_metadata.get_class_name().to_owned(),
            )
        };

        if self.property_metadata_existence_check && property_metadatas.is_empty() {
            return Err(Error::new(
                Class::Validator,
                format!(
                    "The property \"{property_name}\" does not exist in class \"{class_name}\"."
                ),
            ));
        }
        let groups = self.groups_or_default(groups);

        let (object, class, cache_key, property_path) = match object_or_class {
            Value::Object(object) => {
                let cache_key = self.generate_cache_key(object, false);
                (
                    Some(object.clone()),
                    object.class().to_owned(),
                    Some(cache_key),
                    property_path::append(&self.default_property_path, property_name),
                )
            }
            // $objectOrClass contains a class name
            other => (
                None,
                other
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
                None,
                self.default_property_path.clone(),
            ),
        };

        let saved = self.save_node();

        // The value can differ between calls and from the value of the
        // property, so each call needs its own key
        let cache_key = format!(
            "{}:{}",
            member_cache_key(cache_key.as_deref(), &class, property_name),
            PROPERTY_VALUE_COUNT.fetch_add(1, Ordering::Relaxed) + 1
        );

        let mut result = Ok(());
        for property_metadata in property_metadatas {
            let member: MetadataRef = property_metadata;
            result = self.validate_generic_node(
                NodeValue::Value(value.clone()),
                object.as_ref(),
                Some(&cache_key),
                &member,
                &property_path,
                groups.clone(),
                None,
                None,
                TraversalStrategy::IMPLICIT,
            );
            if result.is_err() {
                break;
            }
        }

        self.restore_node(saved, false);
        result
    }

    fn get_violations(&self) -> ConstraintViolationList {
        self.context.get_violations().clone()
    }
}

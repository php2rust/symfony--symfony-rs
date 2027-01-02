//! Port of Symfony\Component\Validator\Mapping\ClassMetadata.php: the
//! constraints of a class, of its properties and of its getters, and its
//! group sequence.
//!
//! PHP shares one `PropertyMetadata` object between `$members` and
//! `$properties` (or `$getters`). Here the members live in one list and
//! the indexes refer to them by [`MemberId`], so a constraint added
//! through one index is seen through the other, as in PHP.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/ClassMetadata.php Mapping/ClassMetadataInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, Type};
use symfony_type_info::class_table;

use crate::constraint::{Constraint, ConstraintRef, Target};
use crate::constraints::Common;
use crate::constraints::cascade::Cascade;
use crate::constraints::group_sequence::{GroupSequence, Step};
use crate::constraints::traverse::Traverse;
use crate::constraints::valid::Valid;
use crate::exception::{Class, Error};
use crate::mapping::generic_metadata::{AutoMappingStrategy, GenericMetadata};
use crate::mapping::member_metadata::{MemberKind, MemberMetadata, class_info};
use crate::mapping::{CascadingStrategy, MetadataInterface, TraversalStrategy};

/// `Symfony\Component\Validator\GroupSequenceProviderInterface`.
pub const GROUP_SEQUENCE_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Validator\\GroupSequenceProviderInterface";

/// The identity of a member in its [`ClassMetadata`] (PHP's `===` on the
/// member object).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberId(pub(crate) usize);

/// `ClassMetadata`.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's flags")]
pub struct ClassMetadata {
    pub(crate) generic: GenericMetadata,
    pub(crate) name: String,
    pub(crate) default_group: String,
    pub(crate) arena: Vec<Arc<MemberMetadata>>,
    pub(crate) members: Vec<(String, Vec<MemberId>)>,
    pub(crate) properties: Vec<(String, MemberId)>,
    pub(crate) getters: Vec<(String, MemberId)>,
    pub(crate) group_sequence: Option<GroupSequence>,
    pub(crate) group_sequence_provider: bool,
    pub(crate) group_provider: Option<String>,
    pub(crate) cascade_current_group: bool,
    pub(crate) cascading_strategy: CascadingStrategy,
    pub(crate) traversal_strategy: TraversalStrategy,
}

fn index_get(index: &[(String, MemberId)], property: &str) -> Option<MemberId> {
    index.iter().find(|(p, _)| p == property).map(|(_, id)| *id)
}

fn index_set(index: &mut Vec<(String, MemberId)>, property: &str, id: MemberId) {
    if index_get(index, property).is_none() {
        index.push((property.to_owned(), id));
    }
}

impl ClassMetadata {
    /// `new ClassMetadata($class)`.
    pub fn new(class: &str) -> Self {
        // class name without namespace
        let default_group = class.rsplit_once('\\').map_or(class, |(_, short)| short);
        Self {
            generic: GenericMetadata::new(),
            name: class.to_owned(),
            default_group: default_group.to_owned(),
            arena: Vec::new(),
            members: Vec::new(),
            properties: Vec::new(),
            getters: Vec::new(),
            group_sequence: None,
            group_sequence_provider: false,
            group_provider: None,
            cascade_current_group: false,
            cascading_strategy: CascadingStrategy::None,
            traversal_strategy: TraversalStrategy::IMPLICIT,
        }
    }

    /// `getClassName()`.
    pub fn get_class_name(&self) -> &str {
        &self.name
    }

    /// `getDefaultGroup()`.
    pub fn get_default_group(&self) -> &str {
        &self.default_group
    }

    /// `hasConstraints()`.
    pub const fn has_constraints(&self) -> bool {
        self.generic.has_constraints()
    }

    /// `getAutoMappingStrategy()`.
    pub const fn get_auto_mapping_strategy(&self) -> AutoMappingStrategy {
        self.generic.get_auto_mapping_strategy()
    }

    /// The member behind an id.
    pub fn member(&self, id: MemberId) -> &MemberMetadata {
        &self.arena[id.0]
    }

    /// The member behind an id, shared.
    pub fn member_ref(&self, id: MemberId) -> Arc<MemberMetadata> {
        self.arena[id.0].clone()
    }

    fn member_mut(&mut self, id: MemberId) -> &mut MemberMetadata {
        Arc::make_mut(&mut self.arena[id.0])
    }

    /// Puts `new` where the constraint object `old` is, in the class's
    /// constraints and its members': what setting a property of a
    /// constraint object the metadata holds does in PHP.
    pub fn replace_constraint(&mut self, old: &ConstraintRef, new: &ConstraintRef) {
        self.generic.replace_constraint(old, new);
        for member in &mut self.arena {
            if member.get_constraints().iter().any(|c| Arc::ptr_eq(c, old)) {
                Arc::make_mut(member).replace_constraint(old, new);
            }
        }
    }

    /// `addConstraint($constraint)`.
    pub fn add_constraint(&mut self, constraint: ConstraintRef) -> Result<&mut Self, Error> {
        check_constraint(&*constraint)?;

        if let Some(traverse) = constraint.downcast_ref::<Traverse>() {
            self.traversal_strategy = if traverse.traverse {
                TraversalStrategy::TRAVERSE
            } else {
                TraversalStrategy::NONE
            };
            // The constraint is not added
            return Ok(self);
        }

        if let Some(cascade) = constraint.downcast_ref::<Cascade>() {
            self.cascading_strategy = CascadingStrategy::Cascade;
            let properties = class_info(&self.name).map_or_else(Vec::new, |info| info.properties);
            for property in properties {
                if cascade.excludes(&property.name) {
                    continue;
                }
                if property.is_virtual() && !property.hooks.has_get() {
                    continue;
                }
                if can_cascade(property.ty.as_ref()) {
                    let valid: ConstraintRef = Arc::new(Valid::new(Common::default(), None));
                    self.add_property_constraint(&property.name, valid)?;
                }
            }
            // The constraint is not added
            return Ok(self);
        }

        constraint.add_implicit_group_name(&self.default_group);

        if let Some(valid) = constraint.downcast_ref::<Valid>()
            && valid.groups().is_none()
        {
            self.cascading_strategy = CascadingStrategy::Cascade;
            self.traversal_strategy = if valid.traverse {
                TraversalStrategy::IMPLICIT
            } else {
                TraversalStrategy::NONE
            };
            // The constraint is not added
            return Ok(self);
        }

        self.generic.add_constraint(constraint)?;
        Ok(self)
    }

    /// `addConstraints($constraints)`.
    pub fn add_constraints(&mut self, constraints: Vec<ConstraintRef>) -> Result<&mut Self, Error> {
        for constraint in constraints {
            self.add_constraint(constraint)?;
        }
        Ok(self)
    }

    fn push_member(&mut self, member: MemberMetadata) -> MemberId {
        self.arena.push(Arc::new(member));
        MemberId(self.arena.len() - 1)
    }

    /// `addPropertyMetadata()`: append to `$members[$property]`.
    fn add_property_metadata(&mut self, id: MemberId) {
        let property = self.arena[id.0].get_property_name().to_owned();
        match self.members.iter_mut().find(|(p, _)| *p == property) {
            Some((_, list)) => list.push(id),
            None => self.members.push((property, vec![id])),
        }
    }

    /// `addPropertyConstraint($property, $constraint)`.
    pub fn add_property_constraint(
        &mut self,
        property: &str,
        constraint: ConstraintRef,
    ) -> Result<&mut Self, Error> {
        let id = if let Some(id) = index_get(&self.properties, property) {
            id
        } else {
            let member = MemberMetadata::property(&self.name, property)?;
            let id = self.push_member(member);
            index_set(&mut self.properties, property, id);
            self.add_property_metadata(id);
            id
        };
        constraint.add_implicit_group_name(&self.default_group);
        self.member_mut(id).add_constraint(constraint)?;
        Ok(self)
    }

    /// `addPropertyConstraints($property, $constraints)`.
    pub fn add_property_constraints(
        &mut self,
        property: &str,
        constraints: Vec<ConstraintRef>,
    ) -> Result<&mut Self, Error> {
        for constraint in constraints {
            self.add_property_constraint(property, constraint)?;
        }
        Ok(self)
    }

    /// `addGetterConstraint($property, $constraint)`.
    pub fn add_getter_constraint(
        &mut self,
        property: &str,
        constraint: ConstraintRef,
    ) -> Result<&mut Self, Error> {
        self.add_getter_method_constraint_inner(property, None, constraint)
    }

    /// `addGetterMethodConstraint($property, $method, $constraint)`.
    pub fn add_getter_method_constraint(
        &mut self,
        property: &str,
        method: &str,
        constraint: ConstraintRef,
    ) -> Result<&mut Self, Error> {
        self.add_getter_method_constraint_inner(property, Some(method), constraint)
    }

    fn add_getter_method_constraint_inner(
        &mut self,
        property: &str,
        method: Option<&str>,
        constraint: ConstraintRef,
    ) -> Result<&mut Self, Error> {
        let id = if let Some(id) = index_get(&self.getters, property) {
            id
        } else {
            let member = MemberMetadata::getter(&self.name, property, method)?;
            let id = self.push_member(member);
            index_set(&mut self.getters, property, id);
            self.add_property_metadata(id);
            id
        };
        constraint.add_implicit_group_name(&self.default_group);
        self.member_mut(id).add_constraint(constraint)?;
        Ok(self)
    }

    /// `addGetterConstraints($property, $constraints)`.
    pub fn add_getter_constraints(
        &mut self,
        property: &str,
        constraints: Vec<ConstraintRef>,
    ) -> Result<&mut Self, Error> {
        for constraint in constraints {
            self.add_getter_constraint(property, constraint)?;
        }
        Ok(self)
    }

    /// `addGetterMethodConstraints($property, $method, $constraints)`.
    pub fn add_getter_method_constraints(
        &mut self,
        property: &str,
        method: &str,
        constraints: Vec<ConstraintRef>,
    ) -> Result<&mut Self, Error> {
        for constraint in constraints {
            self.add_getter_method_constraint(property, method, constraint)?;
        }
        Ok(self)
    }

    /// `mergeConstraints($source)`.
    pub fn merge_constraints(&mut self, source: &Self) -> Result<(), Error> {
        if !self.is_group_sequence_provider() && source.is_group_sequence_provider() {
            self.set_group_provider(source.get_group_provider().map(str::to_owned));
            self.set_cascade_current_group(source.get_cascade_current_group());
            self.set_group_sequence_provider(true)?;
        }

        if self.traversal_strategy == TraversalStrategy::IMPLICIT {
            self.traversal_strategy = source.get_traversal_strategy();
        }

        for constraint in source.get_constraints() {
            self.add_constraint(constraint.clone_constraint())?;
        }

        for property in source.get_constrained_properties() {
            for member in source.get_property_metadata(&property) {
                let mut member = member.deep_clone();

                for constraint in member.get_constraints() {
                    constraint.add_implicit_group_name(&self.default_group);
                    member.add_constraint(constraint)?;
                }

                if member.is_private(&self.name)? {
                    let id = self.push_member(member);
                    self.add_property_metadata(id);
                } else {
                    let property = member.get_property_name().to_owned();
                    let kind = member.kind().clone();
                    let id = self.push_member(member);
                    self.add_property_metadata(id);
                    match kind {
                        MemberKind::Property => index_set(&mut self.properties, &property, id),
                        MemberKind::Getter => index_set(&mut self.getters, &property, id),
                    }
                }
            }
        }
        Ok(())
    }

    /// `removeUnusedAutoMappingPlaceholders($placeholders)`: `property =>
    /// [placeholder, strategy]`.
    pub fn remove_unused_auto_mapping_placeholders(
        &mut self,
        placeholders: &[(String, MemberId, AutoMappingStrategy)],
    ) {
        for (property, placeholder, strategy) in placeholders {
            let member = &self.arena[placeholder.0];
            if !member.has_constraints()
                && *strategy == member.get_auto_mapping_strategy()
                && member.get_cascading_strategy() == CascadingStrategy::None
            {
                if let Some((_, list)) = self.members.iter_mut().find(|(p, _)| p == property) {
                    list.retain(|id| id != placeholder);
                }
                if index_get(&self.properties, property) == Some(*placeholder) {
                    self.properties.retain(|(p, _)| p != property);
                }
            }

            // unset() then set again: the property moves to the end, or
            // goes when it has no members left.
            if let Some(position) = self.members.iter().position(|(p, _)| p == property) {
                let entry = self.members.remove(position);
                if !entry.1.is_empty() {
                    self.members.push(entry);
                }
            }
        }
    }

    /// `hasPropertyMetadata($property)`.
    pub fn has_property_metadata(&self, property: &str) -> bool {
        self.members.iter().any(|(p, _)| p == property)
    }

    /// `getPropertyMetadata($property)`.
    pub fn get_property_metadata(&self, property: &str) -> Vec<&MemberMetadata> {
        self.get_property_metadata_ids(property)
            .into_iter()
            .map(|id| &*self.arena[id.0])
            .collect()
    }

    /// `getPropertyMetadata($property)`, shared.
    pub fn get_property_metadata_refs(&self, property: &str) -> Vec<Arc<MemberMetadata>> {
        self.get_property_metadata_ids(property)
            .into_iter()
            .map(|id| self.arena[id.0].clone())
            .collect()
    }

    /// The ids of `getPropertyMetadata($property)`.
    pub fn get_property_metadata_ids(&self, property: &str) -> Vec<MemberId> {
        self.members
            .iter()
            .find(|(p, _)| p == property)
            .map_or_else(Vec::new, |(_, list)| list.clone())
    }

    /// `getConstrainedProperties()`.
    pub fn get_constrained_properties(&self) -> Vec<String> {
        self.members.iter().map(|(p, _)| p.clone()).collect()
    }

    /// `setGroupSequence($groupSequence)`.
    pub fn set_group_sequence(
        &mut self,
        group_sequence: GroupSequence,
    ) -> Result<&mut Self, Error> {
        if self.is_group_sequence_provider() {
            return Err(Error::new(
                Class::GroupDefinition,
                "Defining a static group sequence is not allowed with a group sequence provider.",
            ));
        }

        // the ::class constant of the annotated class is an alias of its group name
        let is_alias = |step: &Step| matches!(step, Step::Group(group) if group.trim_start_matches('\\') == self.name && *group != self.default_group);
        let group_sequence = if group_sequence.groups.iter().any(is_alias) {
            let cascade_current_group = group_sequence.cascade_current_group;
            GroupSequence::new(group_sequence.groups.into_iter().map(|step| {
                if is_alias(&step) {
                    Step::Group(self.default_group.clone())
                } else {
                    step
                }
            }))
            .with_cascade_current_group(cascade_current_group)
        } else {
            group_sequence
        };

        let contains = |group: &str| {
            group_sequence
                .groups
                .iter()
                .any(|step| matches!(step, Step::Group(g) if g == group))
        };
        if contains(crate::constraint::DEFAULT_GROUP) {
            return Err(Error::new(
                Class::GroupDefinition,
                format!(
                    "The group \"{}\" is not allowed in group sequences.",
                    crate::constraint::DEFAULT_GROUP
                ),
            ));
        }
        if !contains(&self.default_group) {
            return Err(Error::new(
                Class::GroupDefinition,
                format!(
                    "The group \"{}\" is missing in the group sequence.",
                    self.default_group
                ),
            ));
        }
        self.group_sequence = Some(group_sequence);
        Ok(self)
    }

    /// `hasGroupSequence()`.
    pub fn has_group_sequence(&self) -> bool {
        self.group_sequence
            .as_ref()
            .is_some_and(|sequence| !sequence.groups.is_empty())
    }

    /// `getGroupSequence()`.
    pub const fn get_group_sequence(&self) -> Option<&GroupSequence> {
        self.group_sequence.as_ref()
    }

    /// `setGroupSequenceProvider($active)`.
    pub fn set_group_sequence_provider(&mut self, active: bool) -> Result<(), Error> {
        if self.has_group_sequence() {
            return Err(Error::new(
                Class::GroupDefinition,
                "Defining a group sequence provider is not allowed with a static group sequence.",
            ));
        }
        if self.group_provider.is_none()
            && !class_table::is_a(&self.name, GROUP_SEQUENCE_PROVIDER_INTERFACE)
        {
            return Err(Error::new(
                Class::GroupDefinition,
                format!(
                    "Class \"{}\" must implement GroupSequenceProviderInterface.",
                    self.name
                ),
            ));
        }
        self.group_sequence_provider = active;
        Ok(())
    }

    /// `isGroupSequenceProvider()`.
    pub const fn is_group_sequence_provider(&self) -> bool {
        self.group_sequence_provider
    }

    /// `setGroupProvider($provider)`.
    pub fn set_group_provider(&mut self, provider: Option<String>) {
        self.group_provider = provider;
    }

    /// `getGroupProvider()`.
    pub fn get_group_provider(&self) -> Option<&str> {
        self.group_provider.as_deref()
    }

    /// `setCascadeCurrentGroup($cascadeCurrentGroup)`: whether the group
    /// being stepped through is cascaded to referenced objects, for a
    /// sequence that the group sequence provider returns as an array.
    pub const fn set_cascade_current_group(&mut self, cascade_current_group: bool) {
        self.cascade_current_group = cascade_current_group;
    }

    /// `getCascadeCurrentGroup()`.
    pub const fn get_cascade_current_group(&self) -> bool {
        self.cascade_current_group
    }

    /// `getReflectionClass()`: the declaration of the class, `None` when
    /// the class is not declared.
    pub fn get_reflection_class(&self) -> Option<ClassInfo> {
        class_info(&self.name)
    }
}

/// `checkConstraint()`: a class takes only class constraints, nested ones
/// included.
fn check_constraint(constraint: &dyn Constraint) -> Result<(), Error> {
    if !constraint.get_targets().contains(Target::Class) {
        return Err(Error::new(
            Class::ConstraintDefinition,
            format!(
                "The constraint \"{}\" cannot be put on classes.",
                php2rs_compatibility_tools::value::value::debug_class_name(constraint.class())
            ),
        ));
    }
    for nested in constraint.nested_constraints() {
        check_constraint(&*nested)?;
    }
    Ok(())
}

/// `canCascade($type)`.
fn can_cascade(ty: Option<&Type>) -> bool {
    match ty {
        None => false,
        Some(Type::Intersection(types)) => types.iter().any(|t| can_cascade(Some(t))),
        Some(Type::Union(types)) => types.iter().all(|t| can_cascade(Some(t))),
        Some(Type::Named(name)) => {
            matches!(name.as_str(), "array" | "null") || class_table::class_exists(name)
        }
    }
}

impl MetadataInterface for ClassMetadata {
    fn get_cascading_strategy(&self) -> CascadingStrategy {
        self.cascading_strategy
    }

    fn get_traversal_strategy(&self) -> TraversalStrategy {
        self.traversal_strategy
    }

    fn get_constraints(&self) -> Vec<ConstraintRef> {
        self.generic.get_constraints()
    }

    fn find_constraints(&self, group: &str) -> Vec<ConstraintRef> {
        self.generic.find_constraints(group)
    }

    fn class_name(&self) -> Option<&str> {
        Some(&self.name)
    }
}

/// A [`ClassMetadata`] that its holders share, as PHP shares the object:
/// what one holder adds, the others see.
#[derive(Debug)]
pub struct SharedClassMetadata {
    /// The class name, which does not change after construction.
    name: String,
    metadata: std::sync::RwLock<ClassMetadata>,
}

impl SharedClassMetadata {
    pub fn new(metadata: ClassMetadata) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            name: metadata.name.clone(),
            metadata: std::sync::RwLock::new(metadata),
        })
    }

    /// Reads the metadata.
    pub fn read(&self) -> std::sync::RwLockReadGuard<'_, ClassMetadata> {
        self.metadata
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Changes the metadata.
    pub fn write(&self) -> std::sync::RwLockWriteGuard<'_, ClassMetadata> {
        self.metadata
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl MetadataInterface for SharedClassMetadata {
    fn get_cascading_strategy(&self) -> CascadingStrategy {
        self.read().get_cascading_strategy()
    }

    fn get_traversal_strategy(&self) -> TraversalStrategy {
        self.read().get_traversal_strategy()
    }

    fn get_constraints(&self) -> Vec<ConstraintRef> {
        self.read().get_constraints()
    }

    fn find_constraints(&self, group: &str) -> Vec<ConstraintRef> {
        self.read().find_constraints(group)
    }

    fn class_name(&self) -> Option<&str> {
        Some(&self.name)
    }
}

/// `$a == $b`, as PHPUnit's `assertEquals()` compares two
/// `ClassMetadata`: every property, arrays with string keys in any order.
impl PartialEq for ClassMetadata {
    fn eq(&self, other: &Self) -> bool {
        let index_eq = |mine: &[(String, MemberId)], theirs: &[(String, MemberId)]| {
            mine.len() == theirs.len()
                && mine.iter().all(|(name, id)| {
                    index_get(theirs, name)
                        .is_some_and(|their| *self.member(*id) == *other.member(their))
                })
        };
        self.generic == other.generic
            && self.name == other.name
            && self.default_group == other.default_group
            && self.members.len() == other.members.len()
            && self.members.iter().all(|(property, ids)| {
                other
                    .members
                    .iter()
                    .find(|(p, _)| p == property)
                    .is_some_and(|(_, theirs)| {
                        ids.len() == theirs.len()
                            && ids
                                .iter()
                                .zip(theirs)
                                .all(|(a, b)| *self.member(*a) == *other.member(*b))
                    })
            })
            && index_eq(&self.properties, &other.properties)
            && index_eq(&self.getters, &other.getters)
            && self.group_sequence == other.group_sequence
            && self.group_sequence_provider == other.group_sequence_provider
            && self.group_provider == other.group_provider
            && self.cascade_current_group == other.cascade_current_group
            && self.cascading_strategy == other.cascading_strategy
            && self.traversal_strategy == other.traversal_strategy
    }
}

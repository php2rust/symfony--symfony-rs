//! Port of Symfony\Component\Validator\Mapping\GenericMetadata.php: the
//! constraints of an element, by group, and its cascading, traversal and
//! auto-mapping strategies.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/GenericMetadata.php Mapping/AutoMappingStrategy.php

use std::sync::Arc;

use crate::constraint::ConstraintRef;
use crate::constraints::auto_mapping::{DisableAutoMapping, EnableAutoMapping};
use crate::constraints::cascade::Cascade;
use crate::constraints::traverse::Traverse;
use crate::constraints::valid::Valid;
use crate::exception::{Class, Error};
use crate::mapping::{CascadingStrategy, MetadataInterface, TraversalStrategy};

/// `AutoMappingStrategy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoMappingStrategy {
    /// `NONE` (0): the class decides.
    #[default]
    None = 0,
    /// `ENABLED` (1).
    Enabled = 1,
    /// `DISABLED` (2).
    Disabled = 2,
}

/// `GenericMetadata`.
#[derive(Debug, Clone)]
pub struct GenericMetadata {
    pub(crate) constraints: Vec<ConstraintRef>,
    pub(crate) constraints_by_group: Vec<(String, Vec<ConstraintRef>)>,
    pub(crate) cascading_strategy: CascadingStrategy,
    pub(crate) traversal_strategy: TraversalStrategy,
    pub(crate) auto_mapping_strategy: AutoMappingStrategy,
    /// The groups that trigger the cascade, when it is not triggered
    /// unconditionally.
    pub(crate) cascade_groups: Option<Vec<String>>,
}

impl Default for GenericMetadata {
    fn default() -> Self {
        Self {
            constraints: Vec::new(),
            constraints_by_group: Vec::new(),
            cascading_strategy: CascadingStrategy::None,
            traversal_strategy: TraversalStrategy::NONE,
            auto_mapping_strategy: AutoMappingStrategy::None,
            cascade_groups: None,
        }
    }
}

impl GenericMetadata {
    pub fn new() -> Self {
        Self::default()
    }

    /// `addConstraint($constraint)`.
    pub fn add_constraint(&mut self, constraint: ConstraintRef) -> Result<(), Error> {
        if constraint.downcast_ref::<Traverse>().is_some()
            || constraint.downcast_ref::<Cascade>().is_some()
        {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The constraint \"{}\" can only be put on classes. Please use \"Symfony\\Component\\Validator\\Constraints\\Valid\" instead.",
                    constraint.class()
                ),
            ));
        }
        if let Some(valid) = constraint.downcast_ref::<Valid>()
            && (valid.groups().is_none() || !valid.restrict_groups)
        {
            self.cascading_strategy = CascadingStrategy::Cascade;
            self.traversal_strategy = if valid.traverse {
                TraversalStrategy::IMPLICIT
            } else {
                TraversalStrategy::NONE
            };
            self.cascade_groups = valid.groups();
            // The constraint is not added
            return Ok(());
        }
        let enable = constraint.downcast_ref::<EnableAutoMapping>().is_some();
        if enable || constraint.downcast_ref::<DisableAutoMapping>().is_some() {
            self.auto_mapping_strategy = if enable {
                AutoMappingStrategy::Enabled
            } else {
                AutoMappingStrategy::Disabled
            };
            return Ok(());
        }
        for group in constraint.groups() {
            let index = if let Some(index) = self
                .constraints_by_group
                .iter()
                .position(|(g, _)| *g == group)
            {
                index
            } else {
                self.constraints_by_group.push((group, Vec::new()));
                self.constraints_by_group.len() - 1
            };
            let list = &mut self.constraints_by_group[index].1;
            if !list.iter().any(|c| Arc::ptr_eq(c, &constraint)) {
                list.push(constraint.clone());
            }
        }
        if !self.constraints.iter().any(|c| Arc::ptr_eq(c, &constraint)) {
            self.constraints.push(constraint);
        }
        Ok(())
    }

    /// `addConstraints($constraints)`.
    pub fn add_constraints(&mut self, constraints: Vec<ConstraintRef>) -> Result<(), Error> {
        for constraint in constraints {
            self.add_constraint(constraint)?;
        }
        Ok(())
    }

    /// Puts `new` where `old` is (the same object), as setting a
    /// property of the constraint object does in PHP.
    pub fn replace_constraint(&mut self, old: &ConstraintRef, new: &ConstraintRef) {
        let lists = std::iter::once(&mut self.constraints).chain(
            self.constraints_by_group
                .iter_mut()
                .map(|(_, constraints)| constraints),
        );
        for list in lists {
            for constraint in list.iter_mut() {
                if Arc::ptr_eq(constraint, old) {
                    *constraint = new.clone();
                }
            }
        }
    }

    /// `hasConstraints()`.
    pub const fn has_constraints(&self) -> bool {
        !self.constraints.is_empty()
    }

    /// `getAutoMappingStrategy()`.
    pub const fn get_auto_mapping_strategy(&self) -> AutoMappingStrategy {
        self.auto_mapping_strategy
    }

    /// `__clone()`: the constraints are cloned and added again.
    #[must_use]
    pub fn deep_clone(&self) -> Self {
        let mut clone = Self {
            constraints: Vec::new(),
            constraints_by_group: Vec::new(),
            ..self.clone()
        };
        for constraint in &self.constraints {
            // Cloning a constraint keeps its class and properties; the
            // groups are copied by value.
            let copy = clone_constraint(constraint);
            // A constraint that was accepted before is accepted again.
            clone.add_constraint(copy).ok();
        }
        clone
    }
}

/// `clone $constraint`: a constraint shares nothing that changes after it
/// is built except its groups, which [`ConstraintBase`](crate::ConstraintBase)
/// copies; a shallow copy behind a new reference is PHP's clone.
pub fn clone_constraint(constraint: &ConstraintRef) -> ConstraintRef {
    constraint.clone_constraint()
}

impl MetadataInterface for GenericMetadata {
    fn get_cascading_strategy(&self) -> CascadingStrategy {
        self.cascading_strategy
    }

    fn get_traversal_strategy(&self) -> TraversalStrategy {
        self.traversal_strategy
    }

    fn get_cascade_groups(&self) -> Option<&[String]> {
        self.cascade_groups.as_deref()
    }

    fn get_constraints(&self) -> Vec<ConstraintRef> {
        self.constraints.clone()
    }

    fn find_constraints(&self, group: &str) -> Vec<ConstraintRef> {
        self.constraints_by_group
            .iter()
            .find(|(g, _)| g == group)
            .map_or_else(Vec::new, |(_, list)| list.clone())
    }
}

/// `$a == $b`: the same constraints in the same order, the same
/// constraints for each group (in any group order, as PHP compares
/// arrays with string keys), and the same strategies.
impl PartialEq for GenericMetadata {
    fn eq(&self, other: &Self) -> bool {
        crate::constraint::constraints_eq(&self.constraints, &other.constraints)
            && self.constraints_by_group.len() == other.constraints_by_group.len()
            && self.constraints_by_group.iter().all(|(group, list)| {
                other
                    .constraints_by_group
                    .iter()
                    .find(|(g, _)| g == group)
                    .is_some_and(|(_, theirs)| crate::constraint::constraints_eq(list, theirs))
            })
            && self.cascading_strategy == other.cascading_strategy
            && self.traversal_strategy == other.traversal_strategy
            && self.auto_mapping_strategy == other.auto_mapping_strategy
            && self.cascade_groups == other.cascade_groups
    }
}

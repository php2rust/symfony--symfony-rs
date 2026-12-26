//! Port of Symfony\Component\Validator\Mapping: the metadata that says
//! which constraints apply to a class, its properties and getters.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/MetadataInterface.php Mapping/CascadingStrategy.php Mapping/TraversalStrategy.php

pub mod class_metadata;
pub mod factory;
pub mod generic_metadata;
pub mod loader;
pub mod member_metadata;
pub mod serialization;

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::constraint::ConstraintRef;

/// Shared metadata.
pub type MetadataRef = Arc<dyn MetadataInterface>;

/// `CascadingStrategy`: whether the validator cascades into a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CascadingStrategy {
    /// `NONE` (1).
    None = 1,
    /// `CASCADE` (2).
    Cascade = 2,
}

/// `TraversalStrategy`: bit flags (`IMPLICIT`, `NONE`, `TRAVERSE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TraversalStrategy(pub u8);

impl TraversalStrategy {
    pub const IMPLICIT: Self = Self(1);
    pub const NONE: Self = Self(2);
    pub const TRAVERSE: Self = Self(4);

    /// `$strategy & $flags`, as a test.
    pub const fn has(self, flags: Self) -> bool {
        self.0 & flags.0 != 0
    }
}

/// `MetadataInterface`.
pub trait MetadataInterface: Any + Send + Sync + fmt::Debug {
    /// `getCascadingStrategy()`.
    fn get_cascading_strategy(&self) -> CascadingStrategy;

    /// `getTraversalStrategy()`.
    fn get_traversal_strategy(&self) -> TraversalStrategy;

    /// `getConstraints()`.
    fn get_constraints(&self) -> Vec<ConstraintRef>;

    /// `findConstraints($group)`.
    fn find_constraints(&self, group: &str) -> Vec<ConstraintRef>;

    /// `getCascadeGroups()` of a `GenericMetadata`: the groups that
    /// trigger the cascade, `None` when it is triggered unconditionally.
    fn get_cascade_groups(&self) -> Option<&[String]> {
        None
    }

    /// `getClassName()` of a `MemberMetadata` or a
    /// `ClassMetadataInterface`, `None` for other metadata.
    fn class_name(&self) -> Option<&str> {
        None
    }

    /// `getPropertyName()` of a `PropertyMetadataInterface`, `None` for
    /// other metadata.
    fn property_name(&self) -> Option<&str> {
        None
    }
}

impl dyn MetadataInterface {
    /// `$metadata instanceof T`.
    pub fn downcast_ref<T: MetadataInterface>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref()
    }
}

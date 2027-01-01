//! Port of Symfony\Component\Validator\Constraint.php: what every
//! constraint has (groups, payload, targets, the name of its validator).
//!
//! A constraint is a Rust struct that implements [`Constraint`] and, so
//! that it can travel in PHP values (options, payloads, violations), the
//! [`PhpObject`] trait. Constraints are shared ([`ConstraintRef`]): the
//! same object sits in metadata, in a composite constraint and in the
//! violations it causes, as in PHP. Only the groups change after a
//! constraint is built (`addImplicitGroupName()`), so they sit behind a
//! lock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraint.php

use std::any::Any;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::constraints::abstract_comparison::ComparisonRef;
use crate::exception::{Class, Error};

/// `Constraint::class`.
pub const CLASS: &str = "Symfony\\Component\\Validator\\Constraint";

/// A shared constraint.
pub type ConstraintRef = Arc<dyn Constraint>;

/// `Constraint::DEFAULT_GROUP`.
pub const DEFAULT_GROUP: &str = "Default";

/// Where a constraint can be put (`CLASS_CONSTRAINT`,
/// `PROPERTY_CONSTRAINT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Class,
    Property,
}

impl Target {
    /// The constant's value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Property => "property",
        }
    }
}

/// `getTargets()`: one target (a string in PHP) or a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Targets {
    One(Target),
    List(Vec<Target>),
}

impl Targets {
    /// Whether `target` is among them.
    pub fn contains(&self, target: Target) -> bool {
        match self {
            Self::One(one) => *one == target,
            Self::List(list) => list.contains(&target),
        }
    }
}

/// The properties of `Constraint` itself: the groups and the payload.
///
/// `groups` starts unset: reading it then sets it to `['Default']`, as
/// upstream's lazy `__get()` does.
#[derive(Debug, Default)]
pub struct ConstraintBase {
    groups: RwLock<Option<Vec<String>>>,
    pub payload: Value,
}

impl ConstraintBase {
    /// `parent::__construct(null, $groups, $payload)`.
    pub fn new(groups: Option<Vec<String>>, payload: Value) -> Self {
        Self {
            groups: RwLock::new(groups),
            payload,
        }
    }

    /// `$constraint->groups`: the groups, set to `['Default']` on first
    /// read when unset.
    pub fn groups(&self) -> Vec<String> {
        let mut groups = self.groups.write().unwrap_or_else(PoisonError::into_inner);
        groups
            .get_or_insert_with(|| vec![DEFAULT_GROUP.to_owned()])
            .clone()
    }

    /// The groups if they were set (`isset(((array) $this)['groups'])`).
    pub fn explicit_groups(&self) -> Option<Vec<String>> {
        self.groups
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `$constraint->groups = $groups`.
    pub fn set_groups(&self, groups: Vec<String>) {
        *self.groups.write().unwrap_or_else(PoisonError::into_inner) = Some(groups);
    }

    /// `unset($constraint->groups)`: the next read gives `['Default']`.
    pub fn unset_groups(&self) {
        *self.groups.write().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// `addImplicitGroupName()`: adds `group` when the constraint is in the
    /// Default group.
    pub fn add_implicit_group_name(&self, group: &str) {
        let mut groups = self.groups.write().unwrap_or_else(PoisonError::into_inner);
        let groups = groups.get_or_insert_with(|| vec![DEFAULT_GROUP.to_owned()]);
        if groups.iter().any(|g| g == DEFAULT_GROUP) && !groups.iter().any(|g| g == group) {
            groups.push(group.to_owned());
        }
    }

    /// The public properties of `Constraint` (`payload`, `groups`), in
    /// declaration order, for `(array)` and `get_object_vars()`.
    pub fn properties(&self, properties: &mut PhpArray) {
        properties.insert("payload", self.payload.clone());
        if let Some(groups) = self.explicit_groups() {
            properties.insert(
                "groups",
                Value::Array(PhpArray::list(groups.into_iter().map(Value::from))),
            );
        }
    }
}

impl Clone for ConstraintBase {
    fn clone(&self) -> Self {
        Self::new(self.explicit_groups(), self.payload.clone())
    }
}

/// Constraints are equal (`==`) when their groups, as PHP's lazy
/// initialisation left them, and their payloads are.
impl PartialEq for ConstraintBase {
    fn eq(&self, other: &Self) -> bool {
        self.explicit_groups() == other.explicit_groups() && self.payload == other.payload
    }
}

/// `Constraint`: a constraint definition.
pub trait Constraint: PhpObject {
    /// The `Constraint` properties of this constraint.
    fn base(&self) -> &ConstraintBase;

    /// `validatedBy()`: the class of the validator, by default the
    /// constraint's class with `Validator` appended.
    fn validated_by(&self) -> String {
        format!("{}Validator", self.class())
    }

    /// `getTargets()`.
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Property)
    }

    /// `ERROR_NAMES`: each error code and the name of its constant.
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    /// `addImplicitGroupName()`. A composite constraint also adds the
    /// group to its nested constraints.
    fn add_implicit_group_name(&self, group: &str) {
        self.base().add_implicit_group_name(group);
    }

    /// The nested constraints of a composite constraint
    /// (`Composite::getNestedConstraints()`), none for others.
    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        Vec::new()
    }

    /// Whether this is a `Composite` (its validation is cached per group).
    fn is_composite(&self) -> bool {
        false
    }

    /// The `AbstractComparison` properties of a comparison constraint
    /// (`$constraint instanceof AbstractComparison`), none for others.
    fn abstract_comparison(&self) -> Option<ComparisonRef<'_>> {
        None
    }

    /// `==` with another constraint: same class and same properties.
    fn constraint_eq(&self, other: &dyn Constraint) -> bool;

    /// `clone $constraint`: a new object with the same properties (nested
    /// constraints stay shared, as PHP's shallow clone keeps them).
    fn clone_constraint(&self) -> ConstraintRef;
}

impl dyn Constraint {
    /// `$constraint->groups`.
    ///
    /// A `Valid` whose groups were never set answers `null` in PHP, here
    /// an empty list, and stays without groups.
    pub fn groups(&self) -> Vec<String> {
        if self
            .downcast_ref::<crate::constraints::valid::Valid>()
            .is_some()
        {
            return self.base().explicit_groups().unwrap_or_default();
        }
        self.base().groups()
    }

    /// `$constraint->payload`.
    pub fn payload(&self) -> &Value {
        &self.base().payload
    }

    /// `getErrorName($errorCode)`.
    pub fn get_error_name(&self, error_code: &str) -> Result<&'static str, Error> {
        get_error_name(self.class(), self.error_names(), error_code)
    }

    /// `$constraint instanceof T`.
    pub fn downcast_ref<T: Constraint>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref()
    }

    /// `$constraint instanceof $class` for a class this port knows by
    /// name.
    pub fn is_a(&self, class: &str) -> bool {
        self.class().eq_ignore_ascii_case(class) || self.instance_of(class)
    }
}

impl PartialEq for dyn Constraint {
    fn eq(&self, other: &Self) -> bool {
        self.constraint_eq(other)
    }
}

/// `Constraint::getErrorName()` for the class `class` with the error
/// names `names`.
pub fn get_error_name(
    class: &str,
    names: &[(&str, &'static str)],
    error_code: &str,
) -> Result<&'static str, Error> {
    names
        .iter()
        .find(|(code, _)| *code == error_code)
        .map(|(_, name)| *name)
        .ok_or_else(|| {
            Error::new(
                Class::InvalidArgument,
                format!(
                    "The error code \"{error_code}\" does not exist for constraint of type \"{class}\"."
                ),
            )
        })
}

/// `$constraint == $other` for two lists of constraints.
pub fn constraints_eq(a: &[ConstraintRef], b: &[ConstraintRef]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.constraint_eq(&**b))
}

/// Implements [`PhpObject`] and [`Constraint::constraint_eq`] for a
/// constraint struct with a `CLASS` constant, a `base` field and a
/// `php_properties()` method; the [`Constraint`] items are given in the
/// braces. `extends [...]` names the parent classes between the
/// constraint and `Constraint` (such as `Composite`).
#[macro_export]
macro_rules! constraint {
    ($type:ty { $($items:tt)* }) => {
        $crate::constraint!($type, extends [] { $($items)* });
    };
    ($type:ty, extends [$($parent:expr),* $(,)?] { $($items:tt)* }) => {
        impl ::php2rs_compatibility_tools::value::PhpObject for $type {
            fn class(&self) -> &str {
                Self::CLASS
            }

            fn properties(&self) -> ::php2rs_compatibility_tools::value::PhpArray {
                self.php_properties()
            }

            fn instance_of(&self, class: &str) -> bool {
                let class = class.trim_start_matches('\\');
                $crate::constraint::is_constraint_class(class)
                    || [$($parent),*]
                        .iter()
                        .any(|parent: &&str| parent.eq_ignore_ascii_case(class))
            }
        }

        impl $crate::constraint::Constraint for $type {
            fn base(&self) -> &$crate::constraint::ConstraintBase {
                &self.base
            }

            fn constraint_eq(&self, other: &dyn $crate::constraint::Constraint) -> bool {
                other.downcast_ref::<Self>().is_some_and(|other| self == other)
            }

            fn clone_constraint(&self) -> $crate::constraint::ConstraintRef {
                ::std::sync::Arc::new(::std::clone::Clone::clone(self))
            }

            $($items)*
        }
    };
}

/// Whether `class` names `Constraint` itself.
pub fn is_constraint_class(class: &str) -> bool {
    class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
}

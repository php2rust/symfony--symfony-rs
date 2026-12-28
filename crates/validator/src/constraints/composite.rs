//! Port of Symfony\Component\Validator\Constraints\Composite.php: what a
//! constraint that holds other constraints does in its constructor (each
//! nested value must be a constraint, and `Valid` can be nested only in
//! `Sequentially`; the groups of the parent and its nested constraints are
//! merged or checked) and in `addImplicitGroupName()`.
//!
//! A composite constraint is a Rust struct with one `Vec<ConstraintRef>`
//! per composite option; its constructor calls [`init`] with the values it
//! was given.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Composite.php

use php2rs_compatibility_tools::value::Value;

use crate::ConstraintRef;
use crate::constraint::ConstraintBase;
use crate::constraints::sequentially::Sequentially;
use crate::constraints::valid::Valid;
use crate::exception::{Class, Error};

/// `Composite`'s class name.
pub const CLASS: &str = "Symfony\\Component\\Validator\\Constraints\\Composite";

/// A value given for a composite option: a constraint, or any other PHP
/// value (which the constructor refuses).
#[derive(Debug, Clone)]
pub enum Nested {
    Constraint(ConstraintRef),
    Value(Value),
}

impl From<ConstraintRef> for Nested {
    fn from(constraint: ConstraintRef) -> Self {
        Self::Constraint(constraint)
    }
}

impl From<Value> for Nested {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

/// The constraints of one option, as given (`array|Constraint`).
pub fn list(constraints: impl IntoIterator<Item = ConstraintRef>) -> Vec<Nested> {
    constraints.into_iter().map(Nested::Constraint).collect()
}

/// `$constraint` for a value that is not a constraint, as
/// `Composite::__construct()` prints it: the debug type of an object, the
/// string form of anything else.
fn printed(value: &Value) -> String {
    match value {
        Value::Object(_) => value.debug_type(),
        Value::Array(_) => "Array".to_owned(),
        other => other
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
    }
}

/// `Composite::__construct()` after the options are set: checks each
/// option's values (`options`, in `getCompositeOption()` order) and merges
/// or checks the groups. `class` is the composite's class. Returns each
/// option's constraints.
pub fn init(
    base: &ConstraintBase,
    class: &str,
    options: Vec<Vec<Nested>>,
) -> Result<Vec<Vec<ConstraintRef>>, Error> {
    let mut result = Vec::with_capacity(options.len());
    for option in options {
        let mut nested_constraints = Vec::with_capacity(option.len());
        for item in option {
            let constraint = match item {
                Nested::Constraint(constraint) => constraint,
                Nested::Value(value) => {
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "The value \"{}\" is not an instance of Constraint in constraint \"{class}\".",
                            printed(&value)
                        ),
                    ));
                }
            };
            if let Some(valid) = constraint.downcast_ref::<Valid>() {
                if class != Sequentially::CLASS {
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "The constraint Valid cannot be nested inside constraint \"{class}\". You can only declare the Valid constraint directly on a field or method or within the Sequentially constraint."
                        ),
                    ));
                }
                if valid.groups().is_some() {
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "The constraint Valid cannot define groups when nested inside constraint \"{class}\". Set the groups on the Sequentially constraint instead."
                        ),
                    ));
                }
            }
            nested_constraints.push(constraint);
        }

        match base.explicit_groups() {
            None => {
                let mut merged_groups: Vec<String> = Vec::new();
                for constraint in &nested_constraints {
                    if is_implicitly_grouped_valid(constraint) {
                        continue;
                    }
                    for group in constraint.groups() {
                        if !merged_groups.contains(&group) {
                            merged_groups.push(group);
                        }
                    }
                }

                // prevent empty composite constraint to have empty groups
                if merged_groups.is_empty() {
                    merged_groups.push(crate::constraint::DEFAULT_GROUP.to_owned());
                }
                base.set_groups(merged_groups);
            }
            Some(groups) => {
                for constraint in &nested_constraints {
                    if is_implicitly_grouped_valid(constraint) {
                        continue;
                    }
                    match constraint.base().explicit_groups() {
                        Some(nested_groups) => {
                            let excess_groups: Vec<&String> = nested_groups
                                .iter()
                                .filter(|group| !groups.contains(group))
                                .collect();
                            if !excess_groups.is_empty() {
                                return Err(Error::new(
                                    Class::ConstraintDefinition,
                                    format!(
                                        "The group(s) \"{}\" passed to the constraint \"{}\" should also be passed to its containing constraint \"{class}\".",
                                        excess_groups
                                            .iter()
                                            .map(|g| g.as_str())
                                            .collect::<Vec<_>>()
                                            .join("\", \""),
                                        constraint.class()
                                    ),
                                ));
                            }
                        }
                        None => constraint.base().set_groups(groups.clone()),
                    }
                }
            }
        }
        result.push(nested_constraints);
    }
    Ok(result)
}

/// `isImplicitlyGroupedValid()`: a `Valid` without groups forwards the
/// effective cascaded groups, so it does not inherit the composite's groups.
pub(crate) fn is_implicitly_grouped_valid(constraint: &ConstraintRef) -> bool {
    constraint
        .downcast_ref::<Valid>()
        .is_some_and(|valid| valid.groups().is_none())
}

/// `Composite::addImplicitGroupName()`.
pub fn add_implicit_group_name(base: &ConstraintBase, nested: &[ConstraintRef], group: &str) {
    base.add_implicit_group_name(group);
    for constraint in nested {
        constraint.add_implicit_group_name(group);
    }
}

/// A list of constraints as the PHP array a composite option holds.
pub fn to_value(constraints: &[ConstraintRef]) -> Value {
    Value::Array(php2rs_compatibility_tools::value::PhpArray::list(
        constraints.iter().map(|constraint| {
            let object: php2rs_compatibility_tools::value::Object = constraint.clone();
            Value::Object(object)
        }),
    ))
}

/// `'['.$key.']'`'s key: an array key as a string.
pub fn key_string(key: &Value) -> String {
    key.to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

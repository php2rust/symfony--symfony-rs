//! Port of CompositeTest.php (with its `ConcreteComposite`).
//!
//! Upstream: symfony/validator Tests/Constraints/CompositeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint::{Constraint, ConstraintBase, constraints_eq};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::composite::{self, Nested};
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::{Class, Error};

use crate::common::{TestResult, shared};

/// `ConcreteComposite`: two composite options, `constraints` and
/// `otherNested`.
#[derive(Debug, Clone)]
pub struct ConcreteComposite {
    pub base: ConstraintBase,
    pub constraints: Vec<ConstraintRef>,
    pub other_nested: Vec<ConstraintRef>,
}

impl PartialEq for ConcreteComposite {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base
            && constraints_eq(&self.constraints, &other.constraints)
            && constraints_eq(&self.other_nested, &other.other_nested)
    }
}

impl ConcreteComposite {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Constraints\\ConcreteComposite";

    pub fn new(
        constraints: Vec<Nested>,
        other_nested: Vec<Nested>,
        groups: Option<Vec<String>>,
    ) -> Result<Self, Error> {
        let base = ConstraintBase::new(groups, Value::Null);
        let mut options =
            composite::init(&base, Self::CLASS, vec![constraints, other_nested])?.into_iter();
        Ok(Self {
            base,
            constraints: options.next().unwrap_or_default(),
            other_nested: options.next().unwrap_or_default(),
        })
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("constraints", composite::to_value(&self.constraints));
        properties.insert("otherNested", composite::to_value(&self.other_nested));
        properties
    }
}

php2rs_rustfony_validator::constraint!(ConcreteComposite, extends [composite::CLASS] {
    fn add_implicit_group_name(&self, group: &str) {
        let mut nested = self.constraints.clone();
        nested.extend(self.other_nested.iter().cloned());
        composite::add_implicit_group_name(&self.base, &nested, group);
    }

    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        let mut nested = self.constraints.clone();
        nested.extend(self.other_nested.iter().cloned());
        nested
    }

    fn is_composite(&self) -> bool {
        true
    }
});

#[expect(
    clippy::unnecessary_wraps,
    reason = "the `$groups` argument is nullable"
)]
fn groups(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|g| (*g).to_owned()).collect())
}

fn in_groups(names: &[&str]) -> Common {
    Common {
        groups: groups(names),
        ..Common::default()
    }
}

fn not_null(names: &[&str]) -> Nested {
    let common = if names.is_empty() {
        Common::default()
    } else {
        in_groups(names)
    };
    Nested::Constraint(shared(NotNull::new(None, common)))
}

fn not_blank(names: &[&str]) -> Nested {
    let common = if names.is_empty() {
        Common::default()
    } else {
        in_groups(names)
    };
    Nested::Constraint(shared(NotBlank::new(NotBlankOptions {
        common,
        ..NotBlankOptions::default()
    })))
}

fn length_10(names: &[&str]) -> Result<Nested, Error> {
    let common = if names.is_empty() {
        Common::default()
    } else {
        in_groups(names)
    };
    Ok(Nested::Constraint(shared(Length::new(LengthOptions {
        exactly: Some(10),
        common,
        ..LengthOptions::default()
    })?)))
}

fn group_list(constraint: &dyn Constraint) -> Vec<String> {
    constraint.groups()
}

fn assert_definition_error(result: &Result<ConcreteComposite, Error>) {
    assert!(matches!(
        result,
        Err(Error {
            class: Class::ConstraintDefinition,
            ..
        })
    ));
}

#[test]
fn testConstraintHasDefaultGroup() -> TestResult {
    let constraint = ConcreteComposite::new(
        vec![not_null(&[]), not_blank(&[])],
        vec![length_10(&[])?],
        None,
    )?;

    assert_eq!(constraint.base.groups(), ["Default"]);
    assert_eq!(group_list(&*constraint.constraints[0]), ["Default"]);
    assert_eq!(group_list(&*constraint.constraints[1]), ["Default"]);
    assert_eq!(group_list(&*constraint.other_nested[0]), ["Default"]);
    Ok(())
}

#[test]
fn testNestedCompositeConstraintHasDefaultGroup() -> TestResult {
    let constraint = ConcreteComposite::new(
        vec![
            Nested::Constraint(shared(ConcreteComposite::new(
                Vec::new(),
                Vec::new(),
                None,
            )?)),
            Nested::Constraint(shared(ConcreteComposite::new(
                Vec::new(),
                Vec::new(),
                None,
            )?)),
        ],
        Vec::new(),
        None,
    )?;

    assert_eq!(constraint.base.groups(), ["Default"]);
    assert_eq!(group_list(&*constraint.constraints[0]), ["Default"]);
    assert_eq!(group_list(&*constraint.constraints[1]), ["Default"]);
    Ok(())
}

#[test]
fn testMergeNestedGroupsIfNoExplicitParentGroup() -> TestResult {
    let constraint = ConcreteComposite::new(
        vec![not_null(&["Default"]), not_blank(&["Default", "Strict"])],
        vec![length_10(&["Default", "Strict"])?],
        None,
    )?;

    assert_eq!(constraint.base.groups(), ["Default", "Strict"]);
    assert_eq!(group_list(&*constraint.constraints[0]), ["Default"]);
    assert_eq!(
        group_list(&*constraint.constraints[1]),
        ["Default", "Strict"]
    );
    assert_eq!(
        group_list(&*constraint.other_nested[0]),
        ["Default", "Strict"]
    );
    Ok(())
}

#[test]
fn testSetImplicitNestedGroupsIfExplicitParentGroup() -> TestResult {
    let constraint = ConcreteComposite::new(
        vec![not_null(&[]), not_blank(&[])],
        vec![length_10(&[])?],
        groups(&["Default", "Strict"]),
    )?;

    assert_eq!(constraint.base.groups(), ["Default", "Strict"]);
    assert_eq!(
        group_list(&*constraint.constraints[0]),
        ["Default", "Strict"]
    );
    assert_eq!(
        group_list(&*constraint.constraints[1]),
        ["Default", "Strict"]
    );
    assert_eq!(
        group_list(&*constraint.other_nested[0]),
        ["Default", "Strict"]
    );
    Ok(())
}

#[test]
fn testExplicitNestedGroupsMustBeSubsetOfExplicitParentGroups() -> TestResult {
    let constraint = ConcreteComposite::new(
        vec![not_null(&["Default"]), not_blank(&["Strict"])],
        vec![length_10(&["Strict"])?],
        groups(&["Default", "Strict"]),
    )?;

    assert_eq!(constraint.base.groups(), ["Default", "Strict"]);
    assert_eq!(group_list(&*constraint.constraints[0]), ["Default"]);
    assert_eq!(group_list(&*constraint.constraints[1]), ["Strict"]);
    assert_eq!(group_list(&*constraint.other_nested[0]), ["Strict"]);
    Ok(())
}

#[test]
fn testFailIfExplicitNestedGroupsNotSubsetOfExplicitParentGroups() {
    assert_definition_error(&ConcreteComposite::new(
        vec![not_null(&["Default", "Foobar"])],
        Vec::new(),
        groups(&["Default", "Strict"]),
    ));
}

#[test]
fn testFailIfExplicitNestedGroupsNotSubsetOfExplicitParentGroupsInOtherNested() {
    assert_definition_error(&ConcreteComposite::new(
        vec![not_null(&["Default"])],
        vec![not_null(&["Default", "Foobar"])],
        groups(&["Default", "Strict"]),
    ));
}

#[test]
fn testImplicitGroupNamesAreForwarded() -> TestResult {
    let constraint = ConcreteComposite::new(
        vec![not_null(&["Default"]), not_blank(&["Strict"])],
        vec![length_10(&["Default"])?],
        None,
    )?;

    constraint.add_implicit_group_name("ImplicitGroup");

    assert_eq!(
        constraint.base.groups(),
        ["Default", "Strict", "ImplicitGroup"]
    );
    assert_eq!(
        group_list(&*constraint.constraints[0]),
        ["Default", "ImplicitGroup"]
    );
    assert_eq!(group_list(&*constraint.constraints[1]), ["Strict"]);
    assert_eq!(
        group_list(&*constraint.other_nested[0]),
        ["Default", "ImplicitGroup"]
    );
    Ok(())
}

#[test]
fn testSingleConstraintsAccepted() -> TestResult {
    let nested_constraint: ConstraintRef = shared(NotNull::default_constraint());
    let other_nested_constraint: ConstraintRef = shared(Length::new(LengthOptions {
        exactly: Some(10),
        ..LengthOptions::default()
    })?);
    let constraint = ConcreteComposite::new(
        vec![Nested::Constraint(nested_constraint.clone())],
        vec![Nested::Constraint(other_nested_constraint.clone())],
        None,
    )?;

    assert!(constraints_eq(
        &constraint.constraints,
        &[nested_constraint]
    ));
    assert!(constraints_eq(
        &constraint.other_nested,
        &[other_nested_constraint]
    ));
    Ok(())
}

#[test]
fn testFailIfNoConstraint() {
    assert_definition_error(&ConcreteComposite::new(
        vec![
            not_null(&["Default"]),
            Nested::Value(Value::from("NotBlank")),
        ],
        Vec::new(),
        None,
    ));
}

#[test]
fn testFailIfNoConstraintInAnotherNested() {
    assert_definition_error(&ConcreteComposite::new(
        vec![not_null(&[])],
        vec![
            not_null(&["Default"]),
            Nested::Value(Value::from("NotBlank")),
        ],
        None,
    ));
}

fn array_object() -> Nested {
    Nested::Value(Value::new_object(
        php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
    ))
}

#[test]
fn testFailIfNoConstraintObject() {
    assert_definition_error(&ConcreteComposite::new(
        vec![not_null(&["Default"]), array_object()],
        Vec::new(),
        None,
    ));
}

#[test]
fn testFailIfNoConstraintObjectInAnotherNested() {
    assert_definition_error(&ConcreteComposite::new(
        vec![not_null(&[])],
        vec![not_null(&["Default"]), array_object()],
        None,
    ));
}

#[test]
fn testValidCantBeNested() {
    assert_definition_error(&ConcreteComposite::new(
        vec![Nested::Constraint(shared(Valid::default()))],
        Vec::new(),
        None,
    ));
}

#[test]
fn testValidCantBeNestedInAnotherNested() {
    assert_definition_error(&ConcreteComposite::new(
        vec![not_null(&[])],
        vec![Nested::Constraint(shared(Valid::default()))],
        None,
    ));
}

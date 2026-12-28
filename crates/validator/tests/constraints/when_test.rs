//! Port of WhenTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/WhenTest.php

use php2rs_rustfony_validator::constraints::composite::Nested;
use php2rs_rustfony_validator::constraints::when::{When, WhenOptions};
use php2rs_rustfony_validator::exception::{Class, Error};

fn error(result: Result<When, Error>) -> Option<Error> {
    result.err()
}

#[test]
fn testMissingConstraints() {
    let error = error(When::new("true", None, WhenOptions::default()));
    assert!(matches!(
        error.as_ref().map(|error| &error.class),
        Some(Class::MissingOptions(_))
    ));
    assert_eq!(
        error.map(|error| error.message),
        Some(
            "The options \"constraints\" must be set for constraint \"Symfony\\Component\\Validator\\Constraints\\When\"."
                .to_owned()
        )
    );
}

#[test]
fn testNonConstraintsAreRejected() {
    let error = error(When::new(
        "true",
        Some(vec![Nested::Value(
            php2rs_compatibility_tools::value::Value::from("foo"),
        )]),
        WhenOptions::default(),
    ));
    assert!(matches!(
        error.as_ref().map(|error| &error.class),
        Some(Class::ConstraintDefinition)
    ));
    assert!(error.is_some_and(|error| error.message.starts_with(
        "The value \"foo\" is not an instance of Constraint in constraint \"Symfony\\Component\\Validator\\Constraints\\When\""
    )));
}

#[test]
fn testAttributes() -> Result<(), Box<dyn std::error::Error>> {
    use php2rs_rustfony_validator::ConstraintRef;
    use php2rs_rustfony_validator::constraint::constraints_eq;
    use php2rs_rustfony_validator::constraints::Common;
    use php2rs_rustfony_validator::constraints::callback::{Callback, CallbackTarget};
    use php2rs_rustfony_validator::constraints::expression::ExpressionSource;
    use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
    use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
    use php2rs_rustfony_validator::constraints::not_null::NotNull;
    use php2rs_rustfony_validator::constraints::when::WhenExpression;
    use php2rs_rustfony_validator::mapping::MetadataInterface;
    use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
    use php2rs_rustfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};

    use crate::common::{first_constraint, shared};

    let groups = |names: &[&str]| Common {
        groups: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        ..Common::default()
    };
    let default = ["Default", "WhenTestWithAttributes"];
    let expression = |when: &When| match &when.expression {
        WhenExpression::Expression(ExpressionSource::String(text)) => {
            text.to_string_lossy().into_owned()
        }
        _ => String::new(),
    };
    let when = |constraint: &ConstraintRef| {
        constraint
            .downcast_ref::<When>()
            .cloned()
            .ok_or("expected a When constraint")
    };
    let not_null = |names: &[&str]| shared(NotNull::new(None, groups(names)));
    let not_blank = |names: &[&str]| {
        shared(NotBlank::new(NotBlankOptions {
            common: groups(names),
            ..NotBlankOptions::default()
        }))
    };

    crate::class_def::declare_fixtures();
    let loader = AttributeLoader::default();
    let mut metadata = ClassMetadata::new(
        "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\WhenTestWithAttributes",
    );

    assert!(loader.load_class_metadata(&mut metadata)?);

    let class_constraints = metadata.get_constraints();
    let class_constraint = when(&class_constraints[0])?;
    assert_eq!(expression(&class_constraint), "true");
    assert!(constraints_eq(
        &class_constraint.constraints,
        &[shared(Callback::new(
            CallbackTarget::Method("callback".to_owned()),
            groups(&default),
        ))]
    ));
    assert_eq!(class_constraint.otherwise.len(), 0);

    let foo_constraint = when(&first_constraint(&metadata, "foo"))?;
    assert_eq!(expression(&foo_constraint), "true");
    assert!(constraints_eq(
        &foo_constraint.constraints,
        &[not_null(&default), not_blank(&default)]
    ));
    assert_eq!(foo_constraint.otherwise.len(), 0);
    assert_eq!(foo_constraint.base.groups(), default);

    let bar = when(&first_constraint(&metadata, "bar"))?;
    assert_eq!(expression(&bar), "false");
    assert!(constraints_eq(
        &bar.constraints,
        &[not_null(&["foo"]), not_blank(&["foo"])]
    ));
    assert_eq!(bar.otherwise.len(), 0);
    assert_eq!(bar.base.groups(), ["foo"]);

    let qux = when(&first_constraint(&metadata, "qux"))?;
    assert_eq!(expression(&qux), "true");
    assert!(constraints_eq(&qux.constraints, &[not_null(&["foo"])]));
    assert_eq!(qux.otherwise.len(), 0);
    assert_eq!(qux.base.groups(), ["foo"]);

    let baz_getter = when(&first_constraint(&metadata, "baz"))?;
    assert_eq!(expression(&baz_getter), "true");
    assert!(constraints_eq(
        &baz_getter.constraints,
        &[not_null(&default), not_blank(&default)]
    ));
    assert_eq!(baz_getter.otherwise.len(), 0);
    assert_eq!(baz_getter.base.groups(), default);

    let quux_otherwise = when(&first_constraint(&metadata, "quux"))?;
    assert_eq!(expression(&quux_otherwise), "true");
    assert!(constraints_eq(
        &quux_otherwise.constraints,
        &[not_null(&["foo"])]
    ));
    assert!(constraints_eq(
        &quux_otherwise.otherwise,
        &[shared(Length::new(LengthOptions {
            exactly: Some(10),
            common: groups(&["foo"]),
            ..LengthOptions::default()
        })?)]
    ));
    assert_eq!(quux_otherwise.base.groups(), ["foo"]);
    Ok(())
}

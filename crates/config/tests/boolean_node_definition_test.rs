//! BooleanNodeDefinitionTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/config Tests/Definition/Builder/BooleanNodeDefinitionTest.php

use common::{TestResult, expect_exception};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_config::Class;
use php2rs_rustfony_config::definition::builder::BooleanNodeDefinition;

use crate::common;

#[test]
fn testCannotBeEmptyThrowsAnException() {
    let def = BooleanNodeDefinition::new("foo");
    expect_exception(
        def.cannot_be_empty(),
        Class::InvalidDefinition,
        "->cannotBeEmpty() is not applicable to BooleanNodeDefinition.",
    );
}

#[test]
fn testBooleanNodeWithDefaultNull() -> TestResult {
    let def = BooleanNodeDefinition::new("foo");
    def.default_null()?;

    let node = def.get_node(false)?;
    assert!(node.has_default_value());
    assert!(node.get_default_value()?.is_null());

    assert!(node.normalize(Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testBooleanNodeWithDefaultValueAtNull() -> TestResult {
    let def = BooleanNodeDefinition::new("foo");
    def.default_value(Value::Null)?;

    let node = def.get_node(false)?;
    assert!(node.has_default_value());
    assert!(node.get_default_value()?.is_null());

    assert!(node.normalize(Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testSetDeprecated() -> TestResult {
    let def = BooleanNodeDefinition::new("foo");
    def.set_deprecated(
        "vendor/package",
        "1.1",
        "The \"%path%\" node is deprecated.",
    );

    let node = def.get_node(false)?;

    assert!(node.is_deprecated());
    let deprecation = node.get_deprecation(&node.get_name(), &node.get_path())?;
    assert_eq!(deprecation.message, b"The \"foo\" node is deprecated.");
    assert_eq!(deprecation.package, b"vendor/package");
    assert_eq!(deprecation.version, b"1.1");
    assert_eq!(
        node.get_deprecation_message(None)?,
        b"Since vendor/package 1.1: The \"foo\" node is deprecated."
    );
    Ok(())
}

#[test]
fn testTreatNullLikeIsNotOverriddenByTheDefault() -> TestResult {
    let normalize_null = |def: BooleanNodeDefinition| def.get_node(false)?.normalize(Value::Null);
    let def = BooleanNodeDefinition::new("foo");
    assert_eq!(
        normalize_null(def.treat_null_like(false).default_true()?)?,
        Value::Bool(false)
    );
    let def = BooleanNodeDefinition::new("foo");
    assert_eq!(
        normalize_null(def.treat_null_like(false).default_null()?)?,
        Value::Bool(false)
    );
    let def = BooleanNodeDefinition::new("foo");
    assert_eq!(
        normalize_null(def.default_null()?.treat_null_like(false))?,
        Value::Bool(false)
    );
    Ok(())
}

#[test]
fn testNullIsNormalizedToTrueWhenTheDefaultIsChangedFromNull() -> TestResult {
    let def = BooleanNodeDefinition::new("foo");
    let node = def.default_null()?.default_false()?.get_node(false)?;
    assert_eq!(node.normalize(Value::Null)?, Value::Bool(true));
    Ok(())
}

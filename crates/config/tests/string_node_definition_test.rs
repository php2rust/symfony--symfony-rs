//! StringNodeDefinitionTest.php at symfony/config v8.2.2. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/config Tests/Definition/Builder/StringNodeDefinitionTest.php

use common::{TestResult, expect_exception};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_config::definition::builder::StringNodeDefinition;
use php2rs_rustfony_config::{Class, Error};

use crate::common;

fn normalize_null(def: &StringNodeDefinition) -> Result<Value, Error> {
    def.get_node(false)?.normalize(Value::Null)
}

fn foo() -> StringNodeDefinition {
    StringNodeDefinition::new("foo")
}

#[test]
fn testNullIsNormalizedToAnEmptyString() -> TestResult {
    assert_eq!(normalize_null(&foo())?, Value::from(""));
    assert_eq!(
        normalize_null(&foo().default_value(Value::from("bar"))?)?,
        Value::from("")
    );
    Ok(())
}

#[test]
fn testNullIsKeptWhenTheDefaultIsNull() -> TestResult {
    let node = foo().default_null()?.get_node(false)?;

    assert!(node.get_default_value()?.is_null());
    assert!(node.finalize(node.normalize(Value::Null)?)?.is_null());
    Ok(())
}

#[test]
fn testNullIsNormalizedToAnEmptyStringWhenTheDefaultIsChangedFromNull() -> TestResult {
    let def = foo().default_null()?.default_value(Value::from("bar"))?;
    assert_eq!(normalize_null(&def)?, Value::from(""));
    Ok(())
}

#[test]
fn testTreatNullLikeIsNotOverriddenByTheDefault() -> TestResult {
    for def in [
        foo().treat_null_like("baz").default_null()?,
        foo()
            .treat_null_like("baz")
            .default_value(Value::from("bar"))?,
        foo().default_null()?.treat_null_like("baz"),
    ] {
        assert_eq!(normalize_null(&def)?, Value::from("baz"));
    }
    Ok(())
}

#[test]
fn testCannotBeEmptyRejectsNullWhenTheDefaultIsNull() -> TestResult {
    let node = foo().default_null()?.cannot_be_empty()?.get_node(false)?;

    expect_exception(
        node.finalize(node.normalize(Value::Null)?),
        Class::InvalidConfiguration,
        "The path \"foo\" cannot contain an empty value, but got null.",
    );
    Ok(())
}

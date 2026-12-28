//! ContextTest.php at symfony/serializer. `testValidInputs` compares
//! var-dumper dumps of the attribute; here the same properties are
//! compared one by one.
//!
//! Upstream: symfony/serializer Tests/Attribute/ContextTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::attribute::Context;
use php2rs_rustfony_serializer::exception::Class;

fn foo_bar() -> PhpArray {
    let mut array = PhpArray::new();
    array.insert("foo", Value::from("bar"));
    array
}

fn no_groups() -> Value {
    Value::Array(PhpArray::new())
}

#[test]
fn testThrowsOnEmptyContext() {
    let error = Context::new(
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        &no_groups(),
    )
    .unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert_eq!(
        error.message,
        "At least one of the \"context\", \"normalizationContext\", or \"denormalizationContext\" options must be provided as a non-empty array to \"Symfony\\Component\\Serializer\\Attribute\\Context\"."
    );
}

#[test]
fn testInvalidGroupOption() {
    let groups = PhpArray::list([Value::from("fine"), StdClass::object(PhpArray::new())]);
    let error = Context::new(
        foo_bar(),
        PhpArray::new(),
        PhpArray::new(),
        &Value::Array(groups),
    )
    .unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert!(error.message.contains(
        "Parameter \"groups\" given to \"Symfony\\Component\\Serializer\\Attribute\\Context\" must be a string or an array of strings, \"stdClass\" given"
    ));
}

#[test]
fn testAsFirstArg() {
    let context = Context::new(foo_bar(), PhpArray::new(), PhpArray::new(), &no_groups()).unwrap();
    assert_eq!(context.context, foo_bar());
    assert!(context.normalization_context.is_empty());
    assert!(context.denormalization_context.is_empty());
    assert_eq!(context.groups, Vec::<String>::new());
}

#[test]
fn testAsContextArg() {
    let context = Context::new(foo_bar(), PhpArray::new(), PhpArray::new(), &no_groups()).unwrap();
    assert_eq!(context.context, foo_bar());
    assert!(context.normalization_context.is_empty());
    assert!(context.denormalization_context.is_empty());
    assert_eq!(context.groups, Vec::<String>::new());
}

#[test]
fn testValidInputs() {
    let empty = PhpArray::new;
    let cases: [(&str, Context, Context); 5] = [
        (
            "named arguments: with context option",
            Context::new(foo_bar(), empty(), empty(), &no_groups()).unwrap(),
            Context {
                context: foo_bar(),
                normalization_context: empty(),
                denormalization_context: empty(),
                groups: vec![],
            },
        ),
        (
            "named arguments: with normalization context option",
            Context::new(empty(), foo_bar(), empty(), &no_groups()).unwrap(),
            Context {
                context: empty(),
                normalization_context: foo_bar(),
                denormalization_context: empty(),
                groups: vec![],
            },
        ),
        (
            "named arguments: with denormalization context option",
            Context::new(empty(), empty(), foo_bar(), &no_groups()).unwrap(),
            Context {
                context: empty(),
                normalization_context: empty(),
                denormalization_context: foo_bar(),
                groups: vec![],
            },
        ),
        (
            "named arguments: with groups option as string",
            Context::new(foo_bar(), empty(), empty(), &Value::from("a")).unwrap(),
            Context {
                context: foo_bar(),
                normalization_context: empty(),
                denormalization_context: empty(),
                groups: vec!["a".to_owned()],
            },
        ),
        (
            "named arguments: with groups option as array",
            Context::new(
                foo_bar(),
                empty(),
                empty(),
                &Value::Array(PhpArray::list([Value::from("a"), Value::from("b")])),
            )
            .unwrap(),
            Context {
                context: foo_bar(),
                normalization_context: empty(),
                denormalization_context: empty(),
                groups: vec!["a".to_owned(), "b".to_owned()],
            },
        ),
    ];
    for (name, actual, expected) in cases {
        assert_eq!(actual, expected, "{name}");
    }
}

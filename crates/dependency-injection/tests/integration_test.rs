//! Tests/Compiler/IntegrationTest.php: compiler passes working together,
//! on a `ContainerBuilder` compiled with every default pass.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/IntegrationTest.php

use php_value::{PhpArray, Value};
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition, Reference};

/// A builder without resource tracking (`setResourceTracking(false)`).
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container
}

/// `$definition->getArguments()[$i]` as a definition.
fn argument_definition(definition: &Definition, i: i64) -> Option<Definition> {
    definition
        .arguments()
        .get(&i.into())
        .and_then(Definition::from_value)
}

/// This tests that dependencies are correctly processed.
///
/// We're checking that:
///
/// * A is public, B/C are private
/// * A -> C
/// * B -> C
#[test]
fn testProcessRemovesAndInlinesRecursively() {
    let mut container = container();

    let a = container.register("a", Some("\\stdClass")).unwrap();
    a.add_argument(Value::from(Reference::new("c")))
        .set_public(true);

    container
        .register("b", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("c")));

    let c = container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(argument_definition(&a, 0).is_some_and(|argument| argument.ptr_eq(&c)));
    assert!(!container.has_definition("b"));
    assert!(!container.has_definition("c"));
}

#[test]
fn testProcessInlinesReferencesToAliases() {
    let mut container = container();

    let a = container.register("a", Some("\\stdClass")).unwrap();
    a.add_argument(Value::from(Reference::new("b")))
        .set_public(true);

    container.set_alias("b", Alias::new("c", false)).unwrap();

    let c = container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(argument_definition(&a, 0).is_some_and(|argument| argument.ptr_eq(&c)));
    assert!(!container.has_alias("b"));
    assert!(!container.has_definition("c"));
}

#[test]
fn testProcessInlinesWhenThereAreMultipleReferencesButFromTheSameDefinition() {
    let mut container = container();

    container
        .register("a", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("b")))
        .add_method_call(
            "setC",
            PhpArray::list([Value::from(Reference::new("c"))]),
            false,
        )
        .unwrap()
        .set_public(true);

    container
        .register("b", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("c")));

    container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(!container.has_definition("b"));
    assert!(!container.has_definition("c"), "Service C was not inlined.");
}

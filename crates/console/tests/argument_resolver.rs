//! `ArgumentResolverTest`, with upstream's names and assertions.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ArgumentResolverTest.php

#![allow(clippy::expect_used, reason = "a panic is a test failure")]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::argument_resolver::argument_resolver::{
    ArgumentResolver, ArgumentResolverInterface as _,
};
use php2rs_rustfony_console::attribute::reflection::reflection_member::Parameter;
use php2rs_rustfony_console::command::invokable_command::Function;

use super::resolver_support::bare_input;

const A: &str = "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\DummyInterfaceA";
const B: &str = "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\DummyInterfaceB";
const CLASS: &str = "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\DummyClass";

/// `getArguments()` for `static fn ($type $service) => 0` throws, and its
/// message has the type.
fn assert_is_reported(ty: &str) {
    let error = ArgumentResolver::default()
        .get_arguments(
            &bare_input(PhpArray::new()),
            &Function::closure(vec![Parameter::new("service").typed(ty)], |_| {
                Ok(Value::Int(0))
            }),
        )
        .expect_err("a RuntimeException");

    assert!(error.class().ends_with("RuntimeException"), "{error:?}");
    let expected = format!("its type \"{ty}\" cannot be auto-resolved");
    assert!(error.message().contains(&expected), "{}", error.message());
}

#[test]
fn testUnresolvableIntersectionTypeIsReported() {
    assert_is_reported(&format!("{A}&{B}"));
}

#[test]
fn testUnresolvableDnfTypeIsReported() {
    assert_is_reported(&format!("({A}&{B})|{CLASS}"));
}

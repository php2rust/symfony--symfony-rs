//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\DefaultValueResolverTest.php.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/DefaultValueResolverTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::argument_resolver::value_resolver::default_value_resolver::DefaultValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    Parameter, ReflectionMember,
};

use super::resolver_support::{bare_input, closure};

/// `$resolver->resolve($name, new ArrayInput([]), new
/// ReflectionMember($parameter))` of a closure's parameter.
fn resolve(name: &str, parameter: &Parameter) -> Vec<Value> {
    DefaultValueResolver
        .resolve(
            name,
            &bare_input(PhpArray::new()),
            &ReflectionMember::new(parameter, &closure()),
        )
        .expect("resolve")
}

#[test]
fn testResolveParameterWithDefaultValue() {
    let parameter = Parameter::new("name").typed("string").optional("default");

    assert_eq!(vec![Value::from("default")], resolve("name", &parameter));
}

#[test]
fn testResolveNullableParameterWithoutDefaultValue() {
    let parameter = Parameter::new("name").typed("?string");

    assert_eq!(vec![Value::Null], resolve("name", &parameter));
}

#[test]
fn testResolveVariadicParameterReturnsEmpty() {
    let parameter = Parameter::new("names").typed("string").variadic();

    assert_eq!(Vec::<Value>::new(), resolve("names", &parameter));
}

#[test]
fn testResolveRequiredParameterWithoutDefaultReturnsEmpty() {
    let parameter = Parameter::new("name").typed("string");

    assert_eq!(Vec::<Value>::new(), resolve("name", &parameter));
}

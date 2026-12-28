//! Tests/Attribute/AutowireCallableTest.php at symfony/dependency-injection
//! v8.2.2. Names and assertions are PHPUnit's. `new
//! \ReflectionParameter([Foo::class, 'myMethod'], 'myParameter')` is the
//! parameter's type, `callable`.
//!
//! Upstream: symfony/dependency-injection Tests/Attribute/AutowireCallableTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::Reference;
use php2rs_rustfony_dependency_injection::attribute::autowire_callable::{
    Arguments, build_definition, new,
};
use php2rs_rustfony_dependency_injection::attribute::property;

const LOGIC: &str = "Symfony\\Component\\DependencyInjection\\Exception\\LogicException";
const FOO: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Attribute\\Foo";

fn list<const N: usize>(values: [Value; N]) -> Value {
    Value::Array(PhpArray::list(values))
}

fn r(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn refused(arguments: &Arguments) {
    let error = new(arguments).unwrap_err();
    assert!(error.instance_of(LOGIC));
}

#[test]
fn testNoArguments() {
    refused(&Arguments::default());
}

#[test]
fn testCallableAndService() {
    refused(&Arguments {
        callable: Some(Value::from("my_callable")),
        service: Some("my_service".into()),
        method: Some("my_method".into()),
        ..Arguments::default()
    });
}

#[test]
fn testMethodOnly() {
    refused(&Arguments {
        method: Some("my_method".into()),
        ..Arguments::default()
    });
}

#[test]
fn testCallableAndMethod() {
    refused(&Arguments {
        callable: Some(Value::from("my_callable")),
        method: Some("my_method".into()),
        ..Arguments::default()
    });
}

fn check(arguments: &Arguments, expected: &Value, same: bool) {
    let attribute = new(arguments).unwrap();
    let value = property(&attribute, "value");
    if same {
        assert!(expected.identical(&value), "{value:?}");
    } else {
        assert!(phpunit_equals(expected, &value), "{value:?}");
    }
    assert!(property(&attribute, "lazy").identical(&Value::Bool(true)));
}

#[test]
fn testStringCallable() {
    check(
        &Arguments {
            callable: Some(Value::from("my_callable")),
            ..Arguments::default()
        },
        &Value::from("my_callable"),
        true,
    );
}

#[test]
fn testArrayCallable() {
    let callable = list([Value::from("My\\StaticClass"), Value::from("my_callable")]);
    check(
        &Arguments {
            callable: Some(callable.clone()),
            ..Arguments::default()
        },
        &callable,
        true,
    );
}

#[test]
fn testArrayCallableWithReferenceAndMethod() {
    check(
        &Arguments {
            callable: Some(list([r("my_service"), Value::from("my_callable")])),
            ..Arguments::default()
        },
        &list([r("my_service"), Value::from("my_callable")]),
        false,
    );
}

#[test]
fn testArrayCallableWithReferenceOnly() {
    check(
        &Arguments {
            callable: Some(list([r("my_service")])),
            ..Arguments::default()
        },
        &list([r("my_service")]),
        false,
    );
}

#[test]
fn testArrayCallableWithServiceAndMethod() {
    check(
        &Arguments {
            service: Some("my_service".into()),
            method: Some("my_callable".into()),
            ..Arguments::default()
        },
        &list([r("my_service"), Value::from("my_callable")]),
        false,
    );
}

#[test]
fn testArrayCallableWithServiceOnly() {
    check(
        &Arguments {
            service: Some("my_service".into()),
            ..Arguments::default()
        },
        &list([r("my_service"), Value::from("__invoke")]),
        false,
    );
}

#[test]
fn testLazyAsArrayInDefinition() {
    let callable = list([Value::from(FOO), Value::from("myMethod")]);
    let attribute = new(&Arguments {
        callable: Some(callable.clone()),
        lazy: Value::from("my_lazy_class"),
        ..Arguments::default()
    })
    .unwrap();
    assert!(callable.identical(&property(&attribute, "value")));

    let definition = build_definition(
        &property(&attribute, "lazy"),
        Value::from("my_value"),
        Some("my_custom_type"),
        Some("callable"),
    );
    assert_eq!(Some("my_lazy_class".to_string()), definition.class());
    assert!(definition.is_lazy());
}

#[test]
fn testLazyIsFalseInDefinition() {
    let callable = list([Value::from(FOO), Value::from("myMethod")]);
    let attribute = new(&Arguments {
        callable: Some(callable),
        lazy: Value::Bool(false),
        ..Arguments::default()
    })
    .unwrap();
    assert!(property(&attribute, "lazy").identical(&Value::Bool(false)));

    let definition = build_definition(
        &property(&attribute, "lazy"),
        Value::from("my_value"),
        Some("my_custom_type"),
        Some("callable"),
    );
    assert_eq!(Some("my_custom_type".to_string()), definition.class());
    assert!(!definition.is_lazy());
}

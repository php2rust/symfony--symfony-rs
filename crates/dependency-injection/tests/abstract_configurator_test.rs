//! Tests/Loader/Configurator/AbstractConfiguratorTest.php at
//! symfony/dependency-injection 7e8d8611. A first-class callable is a
//! [`NamedClosure`]: `\DateTime::createFromFormat(...)` a static method,
//! `(new \DateTime())->format(...)` a method that is not, `static fn
//! () => ...` an anonymous one.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/Configurator/AbstractConfiguratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::loader::configurator::{
    InlineServiceConfigurator, NamedClosure, ReferenceConfigurator, process_value,
    set_value_pre_processor,
};
use php2rs_rustfony_dependency_injection::{Definition, ErrorKind, Reference};

#[test]
fn testInlineServiceIsNotAllowedWithoutAllowServices() {
    let configurator = InlineServiceConfigurator::new(Definition::with_class("stdClass"));

    let e = process_value(configurator.into(), false).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, e.kind());
}

#[test]
fn testServiceReferenceIsNotAllowedWithoutAllowServices() {
    let configurator = ReferenceConfigurator::new("foo");

    let e = process_value(configurator.into(), false).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, e.kind());
}

#[test]
fn testInlineServiceIsAllowedWithAllowServices() {
    let configurator = InlineServiceConfigurator::new(Definition::with_class("stdClass"));

    let result = process_value(configurator.into(), true).unwrap();

    assert!(Definition::from_value(&result).is_some());
}

#[test]
fn testServiceReferenceIsAllowedWithAllowServices() {
    let configurator = ReferenceConfigurator::new("foo");

    let result = process_value(configurator.into(), true).unwrap();

    assert!(Reference::from_value(&result).is_some());
}

#[test]
fn testProcessClosure() {
    assert_eq!(
        Value::Array(PhpArray::list([
            Value::from("DateTime"),
            Value::from("createFromFormat")
        ])),
        process_value(
            NamedClosure::static_method("DateTime", "createFromFormat").into(),
            false
        )
        .unwrap(),
    );

    assert_eq!(
        Value::from("date_create"),
        process_value(NamedClosure::function("date_create").into(), false).unwrap(),
    );
}

#[test]
fn testProcessNonStaticNamedClosure() {
    let closure = NamedClosure::Method {
        class: "DateTime".to_string(),
        method: "format".to_string(),
        is_static: false,
    };
    let e = process_value(closure.into(), false).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, e.kind());
    assert!(
        e.message()
            .contains("The method \"DateTime::format(...)\" is not static")
    );
}

#[test]
fn testProcessAnonymousClosure() {
    let e = process_value(NamedClosure::Anonymous.into(), false).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, e.kind());
    assert!(e.message().contains(
        "Anonymous closure not supported. The closure must be created from a static method or a global function."
    ));
}

/// Not upstream: two kernels that boot at the same time on two threads
/// each keep their own `AbstractConfigurator::$valuePreProcessor`.
#[test]
fn each_thread_has_its_own_value_pre_processor() {
    set_value_pre_processor(Some(Arc::new(|_, _| "mine".into())));
    std::thread::spawn(|| {
        let value = process_value("other".into(), false).unwrap();
        assert!(value.identical(&"other".into()));
        set_value_pre_processor(None);
    })
    .join()
    .unwrap();
    let value = process_value("value".into(), false).unwrap();
    assert!(value.identical(&"mine".into()));
    set_value_pre_processor(None);
}

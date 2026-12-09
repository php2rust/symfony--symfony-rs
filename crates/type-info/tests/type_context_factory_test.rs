//! Port of TypeContextFactoryTest.php.
//!
//! `setUp()` gives the factory a `StringTypeResolver`, which only adds
//! templates and type aliases; the tests here read neither, and the
//! string resolver is not ported yet.
//!
//! Upstream: symfony/type-info Tests/TypeContext/TypeContextFactoryTest.php

use std::sync::Arc;

use symfony_type_info::reflection::{Function, Subject};
use symfony_type_info::type_context_factory::TypeContextFactory;

use crate::common::{
    ABSTRACT_DUMMY, DUMMY, DUMMY_WITH_USES, DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS, NAMESPACE,
    TestResult, class,
};

/// The subjects the tests reflect: the class, a property, a method and
/// one of its parameters.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn each_reflection(
    class_name: &str,
    property: &str,
    method: &str,
    parameter: &str,
    check: &dyn Fn(&Subject<'_>),
) {
    let info = class(class_name);
    let property = info.get_property(property).unwrap();
    let get_method = info.get_method(method).unwrap();
    check(&Subject::Class(&info));
    check(&Subject::Property(property));
    check(&Subject::Function(Function::Method(get_method)));
    let parameter = get_method
        .parameters
        .iter()
        .find(|p| p.name == parameter)
        .unwrap_or_else(|| panic!("no parameter {parameter}"));
    check(&Subject::Parameter {
        function: Function::Method(get_method),
        parameter,
    });
}

#[test]
fn testCollectClassNames() -> TestResult {
    let factory = TypeContextFactory::new();
    class(DUMMY);
    let type_context = factory.create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?;
    assert_eq!(type_context.called_class_name, DUMMY);
    assert_eq!(type_context.declaring_class_name, ABSTRACT_DUMMY);

    let info = class(DUMMY);
    let subjects = [
        Subject::Class(&info),
        Subject::Property(info.get_property("id").unwrap()),
        Subject::Function(Function::Method(info.get_method("getId").unwrap())),
        Subject::Parameter {
            function: Function::Method(info.get_method("setId").unwrap()),
            parameter: &info.get_method("setId").unwrap().parameters[0],
        },
    ];
    for subject in &subjects {
        let type_context = factory.create_from_reflection(subject).unwrap();
        assert_eq!(type_context.called_class_name, DUMMY);
        assert_eq!(type_context.declaring_class_name, DUMMY);
    }
    Ok(())
}

#[test]
fn testCacheResultWhenToStringTypeResolver() -> TestResult {
    class(DUMMY);
    let factory = TypeContextFactory::new();
    let type_context = factory.create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?;
    let cached_type_context = factory.create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?;
    assert!(Arc::ptr_eq(&type_context, &cached_type_context));
    Ok(())
}

#[test]
fn testCollectNamespace() -> TestResult {
    let factory = TypeContextFactory::new();
    class(DUMMY);
    assert_eq!(
        factory
            .create_from_class_name(DUMMY, None)?
            .namespace
            .as_deref(),
        Some(NAMESPACE)
    );
    let info = class(DUMMY);
    let set_id = info.get_method("setId").unwrap();
    for subject in [
        Subject::Class(&info),
        Subject::Property(info.get_property("id").unwrap()),
        Subject::Function(Function::Method(info.get_method("getId").unwrap())),
        Subject::Parameter {
            function: Function::Method(set_id),
            parameter: &set_id.parameters[0],
        },
    ] {
        assert_eq!(
            factory
                .create_from_reflection(&subject)
                .unwrap()
                .namespace
                .as_deref(),
            Some(NAMESPACE)
        );
    }
    Ok(())
}

fn uses(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, c)| ((*a).to_owned(), (*c).to_owned()))
        .collect()
}

#[test]
fn testCollectUses() -> TestResult {
    let factory = TypeContextFactory::new();
    class(DUMMY);
    assert_eq!(factory.create_from_class_name(DUMMY, None)?.uses, []);

    let expected = uses(&[
        ("Type", "Symfony\\Component\\TypeInfo\\Type"),
        ("TI", "Symfony\\Component\\TypeInfo\\TypeIdentifier"),
        ("DateTimeInterface", "DateTimeInterface"),
        ("DateTime", "DateTimeImmutable"),
    ]);
    assert_eq!(
        factory.create_from_class_name(DUMMY_WITH_USES, None)?.uses,
        expected
    );
    each_reflection(
        DUMMY_WITH_USES,
        "createdAt",
        "setCreatedAt",
        "createdAt",
        &|subject| {
            assert_eq!(
                factory.create_from_reflection(subject).unwrap().uses,
                expected
            );
        },
    );
    Ok(())
}

#[test]
fn testCollectUsesWindowsLineEndings() -> TestResult {
    let file = include_str!("Fixtures/DummyWithUsesWindowsLineEndings.php");
    assert_eq!(
        file.split_inclusive('\n').count(),
        file.matches("\r\n").count()
    );
    let factory = TypeContextFactory::new();
    let expected = uses(&[
        ("Type", "Symfony\\Component\\TypeInfo\\Type"),
        ("DateTimeInterface", "DateTimeInterface"),
        ("DateTime", "DateTimeImmutable"),
    ]);
    class(DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS);
    assert_eq!(
        factory
            .create_from_class_name(DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS, None)?
            .uses,
        expected
    );
    each_reflection(
        DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS,
        "createdAt",
        "setCreatedAt",
        "createdAt",
        &|subject| {
            assert_eq!(
                factory.create_from_reflection(subject).unwrap().uses,
                expected
            );
        },
    );
    Ok(())
}

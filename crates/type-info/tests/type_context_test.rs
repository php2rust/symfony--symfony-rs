//! Port of TypeContextTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeContext/TypeContextTest.php

use php2rs_rustfony_type_info::type_context::TypeContext;
use php2rs_rustfony_type_info::type_context_factory::TypeContextFactory;

use crate::common::{
    ABSTRACT_DUMMY, DUMMY, DUMMY_EXTENDING_STD_CLASS, DUMMY_IN_DIFFERENT_NS, DUMMY_WITH_USES,
    TestResult, fixtures,
};

#[test]
fn testNormalize() -> TestResult {
    fixtures();
    let type_context = TypeContextFactory::new().create_from_class_name(DUMMY_WITH_USES, None)?;
    assert_eq!(type_context.normalize("DummyWithUses"), DUMMY_WITH_USES);
    assert_eq!(
        type_context.normalize("Type"),
        "Symfony\\Component\\TypeInfo\\Type"
    );
    assert_eq!(type_context.normalize("DateTime"), "DateTimeImmutable");
    assert_eq!(
        type_context.normalize("unknown"),
        "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\unknown"
    );
    assert_eq!(type_context.normalize("\\unknown"), "unknown");

    let type_context_without_namespace = TypeContext::new("Foo", "Bar");
    assert_eq!(
        type_context_without_namespace.normalize("unknown"),
        "unknown"
    );

    let type_context_in_global_namespace =
        TypeContextFactory::new().create_from_class_name("stdClass", None)?;
    assert_eq!(
        type_context_in_global_namespace.normalize("unknown"),
        "unknown"
    );
    Ok(())
}

#[test]
fn testGetDeclaringClass() -> TestResult {
    fixtures();
    assert_eq!(
        TypeContextFactory::new()
            .create_from_class_name(DUMMY, None)?
            .get_declaring_class(),
        DUMMY
    );
    assert_eq!(
        TypeContextFactory::new()
            .create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?
            .get_declaring_class(),
        ABSTRACT_DUMMY
    );
    Ok(())
}

#[test]
fn testGetCalledClass() -> TestResult {
    fixtures();
    assert_eq!(
        TypeContextFactory::new()
            .create_from_class_name(DUMMY, None)?
            .get_called_class(),
        DUMMY
    );
    assert_eq!(
        TypeContextFactory::new()
            .create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?
            .get_called_class(),
        DUMMY
    );
    Ok(())
}

#[test]
fn testGetCalledClassInDifferentNamespace() -> TestResult {
    fixtures();
    assert_eq!(
        TypeContextFactory::new()
            .create_from_class_name(DUMMY_IN_DIFFERENT_NS, Some(ABSTRACT_DUMMY))?
            .get_called_class(),
        DUMMY_IN_DIFFERENT_NS
    );
    Ok(())
}

#[test]
fn testGetParentClass() -> TestResult {
    fixtures();
    assert_eq!(
        TypeContextFactory::new()
            .create_from_class_name(DUMMY, None)?
            .get_parent_class()?,
        ABSTRACT_DUMMY
    );
    assert_eq!(
        TypeContextFactory::new()
            .create_from_class_name(DUMMY_EXTENDING_STD_CLASS, None)?
            .get_parent_class()?,
        "stdClass"
    );
    Ok(())
}

#[test]
fn testCannotGetParentClassWhenDoNotInherit() -> TestResult {
    fixtures();
    let e = TypeContextFactory::new()
        .create_from_class_name(ABSTRACT_DUMMY, None)?
        .get_parent_class()
        .unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\LogicException"
    );
    Ok(())
}

//! Port of FormRegistryTest.php.
//!
//! `assertInstanceOf(ResolvedFormType::class, ...)` holds by the type:
//! `ResolvedFormTypeFactory` makes only `ResolvedFormType`s.
//!
//! Upstream: symfony/form Tests/FormRegistryTest.php

use std::sync::Arc;

use php2rs_rustfony_form::FormRegistry;
use php2rs_rustfony_form::form_extension_interface::FormExtensionRef;
use php2rs_rustfony_form::form_registry_interface::FormRegistryInterface;
use php2rs_rustfony_form::form_type_guesser_chain::FormTypeGuesserChain;
use php2rs_rustfony_form::form_type_interface::FormTypeRef;
use php2rs_rustfony_form::preloaded_extension::PreloadedExtension;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;

use crate::common::{EXCEPTION, assert_exception};
use crate::fixtures::types::{
    FooSubType, FooType, FormWithSameParentType, NullFormTypeGuesser, RecursiveFormTypeBar,
    RecursiveFormTypeBaz, RecursiveFormTypeFoo, TestExtension, foo_type_bar_extension,
    foo_type_baz_extension, register_types,
};

/// `setUp()`: a registry over two test extensions.
struct Fixture {
    registry: FormRegistry,
    extension1: Arc<TestExtension>,
    extension2: Arc<TestExtension>,
}

fn set_up() -> Fixture {
    register_types();
    let extension1 = TestExtension::new(Arc::new(NullFormTypeGuesser));
    let extension2 = TestExtension::new(Arc::new(NullFormTypeGuesser));
    let registry = FormRegistry::new(
        vec![
            Arc::clone(&extension1) as FormExtensionRef,
            Arc::clone(&extension2) as FormExtensionRef,
        ],
        Arc::new(ResolvedFormTypeFactory),
    );
    Fixture {
        registry,
        extension1,
        extension2,
    }
}

/// `assertSame()` of two objects.
fn same<T: ?Sized, U: ?Sized>(a: &Arc<T>, b: &Arc<U>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

#[test]
fn testGetTypeFromExtension() {
    let f = set_up();
    let type_: FormTypeRef = Arc::new(FooType);
    f.extension2.add_type(Arc::clone(&type_));

    let resolved = f.registry.get_type(FooType::CLASS).expect("type");

    assert!(same(&type_, &resolved.get_inner_type()));
}

#[test]
fn testLoadUnregisteredType() {
    let f = set_up();
    let type_: FormTypeRef = Arc::new(FooType);

    let resolved = f.registry.get_type(FooType::CLASS).expect("type");

    let inner = resolved.get_inner_type();
    assert!(inner.as_any().is::<FooType>());
    assert!(!same(&type_, &inner));
}

#[test]
fn testFailIfUnregisteredTypeNoClass() {
    let f = set_up();
    assert_exception(
        "InvalidArgumentException",
        f.registry.get_type("Symfony\\Blubb").map(drop),
    );
}

#[test]
fn testFailIfUnregisteredTypeNoFormType() {
    let f = set_up();
    assert_exception(
        "InvalidArgumentException",
        f.registry.get_type("stdClass").map(drop),
    );
}

#[test]
fn testGetTypeWithTypeExtensions() {
    let f = set_up();
    let type_: FormTypeRef = Arc::new(FooType);
    let ext1 = foo_type_bar_extension();
    let ext2 = foo_type_baz_extension();

    f.extension2.add_type(Arc::clone(&type_));
    f.extension1.add_type_extension(&ext1);
    f.extension2.add_type_extension(&ext2);

    let resolved = f.registry.get_type(FooType::CLASS).expect("type");

    assert!(same(&type_, &resolved.get_inner_type()));
    let extensions = resolved.get_type_extensions();
    assert_eq!(2, extensions.len());
    assert!(same(&ext1, &extensions[0]));
    assert!(same(&ext2, &extensions[1]));
}

#[test]
fn testGetTypeConnectsParent() {
    let f = set_up();
    let parent_type: FormTypeRef = Arc::new(FooType);
    let type_: FormTypeRef = Arc::new(FooSubType);

    f.extension1.add_type(Arc::clone(&parent_type));
    f.extension2.add_type(Arc::clone(&type_));

    let resolved = f.registry.get_type(FooSubType::CLASS).expect("type");

    assert!(same(&type_, &resolved.get_inner_type()));

    let resolved_parent = resolved.get_parent().expect("parent");

    assert!(same(&parent_type, &resolved_parent.get_inner_type()));
}

#[test]
fn testFormCannotHaveItselfAsAParent() {
    let f = set_up();
    f.extension2.add_type(Arc::new(FormWithSameParentType));

    let error = f
        .registry
        .get_type(FormWithSameParentType::CLASS)
        .map(drop)
        .expect_err("circular reference");

    assert!(error.is_a(&format!("{EXCEPTION}LogicException")));
    assert_eq!(
        "Circular reference detected for form type \"Symfony\\Component\\Form\\Tests\\Fixtures\\FormWithSameParentType\" (Symfony\\Component\\Form\\Tests\\Fixtures\\FormWithSameParentType > Symfony\\Component\\Form\\Tests\\Fixtures\\FormWithSameParentType).",
        error.message
    );
}

#[test]
fn testRecursiveFormDependencies() {
    let f = set_up();
    f.extension2.add_type(Arc::new(RecursiveFormTypeFoo));
    f.extension2.add_type(Arc::new(RecursiveFormTypeBar));
    f.extension2.add_type(Arc::new(RecursiveFormTypeBaz));

    let error = f
        .registry
        .get_type(RecursiveFormTypeFoo::CLASS)
        .map(drop)
        .expect_err("circular reference");

    assert!(error.is_a(&format!("{EXCEPTION}LogicException")));
    assert_eq!(
        "Circular reference detected for form type \"Symfony\\Component\\Form\\Tests\\Fixtures\\RecursiveFormTypeFoo\" (Symfony\\Component\\Form\\Tests\\Fixtures\\RecursiveFormTypeFoo > Symfony\\Component\\Form\\Tests\\Fixtures\\RecursiveFormTypeBar > Symfony\\Component\\Form\\Tests\\Fixtures\\RecursiveFormTypeBaz > Symfony\\Component\\Form\\Tests\\Fixtures\\RecursiveFormTypeFoo).",
        error.message
    );
}

#[test]
fn testGetTypeThrowsExceptionIfTypeNotFound() {
    let f = set_up();
    assert_exception(
        "InvalidArgumentException",
        f.registry.get_type("bar").map(drop),
    );
}

#[test]
fn testHasTypeAfterLoadingFromExtension() {
    let f = set_up();
    f.extension2.add_type(Arc::new(FooType));

    assert!(f.registry.has_type(FooType::CLASS));
}

#[test]
fn testHasTypeIfFQCN() {
    let f = set_up();
    assert!(f.registry.has_type(FooType::CLASS));
}

#[test]
fn testDoesNotHaveTypeIfNonExistingClass() {
    let f = set_up();
    assert!(!f.registry.has_type("Symfony\\Blubb"));
}

#[test]
fn testDoesNotHaveTypeIfNoFormType() {
    let f = set_up();
    assert!(!f.registry.has_type("stdClass"));
}

#[test]
fn testGetTypeGuesser() {
    let f = set_up();
    let guesser = f
        .registry
        .get_type_guesser()
        .expect("guesser")
        .expect("a chain");
    let chain = guesser
        .as_any()
        .downcast_ref::<FormTypeGuesserChain>()
        .expect("FormTypeGuesserChain");
    assert_eq!(2, chain.guessers().len());
    assert!(
        chain
            .guessers()
            .iter()
            .all(|g| g.as_any().is::<NullFormTypeGuesser>())
    );

    let registry = FormRegistry::new(
        vec![Arc::new(PreloadedExtension::new(vec![], vec![], None))],
        Arc::new(ResolvedFormTypeFactory),
    );

    assert!(registry.get_type_guesser().expect("guesser").is_none());
}

#[test]
fn testGetExtensions() {
    let f = set_up();
    let extensions = f.registry.get_extensions();

    assert_eq!(2, extensions.len());
    assert!(same(&f.extension1, &extensions[0]));
    assert!(same(&f.extension2, &extensions[1]));
}

//! Port of FormBuilderTest.php.
//!
//! testNoSetName is n/a: it asks `method_exists()`, and the Rust
//! `FormBuilder` has no `set_name`, which the compiler checks.
//!
//! Upstream: symfony/form Tests/FormBuilderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{TextType, submit_type};
use php2rs_rustfony_form::form_builder_interface::{
    BuilderChild, FormBuilderInterface, FormBuilderRef,
};
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{ButtonBuilder, Form, FormBuilder, FormFactory, FormRegistry};
use symfony_event_dispatcher::EventDispatcher;

use crate::common::assert_exception;

/// `TextType::class`.
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";

/// `setUp()`: the factory.
fn factory() -> FormFactoryRef {
    FormFactory::new(Arc::new(FormRegistry::new(
        Vec::new(),
        Arc::new(ResolvedFormTypeFactory),
    )))
}

/// `new FormBuilder($name, null, new EventDispatcher(), $this->factory)`.
fn new_builder(name: &str) -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        Some(name),
        None,
        Arc::new(EventDispatcher::new()),
        factory(),
        PhpArray::new(),
    )
}

/// `setUp()`: `$this->builder`.
fn builder() -> Result<Arc<FormBuilder>, Error> {
    new_builder("name")
}

/// `$builder->add($name, $type)`.
fn add(builder: &FormBuilder, name: &str, type_: Option<&str>) -> Result<(), Error> {
    builder.add(BuilderChild::Name(name.to_owned()), type_, PhpArray::new())?;
    Ok(())
}

#[test]
fn testAddWithGuessFluent() -> Result<(), Error> {
    let root_form_builder = FormBuilder::new(
        Some("name"),
        Some("stdClass"),
        Arc::new(EventDispatcher::new()),
        factory(),
        PhpArray::new(),
    )?;
    let child_form_builder =
        root_form_builder.add(BuilderChild::from("foo"), None, PhpArray::new())?;
    assert!(std::ptr::addr_eq(
        std::ptr::from_ref(child_form_builder),
        Arc::as_ptr(&root_form_builder)
    ));
    Ok(())
}

#[test]
fn testAddIsFluent() -> Result<(), Error> {
    let builder = builder()?;
    let mut options = PhpArray::new();
    options.insert("bar", Value::from("baz"));
    let returned = builder.add(BuilderChild::from("foo"), Some(TEXT_TYPE), options)?;
    assert!(std::ptr::addr_eq(
        std::ptr::from_ref(returned),
        Arc::as_ptr(&builder)
    ));
    Ok(())
}

#[test]
fn testAdd() -> Result<(), Error> {
    let builder = builder()?;
    assert!(!builder.has("foo")?);
    add(&builder, "foo", Some(TEXT_TYPE))?;
    assert!(builder.has("foo")?);
    Ok(())
}

#[test]
fn testAddIntegerName() -> Result<(), Error> {
    let builder = builder()?;
    assert!(!builder.has("0")?);
    add(&builder, "0", Some(TEXT_TYPE))?;
    assert!(builder.has("0")?);
    Ok(())
}

#[test]
fn testAll() -> Result<(), Error> {
    let builder = builder()?;
    assert_eq!(0, builder.all()?.len());
    assert!(!builder.has("foo")?);

    add(&builder, "foo", Some(TEXT_TYPE))?;
    let children = builder.all()?;

    assert!(builder.has("foo")?);
    assert_eq!(1, children.len());
    assert!(children.iter().any(|(name, _)| name == "foo"));
    Ok(())
}

/*
 * https://github.com/symfony/symfony/issues/4693
 */
#[test]
fn testMaintainOrderOfLazyAndExplicitChildren() -> Result<(), Error> {
    let builder = builder()?;
    add(&builder, "foo", Some(TEXT_TYPE))?;
    builder.add(
        BuilderChild::Builder(new_builder("bar")?),
        None,
        PhpArray::new(),
    )?;
    add(&builder, "baz", Some(TEXT_TYPE))?;

    let children = builder.all()?;

    assert_eq!(
        vec!["foo", "bar", "baz"],
        children
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn testRemove() -> Result<(), Error> {
    let builder = builder()?;
    add(&builder, "foo", Some(TEXT_TYPE))?;
    builder.remove("foo")?;
    assert!(!builder.has("foo")?);
    Ok(())
}

#[test]
fn testRemoveUnknown() -> Result<(), Error> {
    let builder = builder()?;
    builder.remove("foo")?;
    assert!(!builder.has("foo")?);
    Ok(())
}

// https://github.com/symfony/symfony/pull/4826
#[test]
fn testRemoveAndGetForm() -> Result<(), Error> {
    let builder = builder()?;
    add(&builder, "foo", Some(TEXT_TYPE))?;
    builder.remove("foo")?;
    let form = builder.get_form()?;
    assert!(form.as_any().is::<Form>());
    Ok(())
}

#[test]
fn testCreateNoTypeNo() -> Result<(), Error> {
    let builder = builder()?.create("foo", None, PhpArray::new())?;

    assert!(
        builder
            .get_type()?
            .get_inner_type()
            .as_any()
            .is::<TextType>()
    );
    Ok(())
}

#[test]
fn testGetUnknown() -> Result<(), Error> {
    let result = builder()?.get("foo").map(drop);
    assert_eq!(
        Some("The child with the name \"foo\" does not exist."),
        result.as_ref().err().map(|e| e.message.as_str())
    );
    assert_exception("InvalidArgumentException", result);
    Ok(())
}

#[test]
fn testGetExplicitType() -> Result<(), Error> {
    let builder = builder()?;
    add(&builder, "foo", Some(TEXT_TYPE))?;
    let child = builder.get("foo")?;

    assert!(!std::ptr::addr_eq(
        Arc::as_ptr(&child),
        Arc::as_ptr(&builder)
    ));
    Ok(())
}

#[test]
fn testGetGuessedType() -> Result<(), Error> {
    let root_form_builder = FormBuilder::new(
        Some("name"),
        Some("stdClass"),
        Arc::new(EventDispatcher::new()),
        factory(),
        PhpArray::new(),
    )?;
    add(&root_form_builder, "foo", None)?;
    let foo_builder = root_form_builder.get("foo")?;

    assert!(!std::ptr::addr_eq(
        Arc::as_ptr(&foo_builder),
        Arc::as_ptr(&root_form_builder)
    ));
    Ok(())
}

#[test]
fn testGetFormConfigErasesReferences() -> Result<(), Error> {
    let builder = builder()?;
    builder.add(
        BuilderChild::Builder(new_builder("child")?),
        None,
        PhpArray::new(),
    )?;

    let config = builder.get_form_config()?;
    let copy = config.as_any().downcast_ref::<FormBuilder>();

    assert_eq!(
        Some((Vec::new(), Vec::new())),
        copy.map(FormBuilder::child_names)
    );
    Ok(())
}

#[test]
fn testAddButton() -> Result<(), Error> {
    let builder = builder()?;
    let reset: FormBuilderRef = Arc::new(ButtonBuilder::new(Some("reset"), PhpArray::new())?);
    let submit: FormBuilderRef = Arc::new(ButtonBuilder::submit(Some("submit"), PhpArray::new())?);
    builder.add(BuilderChild::Builder(reset), None, PhpArray::new())?;
    builder.add(BuilderChild::Builder(submit), None, PhpArray::new())?;

    assert_eq!(2, builder.all()?.len());
    Ok(())
}

#[test]
fn testGetButtonBuilderBeforeExplicitlyResolvingAllChildren() -> Result<(), Error> {
    let builder = FormBuilder::new(
        Some("name"),
        None,
        Arc::new(EventDispatcher::new()),
        FormFactoryBuilder::new(false).get_form_factory(),
        PhpArray::new(),
    )?;
    add(&builder, "submit", Some(submit_type::CLASS))?;

    assert!(
        builder
            .get("submit")?
            .as_any()
            .downcast_ref::<ButtonBuilder>()
            .is_some()
    );
    Ok(())
}

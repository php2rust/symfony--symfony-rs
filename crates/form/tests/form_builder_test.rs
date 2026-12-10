//! Port of FormBuilderTest.php.
//!
//! The tests that resolve a `TextType` child, guess a type or add a
//! button wait for those classes.
//!
//! Upstream: symfony/form Tests/FormBuilderTest.php

use std::sync::Arc;

use php_value::PhpArray;
use symfony_event_dispatcher::EventDispatcher;
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_config_interface::FormConfigBuilderInterface;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use symfony_form::{Form, FormBuilder, FormFactory, FormRegistry};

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
    builder.add(BuilderChild::Name(name.to_owned()), type_, PhpArray::new())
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

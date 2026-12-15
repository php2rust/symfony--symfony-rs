//! Port of MissingDataHandlerTest.php.
//!
//! `$handler->missingData` is `None` (the Rust handler's sentinel).
//!
//! Upstream: symfony/form Tests/MissingDataHandlerTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_event_dispatcher::EventDispatcher;
use symfony_form::data_mapper_interface::DataMapperRef;
use symfony_form::exception::Error;
use symfony_form::extension::core::data_mapper::DataMapper;
use symfony_form::form_builder::FormBuilder;
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface, FormBuilderRef};
use symfony_form::form_config_interface::FormConfigBuilderInterface;
use symfony_form::form_factory::FormFactory;
use symfony_form::form_registry::FormRegistry;
use symfony_form::missing_data_handler::MissingDataHandler;
use symfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// `createBuilder($name, $options)`.
fn create_builder(name: &str, options: PhpArray) -> Result<Arc<FormBuilder>> {
    FormBuilder::new(
        Some(name),
        None,
        Arc::new(EventDispatcher::new()),
        FormFactory::new(Arc::new(FormRegistry::new(
            Vec::new(),
            Arc::new(ResolvedFormTypeFactory),
        ))),
        options,
    )
}

/// `createCompound($name, $options)`.
fn create_compound(name: &str, options: PhpArray) -> Result<Arc<FormBuilder>> {
    let builder = create_builder(name, options)?;
    builder.set_compound(true)?;
    builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
    Ok(builder)
}

/// `$parent->add($child)`.
fn add(parent: &FormBuilder, child: Arc<FormBuilder>) -> Result {
    let child: FormBuilderRef = child;
    parent.add(BuilderChild::Builder(child), None, PhpArray::new())?;
    Ok(())
}

#[test]
fn testFalseValuesMatchIsStrict() -> Result {
    let parent = create_compound("parent", arr!["false_values" => list![false]])?;
    add(
        &parent,
        create_builder("child", arr!["false_values" => list![Value::Null]])?,
    )?;
    let parent = parent.get_form()?;

    assert_eq!(
        Some(Value::from(arr!["child" => Value::Null])),
        MissingDataHandler::handle(&parent, Some(Value::from(PhpArray::new())))
    );
    Ok(())
}

#[test]
fn testEmptyArrayRoundTripsWhenNoChildSynthesises() -> Result {
    let parent = create_compound("parent", PhpArray::new())?;
    add(&parent, create_builder("text", PhpArray::new())?)?;
    let parent = parent.get_form()?;

    assert_eq!(
        Some(Value::from(PhpArray::new())),
        MissingDataHandler::handle(&parent, Some(Value::from(PhpArray::new())))
    );
    Ok(())
}

#[test]
fn testMissingDataSentinelSurvivesWhenNoChildSynthesises() -> Result {
    let parent = create_compound("parent", PhpArray::new())?;
    add(&parent, create_builder("text", PhpArray::new())?)?;
    let parent = parent.get_form()?;

    assert_eq!(None, MissingDataHandler::handle(&parent, None));
    Ok(())
}

#[test]
fn testTextSiblingIsNotSynthesisedAlongsideCheckbox() -> Result {
    let parent = create_compound("parent", PhpArray::new())?;
    add(&parent, create_builder("text", PhpArray::new())?)?;
    add(
        &parent,
        create_builder("checkbox", arr!["false_values" => list![Value::Null]])?,
    )?;
    let parent = parent.get_form()?;

    assert_eq!(
        Some(Value::from(arr!["checkbox" => Value::Null])),
        MissingDataHandler::handle(&parent, Some(Value::from(PhpArray::new())))
    );
    Ok(())
}

#[test]
fn testUnknownKeysArePreservedAlongsideSynthesisedEntries() -> Result {
    let parent = create_compound("parent", PhpArray::new())?;
    add(
        &parent,
        create_builder("checkbox", arr!["false_values" => list![Value::Null]])?,
    )?;
    let parent = parent.get_form()?;

    assert_eq!(
        Some(Value::from(arr!["known" => "x", "checkbox" => Value::Null])),
        MissingDataHandler::handle(&parent, Some(Value::from(arr!["known" => "x"])))
    );
    Ok(())
}

#[test]
fn testNestedCompoundSynthesisesDeepCheckbox() -> Result {
    let deep = create_compound("deep", PhpArray::new())?;
    add(
        &deep,
        create_builder("checkbox", arr!["false_values" => list![Value::Null]])?,
    )?;

    let parent = create_compound("parent", PhpArray::new())?;
    add(&parent, deep)?;
    let parent = parent.get_form()?;

    assert_eq!(
        Some(Value::from(arr!["deep" => arr!["checkbox" => Value::Null]])),
        MissingDataHandler::handle(&parent, Some(Value::from(PhpArray::new())))
    );
    Ok(())
}

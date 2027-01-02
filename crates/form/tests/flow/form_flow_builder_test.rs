//! Port of Flow/FormFlowBuilderTest.php.
//!
//! Upstream: symfony/form Tests/Flow/FormFlowBuilderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::data_mapper_interface::DataMapperRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::core::types::form_type;
use php2rs_rustfony_form::flow::data_storage::{DataStorageRef, InMemoryDataStorage};
use php2rs_rustfony_form::flow::form_flow::FormFlow;
use php2rs_rustfony_form::flow::form_flow_builder::FormFlowBuilder;
use php2rs_rustfony_form::flow::step_accessor::{PropertyPathStepAccessor, StepAccessorRef};
use php2rs_rustfony_form::flow::step_flow_builder::StepFlowBuilder;
use php2rs_rustfony_form::form_builder_interface::{
    BuilderChild, FormBuilderInterface, FormBuilderRef,
};
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::forms;
use symfony_event_dispatcher::EventDispatcher;
use symfony_property_access::{PropertyAccess, PropertyPath};

use crate::common::assert_exception;

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// `setUp()`.
struct Test {
    factory: FormFactoryRef,
    data_storage: DataStorageRef,
    step_accessor: StepAccessorRef,
}

fn set_up() -> Result<Test> {
    Ok(Test {
        factory: forms::create_form_factory_builder().get_form_factory(),
        data_storage: Arc::new(InMemoryDataStorage::new("key")),
        step_accessor: Arc::new(PropertyPathStepAccessor::new(
            Arc::new(PropertyAccess::create_property_accessor()),
            PropertyPath::new("[currentStep]").map_err(|e| {
                Error::new(
                    php2rs_rustfony_form::exception::Class::InvalidArgument,
                    e.message,
                )
            })?,
        )),
    })
}

impl Test {
    /// `new FormFlowBuilder($name, null, new EventDispatcher(),
    /// $this->factory)`.
    fn builder(&self, name: &str) -> Result<Arc<FormFlowBuilder>> {
        FormFlowBuilder::new(
            Some(name),
            None,
            Arc::new(EventDispatcher::new()),
            Arc::clone(&self.factory),
            PhpArray::new(),
        )
    }
}

/// `expectException()` and `expectExceptionMessage()`.
fn assert_error<T: std::fmt::Debug>(class: &str, message: &str, result: Result<T>) {
    assert_eq!(
        Some(message.to_owned()),
        result.as_ref().err().map(|e| e.message.clone())
    );
    assert_exception(class, result);
}

#[test]
fn testNoStepsConfigured() -> Result {
    let test = set_up()?;
    let builder = test.builder("test")?;
    builder.set_data(Value::Array(PhpArray::new()))?;
    builder.set_data_storage(Arc::clone(&test.data_storage))?;
    builder.set_step_accessor(Arc::clone(&test.step_accessor));

    assert_error(
        "InvalidArgumentException",
        "Steps not configured.",
        builder.get_form().map(|_| ()),
    );
    Ok(())
}

#[test]
fn testRemoveAllStepsDynamically() -> Result {
    let test = set_up()?;
    let builder = test.builder("test")?;
    builder.set_data(Value::Array(PhpArray::new()))?;
    builder.set_data_storage(Arc::clone(&test.data_storage))?;
    builder.set_step_accessor(Arc::clone(&test.step_accessor));
    builder.add_step("step1", None, PhpArray::new(), None, 0)?;

    // In a type extension context
    builder.remove_step("step1");

    assert_error(
        "InvalidArgumentException",
        "Steps not configured.",
        builder.get_form().map(|_| ()),
    );
    Ok(())
}

#[test]
fn testNestedFormFlowException() -> Result {
    let test = set_up()?;
    // Create parent form flow builder
    let builder = test.builder("parent")?;
    builder.set_data(Value::Array(PhpArray::new()))?;
    builder.set_data_storage(Arc::clone(&test.data_storage))?;
    builder.set_step_accessor(Arc::clone(&test.step_accessor));
    builder.add_step("step1", None, PhpArray::new(), None, 0)?;

    // Create child form flow builder
    let child_builder = test.builder("child")?;
    child_builder.set_data_storage(Arc::new(InMemoryDataStorage::new("child_key")))?;
    child_builder.set_step_accessor(Arc::clone(&test.step_accessor));
    child_builder.add_step("child_step1", None, PhpArray::new(), None, 0)?;

    // Add child form flow to parent
    let child_builder: FormBuilderRef = child_builder;
    builder.add(BuilderChild::Builder(child_builder), None, PhpArray::new())?;

    assert_error(
        "LogicException",
        "Nested form flows is not currently supported.",
        builder.get_form().map(|_| ()),
    );
    Ok(())
}

#[test]
fn testFlowStartsAtTheNestedStepWithTheHighestPriority() -> Result {
    for data in [Value::Array(PhpArray::new()), Value::Null] {
        let test = set_up()?;
        let builder = test.builder("test")?;
        builder.set_compound(true)?;
        builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
        builder.set_data(data)?;
        builder.set_data_storage(Arc::clone(&test.data_storage))?;
        builder.set_step_accessor(Arc::clone(&test.step_accessor));
        let group = StepFlowBuilder::new("group", form_type::CLASS, PhpArray::new());
        group
            .set_group(true)?
            .add_step("details", None, PhpArray::new(), None, 0)?
            .add_step("intro", None, PhpArray::new(), None, 10)?;
        builder.add_step_builder(group);
        builder.add_step("confirm", None, PhpArray::new(), None, 0)?;

        let form = builder.get_form()?;
        let cursor = FormFlow::of(&form).expect("a flow").get_cursor();

        assert_eq!(
            ["group", "intro", "details", "confirm"],
            *cursor.get_steps()
        );
        assert_eq!("intro", cursor.get_current_step());
    }
    Ok(())
}

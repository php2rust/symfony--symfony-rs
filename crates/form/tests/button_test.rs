//! Port of ButtonTest.php.
//!
//! Upstream: symfony/form Tests/ButtonTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_interface::FormRef;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{ButtonBuilder, FormBuilder, FormFactory, FormRegistry};
use symfony_event_dispatcher::EventDispatcher;

use crate::common::assert_exception;

/// `getButtonBuilder($name)`.
fn button_builder(name: &str) -> Result<ButtonBuilder, Error> {
    ButtonBuilder::new(Some(name), PhpArray::new())
}

/// `getFormBuilder()`.
fn form_builder() -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        Some("form"),
        None,
        Arc::new(EventDispatcher::new()),
        FormFactory::new(Arc::new(FormRegistry::new(
            Vec::new(),
            Arc::new(ResolvedFormTypeFactory),
        ))),
        PhpArray::new(),
    )
}

#[test]
fn testSetParentOnSubmittedButton() -> Result<(), Error> {
    let button = button_builder("button")?.get_form()?;

    button.submit(Value::from(""), true)?;

    let parent: FormRef = form_builder()?.get_form()?;
    assert_exception(
        "AlreadySubmittedException",
        button.set_parent(Some(&parent)),
    );
    Ok(())
}

/// `getDisabledStates()`: parent, button, result.
const DISABLED_STATES: [(bool, bool, bool); 4] = [
    (true, true, true),
    (true, false, true),
    (false, true, true),
    (false, false, false),
];

#[test]
fn testDisabledIfParentIsDisabled() -> Result<(), Error> {
    for (parent_disabled, button_disabled, result) in DISABLED_STATES {
        let form_builder = form_builder()?;
        form_builder.set_disabled(parent_disabled)?;
        let form = form_builder.get_form()?;

        let button_builder = button_builder("button")?;
        button_builder.set_disabled(button_disabled)?;
        let button = button_builder.get_form()?;

        button.set_parent(Some(&form))?;

        assert_eq!(
            result,
            button.is_disabled(),
            "parent {parent_disabled}, button {button_disabled}"
        );
    }
    Ok(())
}

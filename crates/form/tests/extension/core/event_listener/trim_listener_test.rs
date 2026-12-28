//! Port of Extension/Core/EventListener/TrimListenerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/EventListener/TrimListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::event_listener::TrimListener;
use php2rs_rustfony_form::form_event::{FormEvent, Kind};
use php2rs_rustfony_form::form_interface::FormRef;
use php2rs_rustfony_form::{Form, FormConfigBuilder};
use symfony_event_dispatcher::EventDispatcher;

/// `new Form(new FormConfigBuilder('name', null, new EventDispatcher()))`.
fn form() -> Result<FormRef, Error> {
    let config = FormConfigBuilder::new(
        Some("name"),
        None,
        Arc::new(EventDispatcher::new()),
        php2rs_compatibility_tools::value::PhpArray::new(),
    )?;
    Ok(Form::new(Arc::new(config) as _)?)
}

/// `(new TrimListener())->preSubmit(new FormEvent($form, $data))`: the event's data.
fn pre_submit(data: Value) -> Result<Value, Error> {
    let mut event = FormEvent::new(Kind::Form, form()?, data);
    TrimListener::pre_submit(&mut event)?;
    Ok(event.get_data().clone())
}

#[test]
fn testTrim() -> Result<(), Error> {
    assert_eq!(pre_submit(Value::from(" Foo! "))?, Value::from("Foo!"));
    Ok(())
}

#[test]
fn testTrimSkipNonStrings() -> Result<(), Error> {
    assert_eq!(pre_submit(Value::from(1234_i64))?, Value::from(1234_i64));
    Ok(())
}

//! Port of Extension/Core/EventListener/TrimListenerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/EventListener/TrimListenerTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_event_dispatcher::EventDispatcher;
use symfony_form::exception::Error;
use symfony_form::extension::core::event_listener::TrimListener;
use symfony_form::form_event::{FormEvent, Kind};
use symfony_form::form_interface::FormRef;
use symfony_form::{Form, FormConfigBuilder};

/// `new Form(new FormConfigBuilder('name', null, new EventDispatcher()))`.
fn form() -> Result<FormRef, Error> {
    let config = FormConfigBuilder::new(
        Some("name"),
        None,
        Arc::new(EventDispatcher::new()),
        php_value::PhpArray::new(),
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

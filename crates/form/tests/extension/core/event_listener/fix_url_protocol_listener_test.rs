//! Port of Extension/Core/EventListener/FixUrlProtocolListenerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/EventListener/FixUrlProtocolListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::event_listener::FixUrlProtocolListener;
use php2rs_rustfony_form::form_event::{FormEvent, Kind};
use php2rs_rustfony_form::form_interface::FormRef;
use php2rs_rustfony_form::{Form, FormConfigBuilder};
use symfony_event_dispatcher::EventDispatcher;

/// `provideUrlToFix()`.
const URLS_TO_FIX: [&str; 6] = [
    "www.symfony.com",
    "symfony.com/doc",
    "twitter.com/@symfony",
    "symfony.com?foo@bar",
    "symfony.com#foo@bar",
    "localhost",
];

/// `provideUrlToSkip()`.
const URLS_TO_SKIP: [&str; 11] = [
    "http://www.symfony.com",
    "ftp://www.symfony.com",
    "https://twitter.com/@symfony",
    "chrome-extension://foo",
    "h323://foo",
    "iris.beep://foo",
    "foo+bar://foo",
    "fabien@symfony.com",
    "//relative/url",
    "/relative/url",
    "./relative/url",
];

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

/// `$filter->onSubmit(new FormEvent($form, $data))`: the event's data.
fn on_submit(data: &str) -> Result<Value, Error> {
    let mut event = FormEvent::new(Kind::Form, form()?, Value::from(data));

    let filter = FixUrlProtocolListener::new(Some("http".to_owned()));
    filter.on_submit(&mut event)?;

    Ok(event.get_data().clone())
}

#[test]
fn testFixUrl() -> Result<(), Error> {
    for data in URLS_TO_FIX {
        let expected = Value::from(format!("http://{data}"));
        let actual = on_submit(data)?;
        assert!(expected.identical(&actual), "{data}: got {actual:?}");
    }
    Ok(())
}

#[test]
fn testSkipUrl() -> Result<(), Error> {
    for url in URLS_TO_SKIP {
        let actual = on_submit(url)?;
        assert!(Value::from(url).identical(&actual), "{url}: got {actual:?}");
    }
    Ok(())
}

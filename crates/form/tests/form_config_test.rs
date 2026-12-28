//! Port of FormConfigTest.php.
//!
//! Upstream: symfony/form Tests/FormConfigTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_form::FormConfigBuilder;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_config_interface::{
    FormConfigBuilderInterface, FormConfigInterface,
};
use php2rs_rustfony_form::native_request_handler::NativeRequestHandler;
use symfony_event_dispatcher::EventDispatcher;

use crate::common::assert_exception;

/// `getHtml4Ids()`: the name and whether it is invalid.
const HTML4_IDS: &[(Option<&str>, bool)] = &[
    (Some("z0"), false),
    (Some("A0"), false),
    (Some("A9"), false),
    (Some("Z0"), false),
    (Some("#"), true),
    (Some("a#"), true),
    (Some("a$"), true),
    (Some("a%"), true),
    (Some("a "), true),
    (Some("a\t"), true),
    (Some("a\n"), true),
    (Some("a-"), false),
    (Some("a_"), false),
    (Some("a:"), false),
    // Periods are allowed by the HTML4 spec, but disallowed by us because
    // they break the generated property paths.
    (Some("a."), true),
    // Contrary to the HTML4 spec, we allow names starting with a number,
    // otherwise naming fields by collection indices is not possible.
    (Some("0"), false),
    (Some("9"), false),
    // Contrary to the HTML4 spec, we allow names starting with an
    // underscore, since this is already a widely used practice in Symfony.
    (Some("_"), false),
    // Integers are allowed (as their string forms).
    (Some("0"), false),
    (Some("123"), false),
    // NULL is allowed.
    (None, false),
];

/// `getConfigBuilder($name)`.
fn config_builder(name: &str) -> Result<FormConfigBuilder, Error> {
    FormConfigBuilder::new(
        Some(name),
        None,
        Arc::new(EventDispatcher::new()),
        PhpArray::new(),
    )
}

#[test]
fn testNameAcceptsOnlyNamesValidAsIdsInHtml4() -> Result<(), Error> {
    for (name, invalid) in HTML4_IDS {
        let builder = FormConfigBuilder::new(
            *name,
            None,
            Arc::new(EventDispatcher::new()),
            PhpArray::new(),
        );
        if *invalid {
            assert_exception("InvalidArgumentException", builder);
        } else {
            assert_eq!(name.unwrap_or_default(), builder?.get_name());
        }
    }
    Ok(())
}

#[test]
fn testGetRequestHandlerCreatesNativeRequestHandlerIfNotSet() -> Result<(), Error> {
    let config = config_builder("name")?.get_form_config()?;
    assert!(
        config
            .get_request_handler()?
            .as_any()
            .is::<NativeRequestHandler>()
    );
    Ok(())
}

#[test]
fn testGetRequestHandlerReusesNativeRequestHandlerInstance() -> Result<(), Error> {
    let config1 = config_builder("name")?.get_form_config()?;
    let config2 = config_builder("name")?.get_form_config()?;
    assert!(Arc::ptr_eq(
        &config1.get_request_handler()?,
        &config2.get_request_handler()?
    ));
    Ok(())
}

/// `setMethod($method)` keeps an allowed method.
fn set_method(method: &str) -> Result<(), Error> {
    let builder = config_builder("name")?;
    builder.set_method(method)?;
    assert_eq!(method, builder.get_method()?);
    Ok(())
}

#[test]
fn testSetMethodAllowsGet() -> Result<(), Error> {
    set_method("GET")
}

#[test]
fn testSetMethodAllowsPost() -> Result<(), Error> {
    set_method("POST")
}

#[test]
fn testSetMethodAllowsPut() -> Result<(), Error> {
    set_method("PUT")
}

#[test]
fn testSetMethodAllowsDelete() -> Result<(), Error> {
    set_method("DELETE")
}

#[test]
fn testSetMethodAllowsPatch() -> Result<(), Error> {
    set_method("PATCH")
}

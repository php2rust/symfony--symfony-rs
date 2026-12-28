//! Port of Symfony\Component\Form\Tests\Extension\Csrf\EventListener\CsrfValidationListenerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/Csrf/EventListener/CsrfValidationListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::data_mapper_interface::DataMapperRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::csrf::event_listener::CsrfValidationListener;
use php2rs_rustfony_form::form_builder::FormBuilder;
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_event::{FormEvent, Kind};
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::util::server_params::ServerParams;
use symfony_event_dispatcher::EventDispatcher;
use symfony_security_csrf::{CsrfTokenManager, CsrfTokenManagerRef};

/// `setUp()`: the compound form `post` and a `CsrfTokenManager`.
fn set_up() -> Result<(FormRef, CsrfTokenManagerRef), Error> {
    let factory = FormFactoryBuilder::new(false).get_form_factory();
    let builder = FormBuilder::new(
        Some("post"),
        None,
        Arc::new(EventDispatcher::new()),
        factory,
        arr! {"compound" => true},
    )?;
    builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
    let token_manager: CsrfTokenManagerRef = Arc::new(CsrfTokenManager::new(
        None,
        None,
        symfony_security_csrf::Namespace::default(),
    ));
    Ok((builder.get_form()?, token_manager))
}

// https://github.com/symfony/symfony/pull/5838
#[test]
fn testStringFormData() -> Result<(), Error> {
    let (form, token_manager) = set_up()?;
    let data = Value::from("XP4HUzmHPi");
    let mut event = FormEvent::new(Kind::Form, form, data.clone());

    let validation = CsrfValidationListener::new(
        "csrf",
        token_manager,
        "unknown",
        "Invalid.",
        None,
        None,
        None,
    );
    validation.pre_submit(&mut event)?;

    // Validate accordingly
    assert_eq!(event.get_data(), &data);
    Ok(())
}

#[test]
fn testArrayCsrfToken() -> Result<(), Error> {
    let (form, token_manager) = set_up()?;
    let mut event = FormEvent::new(
        Kind::Form,
        Arc::clone(&form),
        Value::Array(arr! {"csrf" => PhpArray::new()}),
    );

    let validation = CsrfValidationListener::new(
        "csrf",
        token_manager,
        "unknown",
        "Invalid.",
        None,
        None,
        None,
    );
    validation.pre_submit(&mut event)?;

    assert!(form.get_errors(false, false)?.count() > 0);
    Ok(())
}

#[test]
fn testMaxPostSizeExceeded() -> Result<(), Error> {
    let (form, token_manager) = set_up()?;
    let mut event = FormEvent::new(
        Kind::Form,
        Arc::clone(&form),
        Value::Array(arr! {"csrf" => "token"}),
    );
    // ServerParamsPostMaxSizeExceeded: hasPostMaxSizeBeenExceeded() is true.
    let server_params = ServerParams::new(None)
        .with_ini_post_max_size(b"1")
        .with_content_length(Value::from(2));
    assert!(server_params.has_post_max_size_been_exceeded());
    let validation = CsrfValidationListener::new(
        "csrf",
        token_manager,
        "unknown",
        "Error message",
        None,
        None,
        Some(server_params),
    );

    // The token manager has no token "unknown": the token is not valid.
    validation.pre_submit(&mut event)?;
    assert_eq!(form.get_errors(false, false)?.count(), 1);
    Ok(())
}

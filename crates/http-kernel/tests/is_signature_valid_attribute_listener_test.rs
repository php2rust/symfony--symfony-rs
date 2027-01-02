//! IsSignatureValidAttributeListenerTest.php at symfony/http-kernel
//! v8.2.3. Names and assertions are PHPUnit's. The `UriSigner` mock is a
//! `RequestVerifier` that counts its `verify()` calls and records which
//! request each got (`->with($request)`: the same request object here);
//! the fixture controllers declare their `#[IsSignatureValid]`
//! attributes.
//!
//! Upstream: symfony/http-kernel Tests/Attribute/IsSignatureValidTest.php Tests/EventListener/IsSignatureValidAttributeListenerTest.php Tests/Fixtures/IsSignatureValidAttributeController.php Tests/Fixtures/IsSignatureValidAttributeMethodsController.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use php2rs_rustfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use php2rs_rustfony_http_kernel::controller_attributes_listener::{
    BeforeControllerEvent, ControllerAttributesListener,
};
use php2rs_rustfony_http_kernel::event::ControllerArgumentsEvent;
use php2rs_rustfony_http_kernel::exception::{Throwable, instance_of};
use php2rs_rustfony_http_kernel::http_kernel::KernelEvents;
use php2rs_rustfony_http_kernel::is_signature_valid_attribute_listener::{
    self, IsSignatureValid, IsSignatureValidAttributeListener, RequestVerifier,
};
use php2rs_rustfony_http_kernel::services;
use php2rs_rustfony_http_kernel::throwable_object::throwable_of;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::callable_of;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_http_foundation::exception::{Class, Error};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::uri_signer::UriSigner;

use crate::event_fixtures::{MAIN_REQUEST, kernel, request};

const UNSIGNED_URI_EXCEPTION: &str =
    "Symfony\\Component\\HttpFoundation\\Exception\\UnsignedUriException";

/// `$this->createMock(UriSigner::class)`: the requests `verify()` got (as
/// addresses), and what it throws.
#[derive(Default)]
struct MockSigner {
    calls: Mutex<Vec<usize>>,
    throws: bool,
}

impl MockSigner {
    fn calls(&self) -> Vec<usize> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl RequestVerifier for MockSigner {
    fn verify(&self, request: &Request) -> Result<(), Throwable> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(std::ptr::from_ref(request) as usize);
        if self.throws {
            return Err(Arc::new(Error::new(Class::UnsignedUri, "")));
        }
        Ok(())
    }
}

/// The address of the request a handle holds.
fn address(request: &RequestHandle) -> usize {
    request.with(|r| std::ptr::from_ref(r) as usize)
}

/// `new Request([], [], [], [], [], ['REQUEST_METHOD' => $method])`.
fn request_with_method(method: &str) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            server: php_array! { "REQUEST_METHOD" => method },
            ..Parameters::default()
        })
        .unwrap(),
    )
}

/// A fixture controller: `[new IsSignatureValidAttributeMethodsController(), $method]`.
fn methods_controller(method: &str) -> Controller {
    let attributes: Vec<Value> = match method {
        "withDefaultBehavior" => vec![IsSignatureValid::new(&[]).object()],
        "withMultiple" => vec![
            IsSignatureValid::new(&[]).object(),
            IsSignatureValid::new(&[]).object(),
        ],
        "withPostOnly" => vec![IsSignatureValid::new(&["POST"]).object()],
        "withGetAndPost" => vec![IsSignatureValid::new(&["GET", "POST"]).object()],
        _ => Vec::new(),
    };
    let object = Value::new_object(GenericObject::new(
        "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\IsSignatureValidAttributeMethodsController",
        PhpArray::new(),
    ));
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_callable(Value::Array(PhpArray::list([
            object,
            Value::string(method),
        ])))
        .with_attributes(attributes)
}

/// `new IsSignatureValidAttributeController()` (`#[IsSignatureValid]` on
/// the class).
fn invokable_controller() -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_callable(Value::new_object(GenericObject::new(
            "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\IsSignatureValidAttributeController",
            PhpArray::new(),
        )))
        .with_attributes([IsSignatureValid::new(&[]).object()])
}

fn arguments_event(
    controller: Controller,
    request: &RequestHandle,
    request_type: Option<i64>,
) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(
        kernel(),
        controller,
        Vec::new(),
        request.clone(),
        request_type,
    )
}

/// Runs `onKernelControllerArguments()` for the controller: the signer's
/// calls and the request's address.
fn verified(controller: Controller, request: &RequestHandle) -> (Vec<usize>, usize) {
    let signer = Arc::new(MockSigner::default());
    let event = arguments_event(controller, request, None);

    let listener = IsSignatureValidAttributeListener::new(signer.clone());
    listener.on_kernel_controller_arguments(&event).unwrap();
    (signer.calls(), address(request))
}

#[test]
fn testSubscribedEvents() {
    // The test suite has loaded ControllerAttributesListener.
    let _ = ControllerAttributesListener::default();
    let events = IsSignatureValidAttributeListener::get_subscribed_events();

    let event_name = format!(
        "{}.{}",
        KernelEvents::CONTROLLER_ARGUMENTS,
        IsSignatureValid::CLASS
    );

    let subscription = events
        .iter()
        .find(|(name, _)| *name == event_name)
        .map(|(_, s)| format!("{s:?}"));
    assert_eq!(
        Some("Method(\"onKernelControllerAttribute\")".to_owned()),
        subscription
    );
}

#[test]
fn testControllerAttributeEventValidatesSignature() {
    let request = request();
    let controller_event = arguments_event(
        Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
            .with_attributes([IsSignatureValid::new(&[]).object()]),
        &request,
        Some(MAIN_REQUEST),
    );

    let signer = Arc::new(MockSigner::default());

    let listener = IsSignatureValidAttributeListener::new(signer.clone());
    listener
        .on_kernel_controller_attribute(&ControllerAttributeEvent::new(
            IsSignatureValid::new(&[]).object(),
            AttributeKernelEvent::ControllerArguments(controller_event),
        ))
        .unwrap();

    assert_eq!(vec![address(&request)], signer.calls());
}

#[test]
fn testInvokableControllerWithValidSignature() {
    let request = request();
    let (calls, request) = verified(invokable_controller(), &request);
    assert_eq!(vec![request], calls);
}

#[test]
fn testNoAttributeSkipsValidation() {
    let (calls, _) = verified(methods_controller("noAttribute"), &request());
    assert_eq!(Vec::<usize>::new(), calls);
}

#[test]
fn testDefaultCheckRequestSucceeds() {
    let request = request();
    let (calls, request) = verified(methods_controller("withDefaultBehavior"), &request);
    assert_eq!(vec![request], calls);
}

#[test]
fn testCheckRequestFailsThrowsHttpException() {
    let request = request();
    let signer = Arc::new(MockSigner {
        throws: true,
        ..MockSigner::default()
    });
    let event = arguments_event(methods_controller("withDefaultBehavior"), &request, None);

    let listener = IsSignatureValidAttributeListener::new(signer.clone());

    let e = listener.on_kernel_controller_arguments(&event).unwrap_err();
    assert_eq!(
        (
            signer.calls().len(),
            instance_of(e.as_ref(), UNSIGNED_URI_EXCEPTION)
        ),
        (1, true)
    );
}

#[test]
fn testInvalidSignatureIsPassedToTheControllerParameterTypedToReceiveIt() {
    let attributes_listener = ControllerAttributesListener::new(vec![(
        KernelEvents::CONTROLLER_ARGUMENTS.to_owned(),
        vec![IsSignatureValid::CLASS.to_owned()],
    )]);
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(IsSignatureValidAttributeListener::new(Arc::new(
            UriSigner::new("secret", None, None, None).unwrap(),
        ))))
        .unwrap();
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_attributes([IsSignatureValid::new(&[]).object()])
        .with_parameters([Parameter::new("exception")
            .typed("Symfony\\Component\\HttpFoundation\\Exception\\SignedUriException")
            .nullable()
            .with_default(Value::Null)]);
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        controller,
        vec![Value::Null],
        Handle::new(Request::create("/").unwrap()),
        Some(MAIN_REQUEST),
    );

    attributes_listener
        .before_controller(
            &BeforeControllerEvent::ControllerArguments(event.clone()),
            KernelEvents::CONTROLLER_ARGUMENTS,
            &dispatcher,
        )
        .unwrap();

    let passed = throwable_of(&event.get_arguments()[0]).unwrap();
    assert!(instance_of(&*passed, UNSIGNED_URI_EXCEPTION));
}

#[test]
fn testMultipleAttributesAllValid() {
    let request = request();
    let (calls, request) = verified(methods_controller("withMultiple"), &request);
    assert_eq!(vec![request, request], calls);
}

#[test]
fn testValidationWithStringMethod() {
    let request = request_with_method("POST");
    let (calls, request) = verified(methods_controller("withPostOnly"), &request);
    assert_eq!(vec![request], calls);
}

#[test]
fn testValidationWithArrayMethods() {
    let request = request_with_method("POST");
    let (calls, request) = verified(methods_controller("withGetAndPost"), &request);
    assert_eq!(vec![request], calls);
}

#[test]
fn testValidationAppliedForHeadMethodWhenGetIsConfigured() {
    let request = request_with_method("HEAD");
    let (calls, request) = verified(methods_controller("withGetAndPost"), &request);
    assert_eq!(vec![request], calls);
}

#[test]
fn testValidationSkippedForNonMatchingMethod() {
    let (calls, _) = verified(
        methods_controller("withPostOnly"),
        &request_with_method("GET"),
    );
    assert_eq!(Vec::<usize>::new(), calls);
}

/// The listener of a container has the signer of the container.
#[test]
fn the_container_makes_the_listener() {
    let mut registry = ClassRegistry::new();
    services::register_classes(&mut registry);
    let construct = |class: &str, arguments: PhpArray| {
        let class = registry.class(class).unwrap();
        class
            .constructor
            .as_ref()
            .unwrap()
            .call(&arguments)
            .unwrap()
    };
    let signer = construct(services::URI_SIGNER, php_array!["secret"]);
    let address = services::UriSignerObject::of(&signer)
        .unwrap()
        .sign(b"http://localhost/signed", None, None)
        .unwrap();
    let listener = construct(
        is_signature_valid_attribute_listener::CLASS,
        php_array![signer],
    );
    let listener = callable_of(&listener).unwrap();
    let listener = listener
        .downcast_ref::<IsSignatureValidAttributeListener>()
        .unwrap();
    let verify = |uri: &[u8]| {
        let request = Handle::new(Request::create(uri).unwrap());
        listener.on_kernel_controller_arguments(&arguments_event(
            invokable_controller(),
            &request,
            None,
        ))
    };

    verify(address.as_bytes()).unwrap();
    let error = verify(b"http://localhost/unsigned").unwrap_err();
    assert!(instance_of(error.as_ref(), UNSIGNED_URI_EXCEPTION));
}

#[test]
fn testCommaSeparatedMethods() {
    let attribute = IsSignatureValid::new(&["get, POST"]);
    assert_eq!(vec!["GET", "POST", "HEAD"], attribute.methods);
}

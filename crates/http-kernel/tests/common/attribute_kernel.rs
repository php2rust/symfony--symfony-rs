//! What the tests of the `#[Lock]` and `#[RateLimit]` listeners share: a
//! real kernel whose requests hold their controller in `_controller`, and
//! the listeners' subscriptions of a process without a
//! `ControllerAttributesListener`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use php2rs_rustfony_http_kernel::argument_resolver::{ArgumentResolver, ValueResolverInterface};
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use php2rs_rustfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use php2rs_rustfony_http_kernel::controller_resolver::{
    ClassRegistry, ClosureObject, ControllerResolver,
};
use php2rs_rustfony_http_kernel::event::{
    ControllerArgumentsEvent, ControllerEvent, ExpressionEvaluator,
};
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernel, HttpKernelInterface, Options};
use symfony_event_dispatcher::{
    Callable, EventDispatcher, EventDispatcherInterface as _, Listener,
};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};

use crate::event_fixtures::{MAIN_REQUEST, kernel};
use crate::http_cache::new_response;

pub const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

/// `new Response($content)`.
pub fn response(content: impl AsRef<str>) -> ResponseHandle {
    new_response(content.as_ref(), 200, &[])
}

/// A controller that answers with the response that `f` gives.
pub fn responding(
    f: impl Fn(&[Value]) -> Result<ResponseHandle, Throwable> + Send + Sync + 'static,
) -> Controller {
    Controller::new(move |arguments| f(arguments).map(ControllerResult::Response))
}

/// `static fn () => null`.
pub fn null_controller() -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
}

/// `Request::create($uri, $method, server: ['REMOTE_ADDR' => $ip])`.
pub fn create(uri: impl AsRef<[u8]>, method: &str, remote_addr: Option<&str>) -> RequestHandle {
    let mut server = PhpArray::new();
    if let Some(ip) = remote_addr {
        server.insert("REMOTE_ADDR", Value::string(ip));
    }
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from(method)),
                server,
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

/// `$request->attributes->set($name, $value)`.
pub fn set_attribute(request: &RequestHandle, name: &str, value: Value) {
    request.with_mut(|r| r.attributes_mut().set(name, value));
}

/// `Request::create($uri)` with `$controller` as its `_controller`.
pub fn request_to(uri: &str, controller: Controller) -> RequestHandle {
    let request = create(uri, "GET", Some("1.2.3.4"));
    set_controller(&request, controller);
    request
}

/// `$request->attributes->set('_controller', $controller)`.
pub fn set_controller(request: &RequestHandle, controller: Controller) {
    set_attribute(
        request,
        "_controller",
        Value::new_object(ClosureObject::anonymous(controller, Vec::<String>::new())),
    );
}

/// `new HttpKernel($dispatcher, new ControllerResolver(), $requestStack,
/// new ArgumentResolver(null, $resolvers))`.
pub fn make_http_kernel(
    dispatcher: Arc<EventDispatcher>,
    request_stack: Option<RequestStack>,
    resolvers: Vec<Arc<dyn ValueResolverInterface>>,
) -> Arc<HttpKernel> {
    HttpKernel::new(
        dispatcher,
        Arc::new(ControllerResolver::new(
            Arc::new(ClassRegistry::new()),
            None,
        )),
        Options {
            request_stack,
            argument_resolver: Arc::new(ArgumentResolver::new(
                None,
                resolvers.into_iter().map(|r| (None, r)).collect(),
                None,
            )),
            handle_all_throwables: false,
        },
    )
}

/// `new ControllerAttributeEvent($attribute, new ControllerArgumentsEvent(
/// $kernel, $controller, $arguments, $request, null), $expressionLanguage)`.
pub fn arguments_event(
    attribute: Value,
    controller: Controller,
    arguments: Vec<Value>,
    request: &RequestHandle,
    expression_language: Option<Arc<dyn ExpressionEvaluator>>,
) -> ControllerAttributeEvent {
    with_language(
        ControllerAttributeEvent::new(
            attribute,
            AttributeKernelEvent::ControllerArguments(ControllerArgumentsEvent::with_controller(
                kernel(),
                controller,
                arguments,
                request.clone(),
                None,
            )),
        ),
        expression_language,
    )
}

/// `new ControllerAttributeEvent($attribute, new ControllerEvent($kernel,
/// $controller, $request, null), $expressionLanguage)`.
pub fn controller_event(
    attribute: Value,
    controller: Controller,
    request: &RequestHandle,
    expression_language: Option<Arc<dyn ExpressionEvaluator>>,
) -> ControllerAttributeEvent {
    with_language(
        ControllerAttributeEvent::new(
            attribute,
            AttributeKernelEvent::Controller(ControllerEvent::new(
                kernel(),
                controller,
                request.clone(),
                None,
            )),
        ),
        expression_language,
    )
}

fn with_language(
    event: ControllerAttributeEvent,
    expression_language: Option<Arc<dyn ExpressionEvaluator>>,
) -> ControllerAttributeEvent {
    match expression_language {
        Some(language) => event.with_expression_language(language),
        None => event,
    }
}

/// The subscriptions (event, method, priority) that the listener's
/// `getSubscribedEvents()` gives in a process that has not loaded
/// `ControllerAttributesListener`: PHPUnit runs these tests in a separate
/// process, and other tests of this one load it.
pub fn subscribe_unloaded(
    dispatcher: &EventDispatcher,
    listener: &Arc<dyn Callable>,
    subscriptions: &[(&str, &'static str, i64)],
) {
    for &(event, method, priority) in subscriptions {
        let listener = Arc::clone(listener);
        dispatcher
            .add_listener(
                event,
                Listener::closure(move |event, name, dispatcher| {
                    listener.call(method, event, name, dispatcher)
                }),
                priority,
            )
            .unwrap();
    }
}

/// `$kernel->handle($request, $type, false)`.
pub fn handle(
    kernel: &HttpKernel,
    request: &RequestHandle,
    request_type: i64,
) -> Result<ResponseHandle, Throwable> {
    kernel.handle(request, request_type, false)
}

/// `$kernel->handle($request)`.
pub fn handle_main(kernel: &HttpKernel, request: &RequestHandle) -> ResponseHandle {
    kernel.handle(request, MAIN_REQUEST, true).unwrap()
}

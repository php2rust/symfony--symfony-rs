//! Upstream: symfony/messenger Tests/Middleware/RouterContextMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, PhpString, Value, php_array};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::thrown;
use php2rs_rustfony_messenger::middleware::{
    Middleware, MiddlewareInterface, RouterContextMiddleware, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{ConsumedByWorkerStamp, RouterContextStamp, Stamp};
use php2rs_rustfony_messenger::transport::serialization::classes;
use symfony_routing::request_context::{RequestContext, RequestContextAwareInterface};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{ReferenceType, UrlGenerator, UrlGeneratorInterface as _};

use crate::support::{CallbackMiddleware, assert_unserializable, get_stack_mock, std_class};

/// `createMock(RequestContextAwareInterface::class)`: `getContext()`
/// gives `context`, and counts its calls.
struct MockRouter {
    context: Handle<RequestContext>,
    calls: AtomicUsize,
}

impl MockRouter {
    fn new(context: &Handle<RequestContext>) -> Arc<Self> {
        Arc::new(Self {
            context: context.clone(),
            calls: AtomicUsize::new(0),
        })
    }
}

impl RequestContextAwareInterface for MockRouter {
    fn get_context(&self) -> Handle<RequestContext> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.context.clone()
    }
}

/// `new RequestContext($baseUrl, $method, $host)`.
fn request_context(base_url: &str, method: &str, host: &str) -> Handle<RequestContext> {
    Handle::new(RequestContext::new(
        base_url, method, host, "http", 80, 443, "/", "", None,
    ))
}

/// An object that `__toString()` gives `42` for.
#[derive(Debug)]
struct TenantId;

impl PhpObject for TenantId {
    fn class(&self) -> &'static str {
        "Stringable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("42"))
    }
}

fn parameters(context: &Handle<RequestContext>) -> PhpArray {
    context.with(|context| context.parameters().clone())
}

fn parameter(context: &Handle<RequestContext>, name: &str) -> Option<Value> {
    context.with(|context| context.parameter(name.as_bytes()).cloned())
}

/// `new RouterContextStamp('', 'GET', 'symfony.com', 'https', 80, 443, '/', '')`.
fn symfony_com() -> RouterContextStamp {
    RouterContextStamp::new("", "GET", "symfony.com", "https", 80, 443, "/", "")
}

fn received_with(stamp: RouterContextStamp) -> Envelope {
    let stamps: Vec<Stamp> = vec![Arc::new(ConsumedByWorkerStamp::new()), Arc::new(stamp)];
    Envelope::new(std_class(), stamps)
}

/// `new StackMiddleware($next)`.
fn stack_of(next: &Arc<CallbackMiddleware>) -> StackMiddleware {
    StackMiddleware::of(Arc::clone(next) as Middleware)
}

#[test]
fn testMiddlewareStoreContext() {
    let context = request_context("/", "GET", "symfony.com");
    context.with_mut(|context| {
        context.set_parameters(php_array![
            "_locale" => "ar",
            "tenant" => "Tunisia",
            "enabled" => true,
            "optional" => Value::Null,
            "tenant_id" => Value::Object(Arc::new(TenantId)),
            "_functions" => Value::Object(std_class()),
        ]);
    });

    let router = MockRouter::new(&context);

    let middleware = RouterContextMiddleware::new(Arc::clone(&router) as _);

    let envelope = Envelope::new(std_class(), Vec::new());
    let (stack, _) = get_stack_mock(true);
    let envelope = middleware.handle(envelope, &*stack).unwrap();

    assert_eq!(1, router.calls.load(Ordering::SeqCst));
    let stamp = envelope
        .last_of::<RouterContextStamp>(RouterContextStamp::CLASS)
        .unwrap();
    assert_eq!("symfony.com", stamp.get_host());
    let expected = php_array![
        "_locale" => "ar",
        "tenant" => "Tunisia",
        "enabled" => true,
        "optional" => Value::Null,
        "tenant_id" => "42",
    ];
    assert_eq!(&expected, stamp.get_parameters());
    let unserialized = assert_unserializable(stamp);
    let unserialized: &RouterContextStamp = unserialized.downcast_ref().unwrap();
    assert_eq!(&expected, unserialized.get_parameters());
}

#[test]
fn testMiddlewareRestoreContext() {
    let context = request_context("", "POST", "github.com");
    let functions = std_class();
    let worker_parameters = php_array![
        "_locale" => "fr",
        "_functions" => Value::Object(Arc::clone(&functions)),
        "worker_only" => 123,
    ];
    context.with_mut(|context| {
        context.set_parameters(worker_parameters.clone());
    });
    let router = MockRouter::new(&context);

    let middleware = RouterContextMiddleware::new(Arc::clone(&router) as _);
    let envelope = received_with(
        symfony_com().with_parameters(php_array!["_locale" => "ar", "tenant" => "Tunisia"]),
    );

    let seen = context.clone();
    let next_middleware = CallbackMiddleware::new(move |envelope, _| {
        assert_eq!(
            b"symfony.com",
            seen.with(|c| c.host().as_bytes().to_vec()).as_slice()
        );
        assert_eq!(Some(Value::from("ar")), parameter(&seen, "_locale"));
        assert_eq!(Some(Value::from("Tunisia")), parameter(&seen, "tenant"));
        assert_eq!(Some(Value::Int(123)), parameter(&seen, "worker_only"));
        let functions = parameter(&seen, "_functions").unwrap();
        assert_eq!("stdClass", functions.as_object().unwrap().class());

        Ok(envelope)
    });

    middleware
        .handle(envelope, &stack_of(&next_middleware))
        .unwrap();

    assert_eq!(1, router.calls.load(Ordering::SeqCst));
    assert_eq!(1, next_middleware.calls());
    assert_eq!(
        b"github.com",
        context.with(|c| c.host().as_bytes().to_vec()).as_slice()
    );
    assert!(Value::Array(worker_parameters).identical(&Value::Array(parameters(&context))));
    assert_eq!(None, parameter(&context, "tenant"));
}

#[test]
fn testLocalizedUrlsAreGeneratedInTheOriginalLocaleOnWorkers() {
    let dispatch_context = request_context("", "GET", "example.com");
    dispatch_context.with_mut(|context| {
        context.set_parameter(b"_locale", Value::from("ar"));
    });

    let middleware = RouterContextMiddleware::new(MockRouter::new(&dispatch_context));
    let (stack, _) = get_stack_mock(true);
    let envelope = middleware
        .handle(Envelope::new(std_class(), vec![]), &*stack)
        .unwrap();

    // Simulate deserializing the message on another worker with a different locale.
    let worker_context = request_context("", "GET", "localhost");
    worker_context.with_mut(|context| {
        context.set_parameter(b"_locale", Value::from("fr"));
    });

    let mut routes = RouteCollection::new();
    let route = Route::new("/{_locale}/reset-password/{token}").unwrap();
    routes.add("reset_password", route, 0);
    let generator_context = worker_context.clone();
    let generate = move || {
        let context = generator_context.with(RequestContext::clone);
        UrlGenerator::new(routes.clone(), context, None, None)
            .generate(
                b"reset_password",
                php_array!["token" => "abc"],
                ReferenceType::AbsolutePath,
            )
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };

    let generate_next = generate.clone();
    let next = CallbackMiddleware::new(move |envelope, _| {
        assert_eq!("/ar/reset-password/abc", generate_next());

        Ok(envelope)
    });

    RouterContextMiddleware::new(MockRouter::new(&worker_context))
        .handle(
            envelope.with_stamp(ConsumedByWorkerStamp::new()),
            &stack_of(&next),
        )
        .unwrap();

    assert_eq!(1, next.calls());
    assert_eq!("/fr/reset-password/abc", generate());
}

#[test]
fn testMiddlewareRestoresParametersAfterException() {
    let context = request_context("", "GET", "localhost");
    let worker_parameters = php_array!["_locale" => "fr", "worker_only" => true];
    context.with_mut(|context| {
        context.set_parameters(worker_parameters.clone());
    });

    let envelope = received_with(symfony_com().with_parameters(php_array!["_locale" => "ar"]));

    let seen = context.clone();
    let next = CallbackMiddleware::new(move |_, _| {
        assert_eq!(Some(Value::from("ar")), parameter(&seen, "_locale"));
        assert_eq!(Some(Value::Bool(true)), parameter(&seen, "worker_only"));

        Err(thrown("RuntimeException", "Handler failed."))
    });

    let error = RouterContextMiddleware::new(MockRouter::new(&context))
        .handle(envelope, &stack_of(&next))
        .unwrap_err();

    assert_eq!("RuntimeException", error.class());
    assert_eq!("Handler failed.", error.message().to_string_lossy());
    assert_eq!(worker_parameters, parameters(&context));
    assert_eq!(
        b"localhost",
        context.with(|c| c.host().as_bytes().to_vec()).as_slice()
    );
}

#[test]
fn testOldStampDoesNotClearWorkerParameters() {
    let context = request_context("", "POST", "localhost");
    context.with_mut(|context| {
        context.set_parameter(b"_locale", Value::from("ar"));
    });

    // A stamp serialized before the parameters property existed
    let property = format!("\0{}\0parameters", RouterContextStamp::CLASS);
    let property = format!("s:{}:\"{property}\";a:0:{{}}", property.len());
    let serialized = serialize(&Value::Object(Arc::new(symfony_com())));
    let serialized = String::from_utf8(serialized.as_bytes().to_vec())
        .unwrap()
        .replace(":9:{", ":8:{")
        .replace(&property, "");
    assert!(!serialized.contains("parameters"));
    let stamp = classes::unserialize(serialized.as_bytes())
        .unwrap()
        .unwrap();
    let stamp: &RouterContextStamp = stamp.as_object().unwrap().downcast_ref().unwrap();

    let envelope = received_with(stamp.clone());

    let seen = context.clone();
    let next = CallbackMiddleware::new(move |envelope, _| {
        assert_eq!(Some(Value::from("ar")), parameter(&seen, "_locale"));

        Ok(envelope)
    });

    RouterContextMiddleware::new(MockRouter::new(&context))
        .handle(envelope, &stack_of(&next))
        .unwrap();
    assert_eq!(1, next.calls());
    assert_eq!(Some(Value::from("ar")), parameter(&context, "_locale"));
}

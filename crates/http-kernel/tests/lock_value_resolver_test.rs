//! Port of LockValueResolverTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/LockValueResolverTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_http_kernel::argument_resolver::{ArgumentResolver, ValueResolverInterface};
use php2rs_rustfony_http_kernel::controller::{Controller, Parameter, ResponseHandle};
use php2rs_rustfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use php2rs_rustfony_http_kernel::exception::{Throwable, instance_of, message_of};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernel, KernelEvents};
use php2rs_rustfony_http_kernel::lock_attribute::Lock;
use php2rs_rustfony_http_kernel::lock_attribute_listener::LockAttributeListener;
use php2rs_rustfony_http_kernel::lock_value_resolver::LockValueResolver;
use php2rs_rustfony_http_kernel::request_lock::{
    LOCK_INTERFACE, LockFactories, LockObject, RequestLock, SHARED_LOCK_INTERFACE,
};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_lock::store::in_memory_store::InMemoryStore;

use crate::attribute_kernel::{
    SUB_REQUEST, handle, make_http_kernel, request_to, responding, response, set_attribute,
};
use crate::event_fixtures::MAIN_REQUEST;
use crate::http_cache::content;
use crate::lock_attribute_listener_test::{KeepingFactory, is_locked};

type Store = Arc<InMemoryStore>;
type Noted = Arc<Mutex<Option<bool>>>;

fn make_kernel(store: &Store) -> Arc<HttpKernel> {
    let request_stack = RequestStack::default();
    let listener = LockAttributeListener::new(
        Arc::new(LockFactories(vec![(
            "default".to_owned(),
            Arc::new(KeepingFactory(store.clone())),
        )])),
        request_stack.clone(),
        None,
    );
    let resolver = Arc::new(LockValueResolver::new(listener.clone()));

    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(
            ControllerAttributesListener::with_expression_language(
                [
                    KernelEvents::CONTROLLER,
                    KernelEvents::CONTROLLER_ARGUMENTS,
                    KernelEvents::RESPONSE,
                    KernelEvents::EXCEPTION,
                    KernelEvents::FINISH_REQUEST,
                ]
                .map(|event| (event.to_owned(), vec![Lock::CLASS.to_owned()]))
                .to_vec(),
                Some(Arc::new(ExpressionLanguage::new())),
            ),
        ))
        .unwrap();
    dispatcher.add_subscriber(Arc::new(listener)).unwrap();
    dispatcher.add_subscriber(resolver.clone()).unwrap();

    let mut resolvers: Vec<Arc<dyn ValueResolverInterface>> = vec![resolver];
    resolvers.extend(ArgumentResolver::get_default_argument_value_resolvers());
    make_http_kernel(dispatcher, Some(request_stack), resolvers)
}

/// `#[$attributes] function (string $id, LockInterface $lock)`: the lock
/// parameter is the last one.
fn controller(
    attributes: impl IntoIterator<Item = Lock>,
    with_id: bool,
    lock: Parameter,
    f: impl Fn(Option<&Arc<dyn RequestLock>>) -> Result<ResponseHandle, Throwable>
    + Send
    + Sync
    + 'static,
) -> Controller {
    let id = with_id.then(|| Parameter::new("id").typed("string"));
    responding(move |arguments| f(LockObject::of(arguments.last().unwrap())))
        .with_parameters(id.into_iter().chain([lock]))
        .with_attributes(attributes.into_iter().map(Lock::object))
}

fn not_nullable() -> Parameter {
    Parameter::new("lock").typed(LOCK_INTERFACE)
}

fn nullable() -> Parameter {
    not_nullable().nullable()
}

fn lock(key: &str) -> Lock {
    Lock::new(Value::string(key))
}

fn lock_id() -> Lock {
    Lock::new(Expression::object("args[\"id\"]"))
}

fn request_with_id(uri: &str, id: &str, controller: Controller) -> RequestHandle {
    let request = request_to(uri, controller);
    set_attribute(&request, "id", Value::string(id));
    request
}

fn note(noted: &Noted, value: bool) {
    *noted.lock().unwrap() = Some(value);
}

fn noted(noted: &Noted) -> Option<bool> {
    *noted.lock().unwrap()
}

/// Handles a request with `attributes` whose controller has a lock
/// argument: whether that lock is acquired and `key` is locked meanwhile.
fn locked_in_controller(
    attributes: impl IntoIterator<Item = Lock>,
    id: Option<&str>,
    key: &'static str,
) {
    let store = Store::default();
    let locked = Noted::default();
    let (s, l) = (store.clone(), locked.clone());
    let controller = controller(attributes, id.is_some(), not_nullable(), move |lock| {
        note(&l, lock.unwrap().is_acquired()? && is_locked(&s, key));
        Ok(response(""))
    });
    let request = match id {
        Some(id) => request_with_id("/", id, controller),
        None => request_to("/", controller),
    };

    handle(&make_kernel(&store), &request, MAIN_REQUEST).unwrap();

    assert_eq!(Some(true), noted(&locked));
    assert!(!is_locked(&store, key));
}

#[test]
fn testKernelResolvesTheLockArgument() {
    locked_in_controller([lock("foo")], None, "foo");
}

#[test]
fn testControllerCanReleaseTheLockArgumentEarly() {
    let store = Store::default();
    let locked_after_release = Noted::default();
    let (s, l) = (store.clone(), locked_after_release.clone());
    let request = request_to(
        "/",
        controller(
            [lock("foo")],
            false,
            Parameter::new("lock").typed(SHARED_LOCK_INTERFACE),
            move |lock| {
                lock.unwrap().release()?;
                note(&l, is_locked(&s, "foo"));
                Ok(response(""))
            },
        ),
    );

    handle(&make_kernel(&store), &request, MAIN_REQUEST).unwrap();

    assert_eq!(Some(false), noted(&locked_after_release));
    assert!(!is_locked(&store, "foo"));
}

#[test]
fn testSubRequestAcquiresAgainTheLockReleasedEarlyByItsMainRequest() {
    let store = Store::default();
    let kernel = make_kernel(&store);
    let (locked_in_fragment, locked_after_fragment) = (Noted::default(), Noted::default());
    let (s, l) = (store.clone(), locked_in_fragment.clone());
    let fragment = request_to(
        "/fragment",
        responding(move |_| {
            note(&l, is_locked(&s, "foo"));
            Ok(response(""))
        })
        .with_attributes([lock("foo").object()]),
    );
    let (s, l, k) = (store.clone(), locked_after_fragment.clone(), kernel.clone());
    let request = request_to(
        "/",
        controller([lock("foo")], false, not_nullable(), move |lock| {
            lock.unwrap().release()?;
            handle(&k, &fragment, SUB_REQUEST)?;
            note(&l, is_locked(&s, "foo"));
            Ok(response(""))
        }),
    );

    handle(&kernel, &request, MAIN_REQUEST).unwrap();

    assert_eq!(Some(true), noted(&locked_in_fragment));
    assert_eq!(Some(false), noted(&locked_after_fragment));
    assert!(!is_locked(&store, "foo"));
}

#[test]
fn testKernelResolvesTheLockArgumentOnceTheLockWhoseKeyReadsTheArgumentsIsAcquired() {
    let attribute = Lock::new(Expression::object("\"order-\" ~ args[\"id\"]"));
    locked_in_controller([attribute], Some("42"), "order-42");
}

#[test]
fn testKernelResolvesTheLockArgumentOnceAllTheLockAttributesAreHandled() {
    locked_in_controller(
        [lock("foo").with_methods(&["POST"]), lock_id()],
        Some("bar"),
        "bar",
    );
}

/// `new Response(get_debug_type($lock))`.
#[expect(clippy::unnecessary_wraps, reason = "a controller can throw")]
fn debug_type(lock: Option<&Arc<dyn RequestLock>>) -> Result<ResponseHandle, Throwable> {
    Ok(response(lock.map_or("null", |lock| lock.class())))
}

fn no_lock(lock: Parameter) -> Controller {
    controller([], false, lock, debug_type)
}

fn method_not_locked(parameter: Parameter) -> Controller {
    controller(
        [lock("foo").with_methods(&["POST"])],
        false,
        parameter,
        debug_type,
    )
}

fn method_not_locked_key_reading_the_arguments(parameter: Parameter) -> Controller {
    controller(
        [lock_id().with_methods(&["POST"])],
        true,
        parameter,
        debug_type,
    )
}

#[rstest]
#[case::no_lock(no_lock)]
#[case::method_not_locked(method_not_locked)]
#[case::method_not_locked_key_reading_the_arguments(method_not_locked_key_reading_the_arguments)]
fn testNullableLockArgumentIsNullWhenTheRequestHasNoLockOfItsOwn(
    #[case] controller: fn(Parameter) -> Controller,
) {
    let request = request_with_id("/", "42", controller(nullable()));

    let response = handle(&make_kernel(&Store::default()), &request, MAIN_REQUEST).unwrap();

    assert_eq!(Some("null"), content(&response).as_deref());
}

#[rstest]
#[case::no_lock(no_lock)]
#[case::method_not_locked(method_not_locked)]
#[case::method_not_locked_key_reading_the_arguments(method_not_locked_key_reading_the_arguments)]
fn testLockArgumentThrowsWhenTheRequestHasNoLockOfItsOwn(
    #[case] controller: fn(Parameter) -> Controller,
) {
    let request = request_with_id("/", "42", controller(not_nullable()));

    let e = handle(&make_kernel(&Store::default()), &request, MAIN_REQUEST).unwrap_err();

    assert_logic_exception(&e, "no lock is acquired by the request");
}

fn assert_logic_exception(e: &Throwable, message: &str) {
    assert!(instance_of(&**e, "LogicException"));
    let text = message_of(&**e).to_string_lossy().into_owned();
    assert!(text.contains(message), "{text}");
}

fn literal_key(parameter: Parameter) -> Controller {
    controller([lock("foo")], false, parameter, debug_type)
}

fn key_reading_the_arguments(parameter: Parameter) -> Controller {
    controller([lock_id()], true, parameter, debug_type)
}

/// The main request locks `foo` and forwards to the fragment.
fn forward(store: &Store, fragment: Controller) -> Result<ResponseHandle, Throwable> {
    let kernel = make_kernel(store);
    let fragment = request_with_id("/fragment", "foo", fragment);
    let k = kernel.clone();
    let request = request_to(
        "/",
        responding(move |_| handle(&k, &fragment, SUB_REQUEST))
            .with_attributes([lock("foo").object()]),
    );
    handle(&kernel, &request, MAIN_REQUEST)
}

#[rstest]
#[case::literal_key(literal_key)]
#[case::key_reading_the_arguments(key_reading_the_arguments)]
fn testNullableLockArgumentOfASubRequestIsNullWhenItReusesTheLockOfItsMainRequest(
    #[case] controller: fn(Parameter) -> Controller,
) {
    let store = Store::default();
    let response = forward(&store, controller(nullable())).unwrap();

    assert_eq!(Some("null"), content(&response).as_deref());
    assert!(!is_locked(&store, "foo"));
}

#[rstest]
#[case::literal_key(literal_key)]
#[case::key_reading_the_arguments(key_reading_the_arguments)]
fn testLockArgumentOfASubRequestThrowsWhenItReusesTheLockOfItsMainRequest(
    #[case] controller: fn(Parameter) -> Controller,
) {
    let store = Store::default();
    let e = forward(&store, controller(not_nullable())).unwrap_err();

    assert_logic_exception(&e, "the lock is held by a parent request");
    assert!(!is_locked(&store, "foo"));
}

#[test]
fn testLockArgumentThrowsWhenSeveralLocksAreAcquiredByTheRequest() {
    let store = Store::default();
    let request = request_to(
        "/",
        controller([lock("foo"), lock("bar")], false, nullable(), debug_type),
    );

    let e = handle(&make_kernel(&store), &request, MAIN_REQUEST).unwrap_err();

    assert_logic_exception(&e, "several locks are acquired by the request");
    assert!(!is_locked(&store, "foo"));
    assert!(!is_locked(&store, "bar"));
}

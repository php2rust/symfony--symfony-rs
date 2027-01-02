//! Port of LockAttributeListenerTest.php and LockTest.php. The mocks of
//! `SharedLockInterface` and `LockFactory` are Rust implementations that
//! answer as the PHPUnit mocks are configured and record their calls.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/LockAttributeListenerTest.php Tests/Attribute/LockTest.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::{Closure, StringableObject};
use php2rs_compatibility_tools::value::{Handle, Value, php_array};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller::{Controller, Parameter, ResponseHandle, as_request};
use php2rs_rustfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use php2rs_rustfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::event::{
    ExceptionEvent, ExpressionEvaluator, FinishRequestEvent, ResponseEvent,
};
use php2rs_rustfony_http_kernel::exception::{
    HttpException, PhpClass, PhpException, Throwable, instance_of, message_of,
};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernel, KernelEvents};
use php2rs_rustfony_http_kernel::lock_attribute::Lock;
use php2rs_rustfony_http_kernel::lock_attribute_listener::LockAttributeListener;
use php2rs_rustfony_http_kernel::request_lock::{
    LOCK_CONFLICTED_EXCEPTION, LockFactories, RequestLock, RequestLockFactory, lock_conflicted,
};
use rstest::rstest;
use symfony_event_dispatcher::{Callable, EventDispatcher, EventDispatcherInterface as _};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::streamed_response::{self, Callback, CallbackOrChunks, Stream};
use symfony_lock::lock_factory::LockFactory;
use symfony_lock::store::in_memory_store::InMemoryStore;

use crate::attribute_kernel::{
    SUB_REQUEST, arguments_event, controller_event, create, handle, handle_main, make_http_kernel,
    null_controller, request_to, responding, response, set_attribute, set_controller,
    subscribe_unloaded,
};
use crate::event_fixtures::{MAIN_REQUEST, kernel};
use crate::http_cache::content;

const EXTENDED_LOCK: &str = "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ExtendedLock";
const CONCURRENT_REQUEST: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\ConcurrentRequestHttpException";

type Factories = Vec<(&'static str, Arc<dyn RequestLockFactory>)>;

/// The locks of this factory are not released on destruction, so that
/// tests fail when the listener does not release them.
pub(crate) struct KeepingFactory(pub Arc<InMemoryStore>);

impl RequestLockFactory for KeepingFactory {
    fn create_lock(&self, resource: &str, ttl: Option<f64>) -> Arc<dyn RequestLock> {
        Arc::new(LockFactory::new(self.0.clone()).create_lock(resource, ttl, false))
    }
}

/// `!(new LockFactory($store)->createLock($key))->acquire()`.
pub(crate) fn is_locked(store: &Arc<InMemoryStore>, key: &str) -> bool {
    let lock = LockFactory::new(store.clone()).create_lock(key, Some(300.0), true);
    if !lock.acquire(false).unwrap() {
        return true;
    }
    lock.release().unwrap();
    false
}

/// `setUp()`: the test's store and request stack.
#[derive(Clone, Default)]
struct Test {
    store: Arc<InMemoryStore>,
    request_stack: RequestStack,
}

impl Test {
    fn make_listener(&self) -> LockAttributeListener {
        self.make_listener_with(vec![(
            "default",
            Arc::new(KeepingFactory(self.store.clone())),
        )])
    }

    fn make_listener_with(&self, factories: Factories) -> LockAttributeListener {
        let factories = factories
            .into_iter()
            .map(|(name, factory)| (name.to_owned(), factory))
            .collect();
        LockAttributeListener::new(
            Arc::new(LockFactories(factories)),
            self.request_stack.clone(),
            None,
        )
    }

    fn make_kernel(&self, resolver: Option<Arc<dyn ValueResolverInterface>>) -> Arc<HttpKernel> {
        let dispatcher = Arc::new(EventDispatcher::new());
        dispatcher
            .add_subscriber(Arc::new(ControllerAttributesListener::new(
                [
                    KernelEvents::CONTROLLER,
                    KernelEvents::CONTROLLER_ARGUMENTS,
                    KernelEvents::RESPONSE,
                    KernelEvents::EXCEPTION,
                    KernelEvents::FINISH_REQUEST,
                ]
                .map(|event| (event.to_owned(), vec![Lock::CLASS.to_owned()]))
                .to_vec(),
            )))
            .unwrap();
        dispatcher
            .add_subscriber(Arc::new(self.make_listener()))
            .unwrap();
        make_http_kernel(
            dispatcher,
            Some(self.request_stack.clone()),
            resolver.into_iter().collect(),
        )
    }

    /// The kernel of a process without `ControllerAttributesListener`.
    fn make_kernel_without_attributes_listener(&self) -> Arc<HttpKernel> {
        let dispatcher = Arc::new(EventDispatcher::new());
        let listener: Arc<dyn Callable> = Arc::new(self.make_listener());
        subscribe_unloaded(
            &dispatcher,
            &listener,
            &[
                (KernelEvents::CONTROLLER, "onKernelController", -10000),
                (
                    KernelEvents::CONTROLLER_ARGUMENTS,
                    "onKernelController",
                    -10000,
                ),
                (KernelEvents::RESPONSE, "releaseLocks", 10000),
                (KernelEvents::EXCEPTION, "releaseLocks", 10000),
                (KernelEvents::FINISH_REQUEST, "releaseLocks", 10000),
            ],
        );
        make_http_kernel(dispatcher, Some(self.request_stack.clone()), Vec::new())
    }

    fn is_write_locked(&self, key: &str) -> bool {
        let lock = LockFactory::new(self.store.clone()).create_lock(key, Some(300.0), true);
        if !lock.acquire_read(false).unwrap() {
            return true;
        }
        lock.release().unwrap();
        false
    }

    fn is_locked(&self, key: &str) -> bool {
        is_locked(&self.store, key)
    }

    /// A controller that notes whether `key` is locked while it runs.
    fn noting(&self, key: &'static str) -> (Controller, Noted) {
        let noted = Noted::default();
        let (test, note) = (self.clone(), noted.clone());
        let controller = responding(move |_| {
            note.set(test.is_locked(key));
            Ok(response(""))
        });
        (controller, noted)
    }
}

/// `?bool $locked = null`, set by a controller or a callback.
#[derive(Clone, Default)]
struct Noted(Arc<Mutex<Option<bool>>>);

impl Noted {
    fn set(&self, value: bool) {
        *self.0.lock().unwrap() = Some(value);
    }

    fn get(&self) -> Option<bool> {
        *self.0.lock().unwrap()
    }
}

/// `$this->createMock(SharedLockInterface::class)`.
struct MockLock {
    is_acquired: bool,
    acquire: Result<bool, Throwable>,
    calls: Mutex<Vec<String>>,
}

impl MockLock {
    fn new(is_acquired: bool, acquire: Result<bool, Throwable>) -> Arc<Self> {
        Arc::new(Self {
            is_acquired,
            acquire,
            calls: Mutex::default(),
        })
    }

    fn call(&self, call: impl Into<String>) {
        self.calls.lock().unwrap().push(call.into());
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl RequestLock for MockLock {
    fn acquire(&self, blocking: bool) -> Result<bool, Throwable> {
        self.call(format!("acquire({blocking})"));
        self.acquire.clone()
    }

    fn acquire_read(&self, blocking: bool) -> Result<bool, Throwable> {
        self.call(format!("acquireRead({blocking})"));
        Ok(true)
    }

    fn refresh(&self, _: Option<f64>) -> Result<(), Throwable> {
        self.call("refresh()");
        Ok(())
    }

    fn is_acquired(&self) -> Result<bool, Throwable> {
        Ok(self.is_acquired)
    }

    fn release(&self) -> Result<(), Throwable> {
        self.call("release()");
        Ok(())
    }

    fn is_expired(&self) -> bool {
        false
    }

    fn get_remaining_lifetime(&self) -> Option<f64> {
        None
    }
}

/// `$this->createMock(LockFactory::class)`: gives the locks in turn, the
/// last one again and again.
struct MockFactory {
    locks: Mutex<VecDeque<Arc<MockLock>>>,
    calls: Mutex<Vec<(String, Option<f64>)>>,
}

impl MockFactory {
    fn new(locks: impl IntoIterator<Item = Arc<MockLock>>) -> Arc<Self> {
        Arc::new(Self {
            locks: Mutex::new(locks.into_iter().collect()),
            calls: Mutex::default(),
        })
    }

    fn calls(&self) -> Vec<(String, Option<f64>)> {
        self.calls.lock().unwrap().clone()
    }
}

impl RequestLockFactory for MockFactory {
    fn create_lock(&self, resource: &str, ttl: Option<f64>) -> Arc<dyn RequestLock> {
        self.calls.lock().unwrap().push((resource.to_owned(), ttl));
        let mut locks = self.locks.lock().unwrap();
        let lock = locks.pop_front().expect("no lock is configured");
        if locks.is_empty() {
            locks.push_back(lock.clone());
        }
        lock
    }
}

fn make_event(attribute: Lock, request: &RequestHandle) -> ControllerAttributeEvent {
    arguments_event(
        attribute.object(),
        null_controller(),
        Vec::new(),
        request,
        None,
    )
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the events take an optional language"
)]
fn language() -> Option<Arc<dyn ExpressionEvaluator>> {
    Some(Arc::new(ExpressionLanguage::new()))
}

fn release_response(request: &RequestHandle) -> AttributeKernelEvent {
    release_with(request, MAIN_REQUEST, response(""))
}

fn release_sub_request(request: &RequestHandle) -> AttributeKernelEvent {
    release_with(request, SUB_REQUEST, response(""))
}

fn release_with(
    request: &RequestHandle,
    request_type: i64,
    response: ResponseHandle,
) -> AttributeKernelEvent {
    AttributeKernelEvent::Response(ResponseEvent::new(
        kernel(),
        request.clone(),
        request_type,
        response,
        None,
    ))
}

fn release_exception(request: &RequestHandle) -> AttributeKernelEvent {
    AttributeKernelEvent::Exception(ExceptionEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        runtime_exception(""),
        false,
        None,
    ))
}

fn release_finish_request(request: &RequestHandle) -> AttributeKernelEvent {
    AttributeKernelEvent::FinishRequest(FinishRequestEvent::new(
        kernel(),
        request.clone(),
        Some(MAIN_REQUEST),
        None,
    ))
}

fn runtime_exception(message: &str) -> Throwable {
    PhpException::new(PhpClass::RuntimeException, message).throwable()
}

/// `new StreamedResponse($callback)`.
fn streamed(
    callback: impl Fn() -> Result<(), Throwable> + Send + Sync + 'static,
) -> ResponseHandle {
    streamed_by(Arc::new(callback))
}

fn streamed_by(callback: Callback) -> ResponseHandle {
    Handle::new(
        streamed_response::new(
            CallbackOrChunks::Callback(callback),
            200,
            ResponseHeaderBag::new(Vec::<(&str, HeaderValues)>::new()).unwrap(),
        )
        .unwrap(),
    )
}

fn send_content(response: &ResponseHandle) -> Result<(), String> {
    let callback = response
        .with(|r| r.stream().and_then(Stream::get_callback))
        .unwrap();
    callback().map_err(|e| e.to_string())
}

fn lock(key: &str) -> Lock {
    Lock::new(Value::string(key))
}

fn locked_by(attribute: Lock, controller: Controller) -> Controller {
    controller.with_attributes([attribute.object()])
}

#[test]
fn testAcquiresTheLockAndReleasesItWhenTheRequestIsFinished() {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/import", "POST", None);

    listener
        .on_kernel_controller_attribute(&make_event(lock("import"), &request))
        .unwrap();
    assert!(test.is_locked("import"));

    listener.release_locks(&release_response(&request)).unwrap();
    assert!(!test.is_locked("import"));
}

#[rstest]
#[case::response(release_response)]
#[case::exception(release_exception)]
#[case::finish_request(release_finish_request)]
fn testReleasesTheLockAfterTheController(
    #[case] event: fn(&RequestHandle) -> AttributeKernelEvent,
) {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &request))
        .unwrap();
    listener.release_locks(&event(&request)).unwrap();

    assert!(!test.is_locked("foo"));
}

#[test]
fn testReleasingSeveralTimesIsANoop() {
    let test = Test::default();
    let listener = test.make_listener();
    let first = create("/", "GET", None);
    let second = create("/", "GET", None);

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &first))
        .unwrap();
    listener.release_locks(&release_exception(&first)).unwrap();
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &second))
        .unwrap();
    listener.release_locks(&release_response(&first)).unwrap();
    listener
        .release_locks(&release_finish_request(&first))
        .unwrap();

    assert!(test.is_locked("foo"));
}

#[test]
fn testStreamedResponseReleasesTheLockOnceItsContentIsSent() {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);
    let locked_while_streaming = Noted::default();
    let (t, noted) = (test.clone(), locked_while_streaming.clone());
    let response = streamed(move || {
        noted.set(t.is_locked("foo"));
        Ok(())
    });

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &request))
        .unwrap();
    listener
        .release_locks(&release_with(&request, MAIN_REQUEST, response.clone()))
        .unwrap();
    listener
        .release_locks(&release_finish_request(&request))
        .unwrap();
    assert!(test.is_locked("foo"));

    send_content(&response).unwrap();

    assert_eq!(Some(true), locked_while_streaming.get());
    assert!(!test.is_locked("foo"));
}

#[test]
fn testStreamedResponseReleasesTheLockWhenItsCallbackThrows() {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);
    let response = streamed(|| Err(runtime_exception("Streaming failed.")));

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &request))
        .unwrap();
    listener
        .release_locks(&release_with(&request, MAIN_REQUEST, response.clone()))
        .unwrap();

    assert_eq!(Err("Streaming failed.".to_owned()), send_content(&response));
    assert!(!test.is_locked("foo"));
}

#[test]
fn testKernelKeepsTheLockWhileStreamingTheResponse() {
    let test = Test::default();
    let locked_while_streaming = Noted::default();
    let (t, noted) = (test.clone(), locked_while_streaming.clone());
    let controller = responding(move |_| {
        let (t, noted) = (t.clone(), noted.clone());
        Ok(streamed(move || {
            noted.set(t.is_locked("foo"));
            Ok(())
        }))
    });
    let request = request_to("/", locked_by(lock("foo"), controller));

    let response = handle_main(&test.make_kernel(None), &request);
    assert!(test.is_locked("foo"));

    send_content(&response).unwrap();

    assert_eq!(Some(true), locked_while_streaming.get());
    assert!(!test.is_locked("foo"));
}

#[rstest]
#[case::head("HEAD", 200)]
#[case::not_modified("GET", 304)]
fn testKernelReleasesTheLockWhenTheStreamedContentIsNotSent(
    #[case] method: &str,
    #[case] status: i64,
) {
    let test = Test::default();
    let controller = responding(move |_| {
        let response = streamed(|| Ok(()));
        response
            .with_mut(|r| r.set_status_code(status, None).map(|_| ()))
            .unwrap();
        Ok(response)
    });
    let request = create("/", method, None);
    set_controller(&request, locked_by(lock("foo"), controller));

    let response = handle_main(&test.make_kernel(None), &request);
    request
        .with_mut(|request| response.with_mut(|r| r.prepare(request).map(|_| ())))
        .unwrap();
    response.with_mut(|r| r.send_content().map(|_| ())).unwrap();

    assert!(!test.is_locked("foo"));
}

#[test]
fn testKernelFragmentRenderedWhileStreamingReusesTheLock() {
    let test = Test::default();
    let kernel = test.make_kernel(None);
    let fragment = request_to(
        "/fragment",
        locked_by(lock("foo"), responding(|_| Ok(response("")))),
    );
    let k = kernel.clone();
    let controller = responding(move |_| {
        let (k, fragment) = (k.clone(), fragment.clone());
        Ok(streamed(move || {
            handle(&k, &fragment, SUB_REQUEST).map(|_| ())
        }))
    });
    let request = request_to("/", locked_by(lock("foo"), controller));

    send_content(&handle_main(&kernel, &request)).unwrap();

    assert!(!test.is_locked("foo"));
}

#[test]
fn testKernelReleasesTheLocksAcquiredWhileStreaming() {
    let test = Test::default();
    let kernel = test.make_kernel(None);
    let (controller, locked_in_fragment) = test.noting("bar");
    let fragment = request_to("/fragment", locked_by(lock("bar"), controller));
    let locked_after_fragment = Noted::default();
    let (k, t, noted) = (kernel.clone(), test.clone(), locked_after_fragment.clone());
    let controller = responding(move |_| {
        let (k, t, noted, fragment) = (k.clone(), t.clone(), noted.clone(), fragment.clone());
        Ok(streamed(move || {
            handle(&k, &fragment, SUB_REQUEST)?;
            noted.set(t.is_locked("bar"));
            Ok(())
        }))
    });
    let request = request_to("/", locked_by(lock("foo"), controller));

    send_content(&handle_main(&kernel, &request)).unwrap();

    assert_eq!(Some(true), locked_in_fragment.get());
    assert_eq!(Some(false), locked_after_fragment.get());
    assert!(!test.is_locked("foo"));
    assert!(!test.is_locked("bar"));
}

#[test]
fn testResetReleasesTheLocksOfAStreamedResponseThatWasNotSent() {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &request))
        .unwrap();
    listener
        .release_locks(&release_with(&request, MAIN_REQUEST, streamed(|| Ok(()))))
        .unwrap();
    assert!(test.is_locked("foo"));

    listener.reset().unwrap();
    assert!(!test.is_locked("foo"));

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &request))
        .unwrap();
    listener.release_locks(&release_response(&request)).unwrap();
    assert!(!test.is_locked("foo"));
}

#[test]
fn testStreamedResponseIsLeftUntouchedWhenTheRequestHoldsNoLock() {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);
    let callback: Callback = Arc::new(|| Ok(()));
    let response = streamed_by(callback.clone());

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo").with_methods(&["POST"]), &request))
        .unwrap();
    listener
        .release_locks(&release_with(&request, MAIN_REQUEST, response.clone()))
        .unwrap();

    let kept = response
        .with(|r| r.stream().and_then(Stream::get_callback))
        .unwrap();
    assert!(Arc::ptr_eq(&callback, &kept));
}

#[test]
fn testKernelReleasesTheLockWhenTheControllerThrows() {
    let test = Test::default();
    let locked_in_controller = Noted::default();
    let (t, noted) = (test.clone(), locked_in_controller.clone());
    let controller = responding(move |_| {
        noted.set(t.is_locked("foo"));
        Err(runtime_exception("Controller failed."))
    });
    let request = request_to("/", locked_by(lock("foo"), controller));

    let e = test
        .make_kernel(None)
        .handle_request(&request, MAIN_REQUEST, true)
        .unwrap_err();

    assert_eq!("Controller failed.", message_of(&*e).to_string_lossy());
    assert_eq!(Some(true), locked_in_controller.get());
    assert!(!test.is_locked("foo"));
}

#[test]
fn testKernelWithoutControllerAttributesListenerAcquiresAndReleasesTheLock() {
    let test = Test::default();
    let kernel = test.make_kernel_without_attributes_listener();
    let (controller, locked_in_controller) = test.noting("foo");
    let request = request_to("/", locked_by(lock("foo"), controller));

    handle_main(&kernel, &request);

    assert_eq!(Some(true), locked_in_controller.get());
    assert!(!test.is_locked("foo"));
}

#[test]
fn testKernelAcquiresAndReleasesTheLockOfAnAttributeExtendingLock() {
    let test = Test::default();
    let (controller, locked_in_controller) = test.noting("import");
    let request = request_to(
        "/",
        locked_by(lock("import").of_class(EXTENDED_LOCK), controller),
    );

    handle_main(&test.make_kernel(None), &request);

    assert_eq!(Some(true), locked_in_controller.get());
    assert!(!test.is_locked("import"));
}

/// The class, `$key` and `$factory` of a `ConcurrentRequestHttpException`,
/// and its previous exception.
fn concurrent_request(e: &Throwable) -> (i64, String, String, Throwable) {
    assert!(instance_of(&**e, CONCURRENT_REQUEST));
    let e = e.downcast_ref::<HttpException>().unwrap();
    let (key, factory) = e.lock().unwrap();
    (
        e.get_status_code(),
        key.to_string(),
        factory.to_string(),
        e.get_previous().unwrap().clone(),
    )
}

#[test]
fn testRejectsAConcurrentRequestWith409() {
    let test = Test::default();
    let listener = test.make_listener();
    let first = create("/", "GET", None);
    let second = create("/", "GET", None);
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &first))
        .unwrap();

    let e = listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &second))
        .unwrap_err();

    let (status, key, factory, previous) = concurrent_request(&e);
    assert_eq!(
        (409, "foo", "default"),
        (status, key.as_str(), factory.as_str())
    );
    assert!(instance_of(&*previous, LOCK_CONFLICTED_EXCEPTION));
}

#[test]
fn testKernelHandsTheConcurrentRequestToTheControllerParameterTypedToReceiveIt() {
    let test = Test::default();
    let held = LockFactory::new(test.store.clone()).create_lock("foo", Some(300.0), true);
    held.acquire(false).unwrap();

    let controller = responding(|arguments| {
        Ok(response(if arguments[0].is_null() {
            "ok"
        } else {
            "conflict"
        }))
    })
    .with_parameters([Parameter::new("exception")
        .typed(LOCK_CONFLICTED_EXCEPTION)
        .nullable()
        .with_default(Value::Null)]);
    let request = request_to("/", locked_by(lock("foo"), controller));

    let response = handle_main(&test.make_kernel(None), &request);
    assert_eq!(Some("conflict"), content(&response).as_deref());
    assert!(held.is_acquired().unwrap());
}

#[test]
fn testLockConflictedExceptionIsConvertedTo409() {
    let conflict = lock_conflicted();
    let factory = MockFactory::new([MockLock::new(false, Err(conflict.clone()))]);

    let e = Test::default()
        .make_listener_with(vec![("other", factory)])
        .on_kernel_controller_attribute(&make_event(
            lock("foo").with_factory("other").blocking(true),
            &create("/", "GET", None),
        ))
        .unwrap_err();

    let (_, key, factory, previous) = concurrent_request(&e);
    assert_eq!(("foo", "other"), (key.as_str(), factory.as_str()));
    assert!(Arc::ptr_eq(&conflict, &previous));
}

#[test]
fn testAcceptsTheNextRequestOnceTheLockIsReleased() {
    let test = Test::default();
    let listener = test.make_listener();
    let first = create("/", "GET", None);
    let second = create("/", "GET", None);

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &first))
        .unwrap();
    listener.release_locks(&release_response(&first)).unwrap();
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &second))
        .unwrap();

    assert!(test.is_locked("foo"));
}

#[test]
fn testTheSameLockIsAcquiredOnceForARequest() {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);

    for _ in 0..2 {
        listener
            .on_kernel_controller_attribute(&make_event(lock("foo"), &request))
            .unwrap();
    }
    assert!(test.is_locked("foo"));

    listener.release_locks(&release_response(&request)).unwrap();
    assert!(!test.is_locked("foo"));
}

#[test]
fn testSeveralLocksCanBeHeldByARequest() {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);

    for key in ["foo", "bar"] {
        listener
            .on_kernel_controller_attribute(&make_event(lock(key), &request))
            .unwrap();
    }
    assert!(test.is_locked("foo"));
    assert!(test.is_locked("bar"));

    listener.release_locks(&release_response(&request)).unwrap();
    assert!(!test.is_locked("foo"));
    assert!(!test.is_locked("bar"));
}

#[test]
fn testSubRequestReusesTheLockHeldByItsMainRequest() {
    let test = Test::default();
    let listener = test.make_listener();
    let main = create("/", "GET", None);
    let sub = create("/fragment", "GET", None);

    test.request_stack.push(main.clone());
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &main))
        .unwrap();
    test.request_stack.push(sub.clone());
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &sub))
        .unwrap();
    listener.release_locks(&release_sub_request(&sub)).unwrap();
    test.request_stack.pop();
    assert!(test.is_locked("foo"));

    listener.release_locks(&release_response(&main)).unwrap();
    assert!(!test.is_locked("foo"));
}

/// `$listener->onKernelControllerAttribute()` for `/` with `main`, then for
/// its sub-request `/fragment` with `sub`; the sub-request and what its
/// attribute gives.
fn main_then_sub(
    test: &Test,
    listener: &LockAttributeListener,
    main: Lock,
    sub: Lock,
) -> (RequestHandle, RequestHandle, Result<(), Throwable>) {
    let main_request = create("/", "GET", None);
    test.request_stack.push(main_request.clone());
    listener
        .on_kernel_controller_attribute(&make_event(main, &main_request))
        .unwrap();
    let sub_request = create("/fragment", "GET", None);
    test.request_stack.push(sub_request.clone());
    let result = listener.on_kernel_controller_attribute(&make_event(sub, &sub_request));
    (main_request, sub_request, result)
}

#[test]
fn testBlockingSubRequestDoesNotWaitForTheLockHeldByItsMainRequest() {
    let mock = MockLock::new(true, Ok(true));
    let test = Test::default();
    let listener = test.make_listener_with(vec![("default", MockFactory::new([mock.clone()]))]);

    let (_main, _sub, result) = main_then_sub(
        &test,
        &listener,
        lock("foo").blocking(true),
        lock("foo").blocking(true),
    );

    result.unwrap();
    assert_eq!(vec!["acquire(true)"], mock.calls());
}

#[test]
fn testLocksOfASubRequestAreReleasedAfterItsController() {
    let test = Test::default();
    let listener = test.make_listener();
    let (main, sub, result) = main_then_sub(&test, &listener, lock("foo"), lock("bar"));
    result.unwrap();

    listener.release_locks(&release_sub_request(&sub)).unwrap();
    test.request_stack.pop();
    assert!(!test.is_locked("bar"));
    assert!(test.is_locked("foo"));

    listener.release_locks(&release_response(&main)).unwrap();
    assert!(!test.is_locked("foo"));
}

#[test]
fn testKernelReleasesTheLockOfASubRequestWhenItsMainRequestHasNone() {
    let test = Test::default();
    let kernel = test.make_kernel(None);
    let fragment = request_to(
        "/fragment",
        locked_by(lock("foo"), responding(|_| Ok(response("")))),
    );
    let k = kernel.clone();
    let request = request_to("/", responding(move |_| handle(&k, &fragment, SUB_REQUEST)));

    handle_main(&kernel, &request);

    assert!(!test.is_locked("foo"));
}

#[test]
fn testNestedSubRequestReusesTheLockHeldByItsParentSubRequest() {
    let test = Test::default();
    let listener = test.make_listener();
    let sub = create("/fragment", "GET", None);
    let nested_sub = create("/nested-fragment", "GET", None);

    test.request_stack.push(create("/", "GET", None));
    test.request_stack.push(sub.clone());
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &sub))
        .unwrap();
    test.request_stack.push(nested_sub.clone());
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &nested_sub))
        .unwrap();
    listener
        .release_locks(&release_sub_request(&nested_sub))
        .unwrap();
    test.request_stack.pop();
    assert!(test.is_locked("foo"));

    listener.release_locks(&release_sub_request(&sub)).unwrap();
    assert!(!test.is_locked("foo"));
}

#[test]
fn testSubRequestAcquiresAgainALockThatIsNoLongerHeld() {
    let expired = MockLock::new(false, Ok(true));
    let mock = MockLock::new(false, Ok(true));
    let factory = MockFactory::new([expired.clone(), mock.clone()]);
    let test = Test::default();
    let listener = test.make_listener_with(vec![("default", factory.clone())]);

    let (_main, sub, result) = main_then_sub(&test, &listener, lock("foo"), lock("foo"));
    result.unwrap();
    listener.release_locks(&release_sub_request(&sub)).unwrap();

    assert_eq!(2, factory.calls().len());
    assert_eq!(vec!["acquire(false)"], expired.calls());
    assert_eq!(vec!["acquire(false)", "release()"], mock.calls());
}

#[test]
fn testKernelSubRequestReusesTheLockHeldByItsMainRequest() {
    let test = Test::default();
    let kernel = test.make_kernel(None);
    let (controller, locked_in_fragment) = test.noting("foo");
    let fragment = request_to("/fragment", locked_by(lock("foo"), controller));
    let k = kernel.clone();
    let controller = responding(move |_| handle(&k, &fragment, SUB_REQUEST));
    let request = request_to("/", locked_by(lock("foo"), controller));

    handle_main(&kernel, &request);

    assert_eq!(Some(true), locked_in_fragment.get());
    assert!(!test.is_locked("foo"));
}

#[test]
fn testReadLocksAreShared() {
    let test = Test::default();
    let listener = test.make_listener();
    let first = create("/", "GET", None);
    let second = create("/", "GET", None);

    for request in [&first, &second] {
        listener
            .on_kernel_controller_attribute(&make_event(lock("foo").read(true), request))
            .unwrap();
    }
    assert!(!test.is_write_locked("foo"));
    assert!(test.is_locked("foo"));

    listener.release_locks(&release_response(&first)).unwrap();
    listener.release_locks(&release_response(&second)).unwrap();
    assert!(!test.is_locked("foo"));
}

/// A second request while the first one holds its lock.
fn reject_second(first: Lock, second: Lock) {
    let test = Test::default();
    let listener = test.make_listener();
    let holder = create("/", "GET", None);
    listener
        .on_kernel_controller_attribute(&make_event(first, &holder))
        .unwrap();

    let e = listener
        .on_kernel_controller_attribute(&make_event(second, &create("/", "GET", None)))
        .unwrap_err();
    assert!(instance_of(&*e, CONCURRENT_REQUEST));
}

#[test]
fn testRejectsAWriteLockWhileAReadLockIsHeld() {
    reject_second(lock("foo").read(true), lock("foo"));
}

#[test]
fn testRejectsAReadLockWhileAWriteLockIsHeld() {
    reject_second(lock("foo"), lock("foo").read(true));
}

#[test]
fn testBlockingReadLockWaitsForTheLock() {
    let mock = MockLock::new(true, Ok(true));
    Test::default()
        .make_listener_with(vec![("default", MockFactory::new([mock.clone()]))])
        .on_kernel_controller_attribute(&make_event(
            lock("foo").blocking(true).read(true),
            &create("/", "GET", None),
        ))
        .unwrap();

    assert_eq!(vec!["acquireRead(true)"], mock.calls());
}

#[test]
fn testSubRequestReusesTheWriteLockOfItsMainRequestForReading() {
    let mock = MockLock::new(true, Ok(true));
    let factory = MockFactory::new([mock.clone()]);
    let test = Test::default();
    let listener = test.make_listener_with(vec![("default", factory.clone())]);

    let (_main, _sub, result) =
        main_then_sub(&test, &listener, lock("foo"), lock("foo").read(true));

    result.unwrap();
    assert_eq!(1, factory.calls().len());
    assert_eq!(vec!["acquire(false)"], mock.calls());
}

#[test]
fn testReadLockIsPromotedWhenAWriteLockIsNeeded() {
    let test = Test::default();
    let listener = test.make_listener();
    let (main, sub, result) = main_then_sub(&test, &listener, lock("foo").read(true), lock("foo"));
    result.unwrap();

    listener.release_locks(&release_sub_request(&sub)).unwrap();
    test.request_stack.pop();
    assert!(test.is_write_locked("foo"));

    listener.release_locks(&release_response(&main)).unwrap();
    assert!(!test.is_locked("foo"));
}

#[test]
fn testReadLockIsPromotedOnce() {
    let mock = MockLock::new(true, Ok(true));
    let test = Test::default();
    let listener = test.make_listener_with(vec![("default", MockFactory::new([mock.clone()]))]);

    let (_main, sub, result) = main_then_sub(&test, &listener, lock("foo").read(true), lock("foo"));
    result.unwrap();
    listener
        .on_kernel_controller_attribute(&make_event(lock("foo"), &sub))
        .unwrap();

    assert_eq!(vec!["acquireRead(false)", "acquire(false)"], mock.calls());
}

#[test]
fn testRejectsThePromotionWhileAnotherRequestHoldsAReadLock() {
    let test = Test::default();
    // the other request is handled by another process, sharing only the store
    let other = create("/", "GET", None);
    test.make_listener()
        .on_kernel_controller_attribute(&make_event(lock("foo").read(true), &other))
        .unwrap();

    let listener = test.make_listener();
    let (_main, _sub, result) =
        main_then_sub(&test, &listener, lock("foo").read(true), lock("foo"));

    assert!(instance_of(&*result.unwrap_err(), CONCURRENT_REQUEST));
}

#[test]
fn testNamedFactory() {
    let test = Test::default();
    let other_store = Arc::new(InMemoryStore::new());
    let factories: Factories = vec![
        ("default", Arc::new(LockFactory::new(test.store.clone()))),
        ("other", Arc::new(LockFactory::new(other_store.clone()))),
    ];
    let listener = test.make_listener_with(factories);
    let request = create("/", "GET", None);

    listener
        .on_kernel_controller_attribute(&make_event(lock("foo").with_factory("other"), &request))
        .unwrap();

    assert!(!test.is_locked("foo"));
    assert!(is_locked(&other_store, "foo"));
}

#[test]
fn testUnknownFactoryThrows() {
    let e = Test::default()
        .make_listener()
        .on_kernel_controller_attribute(&make_event(
            lock("foo").with_factory("missing"),
            &create("/", "GET", None),
        ))
        .unwrap_err();

    assert!(instance_of(&*e, "InvalidArgumentException"));
    assert_eq!(
        "Lock factory \"missing\" does not exist. Did you forget to configure it? Available factories: \"default\".",
        message_of(&*e).to_string_lossy()
    );
}

#[test]
fn testTtlIsPassedToTheFactory() {
    let factory = MockFactory::new([MockLock::new(false, Ok(true))]);
    Test::default()
        .make_listener_with(vec![("default", factory.clone())])
        .on_kernel_controller_attribute(&make_event(
            lock("foo").with_ttl(Some(10.0)).unwrap(),
            &create("/", "GET", None),
        ))
        .unwrap();

    assert_eq!(vec![("foo".to_owned(), Some(10.0))], factory.calls());
}

#[test]
fn testBlockingWaitsForTheLock() {
    let mock = MockLock::new(false, Ok(true));
    Test::default()
        .make_listener_with(vec![("default", MockFactory::new([mock.clone()]))])
        .on_kernel_controller_attribute(&make_event(
            lock("foo").blocking(true),
            &create("/", "GET", None),
        ))
        .unwrap();

    assert_eq!(vec!["acquire(true)"], mock.calls());
}

/// `$request->query->get('id')`.
fn query_id(request: &RequestHandle) -> String {
    request
        .with(|r| r.query().get("id", Value::Null))
        .unwrap()
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn assert_evaluated_key(key: Value, expected_key: &str) {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/?id=42", "GET", None);

    listener
        .on_kernel_controller_attribute(&arguments_event(
            Lock::new(key).object(),
            null_controller(),
            Vec::new(),
            &request,
            language(),
        ))
        .unwrap();

    assert!(test.is_locked(expected_key));
}

#[test]
fn testExpressionKey() {
    assert_evaluated_key(
        Expression::object("\"order-\"~request.query.get(\"id\")"),
        "order-42",
    );
}

#[test]
fn testClosureKey() {
    assert_evaluated_key(
        Closure::object(|arguments| {
            Value::from(format!(
                "order-{}",
                query_id(&as_request(&arguments[1]).unwrap())
            ))
        }),
        "order-42",
    );
}

#[test]
fn testIntegerKey() {
    assert_evaluated_key(Closure::object(|_| Value::Int(42)), "42");
}

#[test]
fn testStringableKey() {
    assert_evaluated_key(
        Closure::object(|_| StringableObject::object("Stringable@anonymous", "order-42")),
        "order-42",
    );
}

/// The message of the `\TypeError` for a key that is a float.
fn invalid_key(attribute: Lock) -> String {
    let e = Test::default()
        .make_listener()
        .on_kernel_controller_attribute(&make_event(attribute, &create("/", "GET", None)))
        .unwrap_err();
    assert!(instance_of(&*e, "TypeError"));
    message_of(&*e).to_string_lossy().into_owned()
}

#[test]
fn testInvalidKeyThrows() {
    assert_eq!(
        "The value of the \"$key\" option of the \"Symfony\\Component\\HttpKernel\\Attribute\\Lock\" attribute must evaluate to a string, an integer or a \"Stringable\" object, \"float\" given.",
        invalid_key(Lock::new(Closure::object(|_| Value::Float(4.2))))
    );
}

#[test]
fn testInvalidKeyErrorNamesTheExtendingAttribute() {
    assert_eq!(
        "The value of the \"$key\" option of the \"Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ExtendedLock\" attribute must evaluate to a string, an integer or a \"Stringable\" object, \"float\" given.",
        invalid_key(Lock::new(Closure::object(|_| Value::Float(4.2))).of_class(EXTENDED_LOCK))
    );
}

#[rstest]
#[case::string_attribute("ticket-sale-{conference}", "ticket-sale-symfonycon")]
#[case::integer_attribute("ticket-sale-{year}", "ticket-sale-2026")]
#[case::stringable_attribute("ticket-sale-{city}", "ticket-sale-amsterdam")]
#[case::several_placeholders("{conference}-{year}", "symfonycon-2026")]
#[case::braces_around_no_name(
    "ticket-sale-{}-{ conference }-{conference",
    "ticket-sale-{}-{ conference }-{conference"
)]
fn testKeyPlaceholdersAreReplacedByRequestAttributes(
    #[case] key: &str,
    #[case] expected_key: &str,
) {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);
    set_attribute(&request, "conference", Value::string("symfonycon"));
    set_attribute(&request, "year", Value::Int(2026));
    set_attribute(
        &request,
        "city",
        StringableObject::object("Stringable@anonymous", "amsterdam"),
    );

    listener
        .on_kernel_controller_attribute(&controller_event(
            lock(key).object(),
            null_controller(),
            &request,
            None,
        ))
        .unwrap();

    assert!(test.is_locked(expected_key));
}

#[rstest]
#[case::int(Parameter::new("id").typed("int"), "07", "invoice-7")]
#[case::nullable_int(Parameter::new("id").typed("int").nullable(), "+7", "invoice-7")]
#[case::float(Parameter::new("id").typed("float"), "7.50", "invoice-7.5")]
#[case::string(Parameter::new("id").typed("string"), "07", "invoice-07")]
#[case::untyped(Parameter::new("id"), "07", "invoice-07")]
#[case::union(Parameter::new("id").typed("string|int"), "07", "invoice-07")]
#[case::not_an_int(Parameter::new("id").typed("int"), "abc", "invoice-abc")]
#[case::no_argument_of_that_name(Parameter::new("page").typed("int"), "07", "invoice-07")]
fn testKeyPlaceholdersAreCastLikeTheControllerArgument(
    #[case] parameter: Parameter,
    #[case] value: &str,
    #[case] expected_key: &str,
) {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);
    set_attribute(&request, "id", Value::string(value));

    listener
        .on_kernel_controller_attribute(&controller_event(
            lock("invoice-{id}").object(),
            null_controller().with_parameters([parameter]),
            &request,
            None,
        ))
        .unwrap();

    assert!(test.is_locked(expected_key));
}

/// The exception for the key `ticket-sale-{conference}` of
/// `TicketController::buy()`.
fn unresolved_placeholder(request: &RequestHandle) -> Throwable {
    Test::default()
        .make_listener()
        .on_kernel_controller_attribute(&controller_event(
            lock("ticket-sale-{conference}").object(),
            null_controller().with_name(
                "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\TicketController::buy",
            ),
            request,
            None,
        ))
        .unwrap_err()
}

#[test]
fn testMissingRequestAttributeThrows() {
    let e = unresolved_placeholder(&create("/", "GET", None));

    assert!(instance_of(&*e, "LogicException"));
    assert_eq!(
        "Cannot resolve the \"{conference}\" placeholder in the key of the \"#[Lock]\" attribute of \"Symfony\\Component\\HttpKernel\\Tests\\EventListener\\TicketController::buy()\": the request has no \"conference\" attribute.",
        message_of(&*e).to_string_lossy()
    );
}

#[rstest]
#[case::null(Value::Null, "null")]
#[case::array(Value::Array(php_array! { "slug" => "symfonycon" }), "array")]
fn testInvalidRequestAttributeThrows(#[case] value: Value, #[case] type_name: &str) {
    let request = create("/", "GET", None);
    set_attribute(&request, "conference", value);
    let e = unresolved_placeholder(&request);

    assert!(instance_of(&*e, "TypeError"));
    assert_eq!(
        format!(
            "Cannot resolve the \"{{conference}}\" placeholder in the key of the \"#[Lock]\" attribute of \"Symfony\\Component\\HttpKernel\\Tests\\EventListener\\TicketController::buy()\": the \"conference\" request attribute must be a string, an integer or a \"Stringable\" object, \"{type_name}\" given."
        ),
        message_of(&*e).to_string_lossy()
    );
}

#[rstest]
#[case::literal_key(Value::string("order"), "order")]
#[case::expression_not_reading_args(
    Expression::object("\"order-\" ~ request.query.get(\"id\")"),
    "order-42"
)]
fn testKeyNotReadingArgumentsIsAcquiredBeforeTheArgumentsAreResolved(
    #[case] key: Value,
    #[case] expected_key: &str,
) {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/?id=42", "GET", None);
    let attribute = Lock::new(key).object();

    listener
        .on_kernel_controller_attribute(&controller_event(
            attribute.clone(),
            null_controller(),
            &request,
            language(),
        ))
        .unwrap();
    assert!(test.is_locked(expected_key));

    listener.release_locks(&release_response(&request)).unwrap();
    listener
        .on_kernel_controller_attribute(&arguments_event(
            attribute,
            null_controller(),
            Vec::new(),
            &request,
            language(),
        ))
        .unwrap();
    assert!(!test.is_locked(expected_key));
}

#[rstest]
#[case::expression_reading_args(Expression::object("\"order-\" ~ args[\"id\"]"))]
#[case::closure(Closure::object(|arguments| {
    let id = arguments[0].as_array().and_then(|a| a.get(&"id".into())).unwrap();
    Value::from(format!("order-{}", id.to_php_string().unwrap().to_string_lossy()))
}))]
fn testKeyReadingArgumentsIsAcquiredOnceTheArgumentsAreResolved(#[case] key: Value) {
    let test = Test::default();
    let listener = test.make_listener();
    let request = create("/", "GET", None);
    let attribute = Lock::new(key).object();
    let controller = null_controller().with_parameters([Parameter::new("id")]);

    listener
        .on_kernel_controller_attribute(&controller_event(
            attribute.clone(),
            controller.clone(),
            &request,
            language(),
        ))
        .unwrap();
    assert!(!test.is_locked("order-42"));

    listener
        .on_kernel_controller_attribute(&arguments_event(
            attribute,
            controller,
            vec![Value::string("42")],
            &request,
            language(),
        ))
        .unwrap();
    assert!(test.is_locked("order-42"));
}

/// The language has no method to override in Rust: the names given to
/// `lint()` are the ones that an expression can read before the arguments
/// are resolved.
#[test]
fn testExpressionKeyIsLintedByTheExpressionLanguageThatEvaluatesIt() {
    let test = Test::default();
    let names: Vec<&str> = ["args", "request", "this", "other"]
        .into_iter()
        .filter(|name| {
            let listener = LockAttributeListener::new(
                Arc::new(LockFactories(vec![(
                    "default".to_owned(),
                    Arc::new(KeepingFactory(test.store.clone())),
                )])),
                test.request_stack.clone(),
                Some(Arc::new(ExpressionLanguage::new())),
            );
            let request = create("/", "GET", None);
            listener
                .on_kernel_controller_attribute(&controller_event(
                    Lock::new(Expression::object(format!(
                        "{name} ? \"{name}\" : \"{name}\""
                    )))
                    .object(),
                    null_controller(),
                    &request,
                    language(),
                ))
                .unwrap();
            test.is_locked(name)
        })
        .collect();

    assert_eq!(vec!["request", "this"], names);
}

/// A resolver whose `resolve()` is a closure.
struct ClosureResolver<F>(F);

impl<F> ValueResolverInterface for ClosureResolver<F>
where
    F: Fn() -> Result<Vec<Value>, Throwable> + Send + Sync,
{
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface@anonymous"
    }

    fn resolve(&self, _: &RequestHandle, _: &ArgumentMetadata) -> Result<Vec<Value>, Throwable> {
        (self.0)()
    }
}

/// `static fn (string $id) => new Response($id)`.
fn id_controller() -> Controller {
    responding(|arguments| {
        Ok(response(
            arguments[0].to_php_string().unwrap().to_string_lossy(),
        ))
    })
    .with_parameters([Parameter::new("id").typed("string")])
}

#[test]
fn testKernelResolvesTheArgumentsWhileHoldingTheLock() {
    let test = Test::default();
    let locked = Noted::default();
    let (t, noted) = (test.clone(), locked.clone());
    let resolver = ClosureResolver(move || {
        noted.set(t.is_locked("foo"));
        Ok(vec![Value::string("42")])
    });
    let request = request_to("/", locked_by(lock("foo"), id_controller()));

    handle_main(&test.make_kernel(Some(Arc::new(resolver))), &request);

    assert_eq!(Some(true), locked.get());
    assert!(!test.is_locked("foo"));
}

#[test]
fn testKernelRejectsAConcurrentRequestBeforeResolvingItsArguments() {
    let test = Test::default();
    LockFactory::new(test.store.clone())
        .create_lock("foo", None, false)
        .acquire(false)
        .unwrap();

    let resolver = ClosureResolver(|| {
        Err(PhpException::new(
            PhpClass::LogicException,
            "The arguments of a rejected request must not be resolved.",
        )
        .throwable())
    });
    let request = request_to("/", locked_by(lock("foo"), id_controller()));

    let e = handle(
        &test.make_kernel(Some(Arc::new(resolver))),
        &request,
        MAIN_REQUEST,
    )
    .unwrap_err();
    assert!(instance_of(&*e, CONCURRENT_REQUEST));
}

#[test]
fn testPromotionDoesNotWait() {
    let mock = MockLock::new(true, Ok(false));
    let test = Test::default();
    let listener = test.make_listener_with(vec![("default", MockFactory::new([mock.clone()]))]);

    let (_main, _sub, result) = main_then_sub(
        &test,
        &listener,
        lock("foo").blocking(true).read(true),
        lock("foo").blocking(true),
    );

    assert!(instance_of(&*result.unwrap_err(), CONCURRENT_REQUEST));
    assert_eq!(vec!["acquireRead(true)", "acquire(false)"], mock.calls());
}

#[test]
fn testMethodFilterSkipsNonMatchingMethod() {
    let factory = MockFactory::new([]);
    Test::default()
        .make_listener_with(vec![("default", factory.clone())])
        .on_kernel_controller_attribute(&make_event(
            lock("foo").with_methods(&["POST"]),
            &create("/", "GET", None),
        ))
        .unwrap();

    assert_eq!(Vec::<(String, Option<f64>)>::new(), factory.calls());
}

#[test]
fn testKernelWithoutControllerAttributesListenerLocksTheController() {
    let test = Test::default();
    let kernel = test.make_kernel_without_attributes_listener();
    let (controller, locked) = test.noting("foo");

    handle_main(
        &kernel,
        &request_to("/", locked_by(lock("foo"), controller)),
    );

    assert_eq!(Some(true), locked.get());
    assert!(!test.is_locked("foo"));

    let request = request_to(
        "/",
        locked_by(
            Lock::new(Expression::object("\"foo\"")),
            responding(|_| Err(runtime_exception("Boom."))),
        ),
    );
    let e = kernel
        .handle_request(&request, MAIN_REQUEST, true)
        .unwrap_err();

    assert_eq!("Boom.", message_of(&*e).to_string_lossy());
    assert!(!test.is_locked("foo"));
}

#[test]
fn testDefaults() {
    let lock = lock("import");

    assert!(lock.key.identical(&Value::string("import")));
    assert_eq!("default", lock.factory);
    assert_eq!(Some(30.0), lock.ttl);
    assert!(!lock.blocking);
    assert_eq!(Vec::<String>::new(), lock.methods);
    assert!(!lock.read);
}

/// The message of the exception for a TTL of zero.
fn invalid_ttl(attribute: Lock) -> String {
    let e = attribute.with_ttl(Some(0.0)).unwrap_err();
    assert!(instance_of(&*e, "InvalidArgumentException"));
    message_of(&*e).to_string_lossy().into_owned()
}

#[test]
fn testTtlMustBePositive() {
    assert_eq!(
        "The \"$ttl\" argument of \"Symfony\\Component\\HttpKernel\\Attribute\\Lock\" must be greater than 0 or null, \"0\" given.",
        invalid_ttl(lock("import"))
    );
}

#[test]
fn testInvalidTtlErrorNamesTheExtendingAttribute() {
    assert_eq!(
        "The \"$ttl\" argument of \"Symfony\\Component\\HttpKernel\\Tests\\Attribute\\ExtendedLock\" must be greater than 0 or null, \"0\" given.",
        invalid_ttl(
            lock("import")
                .of_class("Symfony\\Component\\HttpKernel\\Tests\\Attribute\\ExtendedLock")
        )
    );
}

#[test]
fn testNullTtlMeansNoExpiration() {
    assert_eq!(None, lock("import").with_ttl(None).unwrap().ttl);
}

#[test]
fn testMethodsAreNormalized() {
    assert_eq!(
        vec!["GET", "POST", "HEAD"],
        lock("import").with_methods(&["get", "post"]).methods
    );
}

#[test]
fn testSingleMethodIsWrapped() {
    assert_eq!(vec!["POST"], lock("import").with_methods(&["post"]).methods);
}

#[test]
fn testCommaSeparatedMethods() {
    assert_eq!(
        vec!["GET", "POST", "HEAD"],
        lock("import").with_methods(&["get, POST"]).methods
    );
}

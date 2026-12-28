//! Port of Symfony\Component\HttpKernel\Tests\EventListener\LocaleAwareListenerTest.php.
//!
//! The mocked `LocaleAwareInterface` service is [`MockService`]: it
//! records its `setLocale()` arguments (`expects($this->once())->with()`
//! reads them after) and can throw `\InvalidArgumentException` on the
//! first call, as the `willReturnCallback()` does. The anonymous classes
//! are [`Service`] (a locale, maybe uninitialized: reading it throws
//! PHP's `\Error`) and [`InnerService`] (`$this->inner->getLocale()` on
//! null).
//!
//! Upstream: symfony/http-kernel Tests/EventListener/LocaleAwareListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value,
};
use php2rs_rustfony_http_kernel::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, ControllerResult,
    Parameter, ResponseHandle,
};
use php2rs_rustfony_http_kernel::event::{FinishRequestEvent, RequestEvent};
use php2rs_rustfony_http_kernel::exception::{PhpClass, PhpException, Throwable, message_of};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernel, HttpKernelInterface, Options};
use php2rs_rustfony_http_kernel::locale_aware_listener::LocaleAwareListener;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `$this->createMock(LocaleAwareInterface::class)`.
#[derive(Debug, Default)]
struct MockService {
    /// `setLocale()`'s arguments.
    calls: Mutex<Vec<String>>,
    /// The first `setLocale()` throws `\InvalidArgumentException`.
    throw_first: bool,
}

impl MockService {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl PhpObject for MockService {
    fn class(&self) -> &'static str {
        "MockObject_LocaleAwareInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "setLocale" => {
                let mut calls = self.calls.lock().unwrap();
                calls.push(text(&arguments[0]));
                if self.throw_first && calls.len() == 1 {
                    return Some(Err(Thrown::new("InvalidArgumentException", "", 0)));
                }
                Some(Ok(Value::Null))
            }
            "getLocale" => Some(Ok(Value::string(""))),
            _ => None,
        }
    }
}

/// The anonymous `LocaleAwareInterface` class with a `$locale` property.
#[derive(Debug)]
struct Service {
    locale: Mutex<Option<String>>,
}

impl Service {
    fn new(locale: Option<&str>) -> Self {
        Self {
            locale: Mutex::new(locale.map(str::to_owned)),
        }
    }

    fn get_locale(&self) -> Option<String> {
        self.locale.lock().unwrap().clone()
    }
}

impl PhpObject for Service {
    fn class(&self) -> &'static str {
        "LocaleAwareInterface@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "setLocale" => {
                *self.locale.lock().unwrap() = Some(text(&arguments[0]));
                Some(Ok(Value::Null))
            }
            "getLocale" => Some(match self.get_locale() {
                Some(locale) => Ok(Value::string(locale)),
                None => Err(Thrown::new(
                    "Error",
                    "Typed property LocaleAwareInterface@anonymous::$locale must not be accessed before initialization",
                    0,
                )),
            }),
            _ => None,
        }
    }
}

/// The anonymous class whose `getLocale()` reads a null `$inner`.
#[derive(Debug)]
struct InnerService;

impl PhpObject for InnerService {
    fn class(&self) -> &'static str {
        "LocaleAwareInterface@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "setLocale" => Some(Ok(Value::Null)),
            "getLocale" => Some(Err(Thrown::new(
                "Error",
                "Call to a member function getLocale() on null",
                0,
            ))),
            _ => None,
        }
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `new LocaleAwareListener(new \ArrayIterator([$service]), $requestStack)`.
fn listener(service: Arc<dyn PhpObject>, request_stack: &RequestStack) -> LocaleAwareListener {
    LocaleAwareListener::new(
        vec![(Key::Int(0), Value::Object(service))],
        request_stack.clone(),
    )
}

/// `createRequest($locale)`.
fn create_request(locale: &str) -> RequestHandle {
    let request = Handle::new(Request::default());
    request.with_mut(|r| r.set_locale(PhpString::from(locale)));
    request
}

fn request_event(request: &RequestHandle, request_type: i64) -> RequestEvent {
    RequestEvent::new(Arc::new(StubKernel), request.clone(), Some(request_type))
}

fn finish_event(request: &RequestHandle, request_type: i64) -> FinishRequestEvent {
    FinishRequestEvent::new(
        Arc::new(StubKernel),
        request.clone(),
        Some(request_type),
        None,
    )
}

#[test]
fn testLocaleIsSetInOnKernelRequest() {
    let service = Arc::new(MockService::default());
    let listener = listener(service.clone(), &RequestStack::default());

    let event = request_event(&create_request("fr"), MAIN_REQUEST);
    listener.on_kernel_request(&event).unwrap();

    assert_eq!(vec!["fr"], service.calls());
}

#[test]
fn testDefaultLocaleIsUsedOnExceptionsInOnKernelRequest() {
    let service = Arc::new(MockService {
        throw_first: true,
        ..MockService::default()
    });
    let listener = listener(service.clone(), &RequestStack::default());

    let event = request_event(&create_request("fr"), MAIN_REQUEST);
    listener.on_kernel_request(&event).unwrap();

    assert_eq!(vec!["fr", "en"], service.calls());
}

#[test]
fn testLocaleIsSetInOnKernelFinishRequestWhenParentRequestExists() {
    let service = Arc::new(MockService::default());
    let request_stack = RequestStack::default();
    let listener = listener(service.clone(), &request_stack);

    request_stack.push(create_request("fr"));
    let sub_request = create_request("de");
    request_stack.push(sub_request.clone());

    listener
        .on_kernel_finish_request(&finish_event(&sub_request, SUB_REQUEST))
        .unwrap();

    assert_eq!(vec!["fr"], service.calls());
}

#[test]
fn testLocaleIsSetToDefaultOnKernelFinishRequestWhenParentRequestDoesNotExist() {
    let service = Arc::new(MockService::default());
    let request_stack = RequestStack::default();
    let listener = listener(service.clone(), &request_stack);

    let sub_request = create_request("de");
    request_stack.push(sub_request.clone());

    listener
        .on_kernel_finish_request(&finish_event(&sub_request, SUB_REQUEST))
        .unwrap();

    assert_eq!(vec!["en"], service.calls());
}

#[test]
fn testDefaultLocaleIsUsedOnExceptionsInOnKernelFinishRequest() {
    let service = Arc::new(MockService {
        throw_first: true,
        ..MockService::default()
    });
    let request_stack = RequestStack::default();
    let listener = listener(service.clone(), &request_stack);

    request_stack.push(create_request("fr"));
    let sub_request = create_request("de");
    request_stack.push(sub_request.clone());

    listener
        .on_kernel_finish_request(&finish_event(&sub_request, SUB_REQUEST))
        .unwrap();

    assert_eq!(vec!["fr", "en"], service.calls());
}

#[test]
fn testLocaleAwareServicesAreIteratedOnce() {
    let service = Arc::new(MockService::default());
    let iterations = Arc::new(AtomicUsize::new(0));
    let request_stack = RequestStack::default();
    let listener = LocaleAwareListener::with_iterable(
        {
            let (service, iterations) = (service.clone(), iterations.clone());
            move || {
                iterations.fetch_add(1, Ordering::SeqCst);
                Ok(vec![(Key::Int(0), Value::Object(service.clone()))])
            }
        },
        request_stack.clone(),
    );

    let request = create_request("fr");
    request_stack.push(request.clone());
    listener
        .on_kernel_request(&request_event(&request, MAIN_REQUEST))
        .unwrap();
    listener
        .on_kernel_finish_request(&finish_event(&request, MAIN_REQUEST))
        .unwrap();
    request_stack.pop();

    assert_eq!(1, iterations.load(Ordering::SeqCst));
    assert_eq!(2, service.calls().len());
}

#[test]
fn testLocaleSetOutsideOfTheListenerIsRestoredAfterASubRequest() {
    let mock = Arc::new(MockService::default());
    let request_stack = RequestStack::default();
    let _unused = listener(mock.clone(), &request_stack);

    let service = Arc::new(Service::new(Some("en")));
    let listener = listener(service.clone(), &request_stack);

    let main_request = create_request("en");
    request_stack.push(main_request.clone());
    listener
        .on_kernel_request(&request_event(&main_request, MAIN_REQUEST))
        .unwrap();

    *service.locale.lock().unwrap() = Some("fr".to_owned());

    let sub_request = create_request("de");
    request_stack.push(sub_request.clone());
    listener
        .on_kernel_request(&request_event(&sub_request, SUB_REQUEST))
        .unwrap();
    assert_eq!(Some("de".to_owned()), service.get_locale());

    listener
        .on_kernel_finish_request(&finish_event(&sub_request, SUB_REQUEST))
        .unwrap();
    request_stack.pop();

    assert_eq!(Some("fr".to_owned()), service.get_locale());
    assert_eq!(Vec::<String>::new(), mock.calls());
}

#[test]
fn testSubRequestDoesNotFailOnAServiceWithAnUninitializedLocale() {
    let mock = Arc::new(MockService::default());
    let request_stack = RequestStack::default();
    let _unused = listener(mock.clone(), &request_stack);

    let service = Arc::new(Service::new(None));
    let listener = listener(service.clone(), &request_stack);

    request_stack.push(create_request("fr"));
    let sub_request = create_request("de");
    request_stack.push(sub_request.clone());
    listener
        .on_kernel_request(&request_event(&sub_request, SUB_REQUEST))
        .unwrap();

    assert_eq!(Some("de".to_owned()), service.get_locale());

    listener
        .on_kernel_finish_request(&finish_event(&sub_request, SUB_REQUEST))
        .unwrap();
    request_stack.pop();

    assert_eq!(Some("fr".to_owned()), service.get_locale());
    assert_eq!(Vec::<String>::new(), mock.calls());
}

#[test]
fn testSubRequestDoesNotHideAnUnrelatedErrorThrownByGetLocale() {
    let mock = Arc::new(MockService::default());
    let request_stack = RequestStack::default();
    let _unused = listener(mock.clone(), &request_stack);

    let listener = listener(Arc::new(InnerService), &request_stack);

    let main_request = create_request("fr");
    request_stack.push(main_request.clone());
    listener
        .on_kernel_request(&request_event(&main_request, MAIN_REQUEST))
        .unwrap();

    let sub_request = create_request("de");
    request_stack.push(sub_request.clone());

    let error = listener
        .on_kernel_request(&request_event(&sub_request, SUB_REQUEST))
        .unwrap_err();
    let thrown = error.downcast_ref::<Thrown>().unwrap();
    assert_eq!("Error", thrown.class);
    assert_eq!(
        "Call to a member function getLocale() on null",
        thrown.message.to_string_lossy()
    );
    assert_eq!(Vec::<String>::new(), mock.calls());
}

/// A controller resolver that gives every request the same controller.
struct OneController(Controller);

impl ControllerResolverInterface for OneController {
    fn get_controller(&self, _: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        Ok(Some(self.0.clone()))
    }
}

/// `getArguments($request)` is `[$request]`: the controllers take the
/// request's locale from the stack, so the port gives no argument.
struct NoArguments;

impl ArgumentResolverInterface for NoArguments {
    fn get_arguments(
        &self,
        _: &RequestHandle,
        _: &Controller,
        _: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        Ok(Vec::new())
    }
}

/// `createHttpKernel($service, $controller)`.
fn create_http_kernel(
    service: &Arc<Service>,
    request_stack: &RequestStack,
    controller: impl Fn() -> Response + Send + Sync + 'static,
) -> Arc<HttpKernel> {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(listener(service.clone(), request_stack)))
        .unwrap();
    HttpKernel::new(
        dispatcher,
        Arc::new(OneController(Controller::new(move |_| {
            Ok(ControllerResult::Response(Handle::new(controller())))
        }))),
        Options {
            request_stack: Some(request_stack.clone()),
            argument_resolver: Arc::new(NoArguments),
            handle_all_throwables: false,
        },
    )
}

/// `new StreamedResponse($callback)`.
fn streamed(callback: impl Fn() -> Result<(), Throwable> + Send + Sync + 'static) -> Response {
    streamed_response::new(
        CallbackOrChunks::Callback(Arc::new(callback)),
        200,
        ResponseHeaderBag::empty(),
    )
    .unwrap()
}

fn send_content(response: &ResponseHandle) -> Result<(), Throwable> {
    response.with_mut(|r| r.send_content().map(|_| ()))
}

/// The locales the streamed callbacks saw.
type Seen = Arc<Mutex<Vec<Option<String>>>>;

/// `static function () use ($service, &$localeDuringCallback) {
/// $localeDuringCallback = $service->getLocale(); }`.
fn note_locale(service: &Arc<Service>, seen: &Seen) -> Response {
    let (service, seen) = (Arc::clone(service), Arc::clone(seen));
    streamed(move || {
        seen.lock().unwrap().push(service.get_locale());
        Ok(())
    })
}

fn locales(expected: &[&str]) -> Vec<Option<String>> {
    expected.iter().map(|&l| Some(l.to_owned())).collect()
}

#[test]
fn testLocaleIsPreservedInStreamedResponseCallback() {
    let service = Arc::new(Service::new(Some("en")));
    let seen = Seen::default();
    let kernel = create_http_kernel(&service, &RequestStack::default(), {
        let (service, seen) = (service.clone(), seen.clone());
        move || note_locale(&service, &seen)
    });

    let response = kernel
        .handle(&create_request("fr"), MAIN_REQUEST, true)
        .unwrap();
    assert_eq!(service.get_locale().as_deref(), Some("en"));

    send_content(&response).unwrap();

    assert_eq!(*seen.lock().unwrap(), locales(&["fr"]));
    assert_eq!(service.get_locale().as_deref(), Some("en"));
}

#[test]
fn testLocaleSetOutsideOfTheListenerIsPreservedInStreamedResponseCallback() {
    let service = Arc::new(Service::new(Some("en")));
    let seen = Seen::default();
    let kernel = create_http_kernel(&service, &RequestStack::default(), {
        let (service, seen) = (service.clone(), seen.clone());
        move || {
            service
                .call_method("setLocale", &[Value::string("de")])
                .unwrap()
                .unwrap();
            note_locale(&service, &seen)
        }
    });

    let response = kernel
        .handle(&create_request("fr"), MAIN_REQUEST, true)
        .unwrap();
    assert_eq!(service.get_locale().as_deref(), Some("en"));

    send_content(&response).unwrap();

    assert_eq!(*seen.lock().unwrap(), locales(&["de"]));
    assert_eq!(service.get_locale().as_deref(), Some("en"));
}

#[test]
fn testLocaleIsRestoredWhenStreamedResponseCallbackThrows() {
    let service = Arc::new(Service::new(Some("en")));
    let seen = Seen::default();
    let kernel = create_http_kernel(&service, &RequestStack::default(), {
        let (service, seen) = (service.clone(), seen.clone());
        move || {
            let (service, seen) = (service.clone(), seen.clone());
            streamed(move || {
                seen.lock().unwrap().push(service.get_locale());
                Err(PhpException::new(PhpClass::RuntimeException, "Streaming failed.").throwable())
            })
        }
    });

    let response = kernel
        .handle(&create_request("fr"), MAIN_REQUEST, true)
        .unwrap();
    let e = send_content(&response).unwrap_err();

    assert_eq!(message_of(&*e), "Streaming failed.");
    assert_eq!(*seen.lock().unwrap(), locales(&["fr"]));
    assert_eq!(service.get_locale().as_deref(), Some("en"));
}

#[test]
fn testLocaleIsRestoredToParentRequestForSubRequestStreamedResponse() {
    let service = Arc::new(Service::new(Some("en")));
    let seen = Seen::default();
    let request_stack = RequestStack::default();
    let kernel = create_http_kernel(&service, &request_stack, {
        let (service, seen) = (service.clone(), seen.clone());
        move || note_locale(&service, &seen)
    });

    request_stack.push(create_request("fr"));
    service
        .call_method("setLocale", &[Value::string("fr")])
        .unwrap()
        .unwrap();

    let sub_response = kernel
        .handle(&create_request("de"), SUB_REQUEST, true)
        .unwrap();
    assert_eq!(service.get_locale().as_deref(), Some("fr"));

    send_content(&sub_response).unwrap();

    assert_eq!(*seen.lock().unwrap(), locales(&["de"]));
    assert_eq!(service.get_locale().as_deref(), Some("fr"));
}

#[test]
fn testStreamedResponseCallbackMakingSubRequestKeepsLocale() {
    let service = Arc::new(Service::new(Some("en")));
    let seen = Seen::default();
    let request_stack = RequestStack::default();
    let made: Arc<OnceLock<Weak<HttpKernel>>> = Arc::default();
    let kernel = create_http_kernel(&service, &request_stack, {
        let (service, seen, made) = (service.clone(), seen.clone(), made.clone());
        let request_stack = request_stack.clone();
        move || {
            let request = request_stack.get_current_request().unwrap();
            if request.with(Request::get_locale) == "de" {
                seen.lock().unwrap().push(service.get_locale());
                return Response::default();
            }

            let (service, seen, made) = (service.clone(), seen.clone(), made.clone());
            streamed(move || {
                seen.lock().unwrap().push(service.get_locale());
                let kernel = made.get().and_then(Weak::upgrade).unwrap();
                kernel.handle(&create_request("de"), SUB_REQUEST, true)?;
                seen.lock().unwrap().push(service.get_locale());
                Ok(())
            })
        }
    });
    made.set(Arc::downgrade(&kernel)).unwrap();

    let response = kernel
        .handle(&create_request("fr"), MAIN_REQUEST, true)
        .unwrap();
    send_content(&response).unwrap();

    assert_eq!(*seen.lock().unwrap(), locales(&["fr", "de", "fr"]));
    assert_eq!(service.get_locale().as_deref(), Some("en"));
}

#[test]
fn testStreamedResponseWithoutCallbackIsIgnored() {
    let service = Arc::new(Service::new(Some("en")));
    let kernel = create_http_kernel(&service, &RequestStack::default(), || {
        streamed_response::new(CallbackOrChunks::None, 200, ResponseHeaderBag::empty()).unwrap()
    });

    let response = kernel
        .handle(&create_request("fr"), MAIN_REQUEST, true)
        .unwrap();

    assert!(response.with(|r| r.stream().unwrap().get_callback().is_none()));
    assert_eq!(service.get_locale().as_deref(), Some("en"));
}

/// PHP makes requests until one has the object id of the sub-request that
/// is gone. The port keeps no object ids, so one request is enough.
#[test]
fn testStoredLocalesOfAnUnfinishedSubRequestAreNotRestoredForAnotherRequest() {
    let service = Arc::new(Service::new(Some("en")));
    let request_stack = RequestStack::default();
    let listener = listener(service.clone(), &request_stack);

    let request = create_request("fr");
    request_stack.push(request.clone());
    listener
        .on_kernel_request(&request_event(&request, MAIN_REQUEST))
        .unwrap();

    // the sub-request ends without kernel.finish_request
    let sub_request = create_request("fr");
    request_stack.push(sub_request.clone());
    listener
        .on_kernel_request(&request_event(&sub_request, SUB_REQUEST))
        .unwrap();
    request_stack.pop();
    request_stack.pop();
    drop((request, sub_request));

    let main_request = create_request("de");
    request_stack.push(main_request.clone());
    listener
        .on_kernel_request(&request_event(&main_request, MAIN_REQUEST))
        .unwrap();

    // a sub-request that ends before the listener runs, for example on a routing 404
    let request = create_request("de");
    request_stack.push(request.clone());
    listener
        .on_kernel_finish_request(&finish_event(&request, SUB_REQUEST))
        .unwrap();

    assert_eq!(service.get_locale().as_deref(), Some("de"));
}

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

use std::sync::{Arc, Mutex};

use php_value::{Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::{FinishRequestEvent, RequestEvent};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::locale_aware_listener::LocaleAwareListener;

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

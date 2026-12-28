//! `FrameworkBundle`'s functional `TestBundle` classes of the `HttpClient`
//! test case: the controllers `HttpClientController` and
//! `HttpClientMockingController` (their container constructors and the
//! program their actions are), the mock response factory
//! `MockClientCallback` (and `RetryMockClientCallback`) and the transport decorator `TransportDecorator`
//! (with its static `$requests`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/HttpClientController.php Tests/Functional/Bundle/TestBundle/Controller/HttpClientMockingController.php Tests/Functional/Bundle/TestBundle/Tests/MockClientCallback.php Tests/Functional/Bundle/TestBundle/Tests/RetryMockClientCallback.php Tests/Functional/Bundle/TestBundle/Tests/TransportDecorator.php

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_client::contracts::{HttpClientInterface, Response, ResponseStream};
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject, MOCK_RESPONSE, ResponseObject, SharedClient,
    mock_response_value,
};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response as HttpResponse;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;

/// `HttpClientController::class`.
pub const HTTP_CLIENT_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\HttpClientController";

/// `HttpClientMockingController::class`.
pub const HTTP_CLIENT_MOCKING_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\HttpClientMockingController";

/// `MockClientCallback::class`.
pub const MOCK_CLIENT_CALLBACK: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Tests\\MockClientCallback";

/// `RetryMockClientCallback::class`.
pub const RETRY_MOCK_CLIENT_CALLBACK: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Tests\\RetryMockClientCallback";

/// `TransportDecorator::class`.
pub const TRANSPORT_DECORATOR: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Tests\\TransportDecorator";

thread_local! {
    /// `TransportDecorator::$requests`: per test thread (the kernel handles
    /// the requests in the test's thread; tests run side by side).
    pub static TRANSPORT_REQUESTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// `implode(',', array_filter((array) ($options['headers'] ?? []), static fn
/// ($h) => str_starts_with((string) $h, 'X-Scoped')))`.
fn scoped_headers(options: &PhpArray) -> String {
    let headers = options.get(&"headers".into()).and_then(Value::as_array);
    let headers: Vec<String> = headers
        .into_iter()
        .flat_map(PhpArray::values)
        .filter_map(Value::to_php_string)
        .map(|header| header.to_string_lossy().into_owned())
        .filter(|header| header.starts_with("X-Scoped"))
        .collect();
    headers.join(",")
}

/// `TransportDecorator`: records each request, then lets the inner
/// client send it.
struct TransportDecorator {
    inner: SharedClient,
}

impl HttpClientInterface for TransportDecorator {
    fn request(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> symfony_http_client::exception::Result<Response> {
        TRANSPORT_REQUESTS.with_borrow_mut(|requests| {
            requests.push(format!(
                "{method} {} {}",
                String::from_utf8_lossy(url),
                scoped_headers(&options)
            ));
        });
        self.inner.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.inner.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> symfony_http_client::exception::Result<Self> {
        Ok(Self {
            inner: self.inner.with_options(options)?,
        })
    }
}

/// `MockClientCallback`: its `__invoke()` gives `new MockResponse('foo')`.
#[derive(Debug)]
struct MockClientCallback;

impl PhpObject for MockClientCallback {
    fn class(&self) -> &str {
        MOCK_CLIENT_CALLBACK
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke")
            .then(|| Ok(mock_response_value("foo")))
    }
}

/// `RetryMockClientCallback`: fails every response but the last one, so the
/// retry strategy keeps going.
#[derive(Debug, Default)]
struct RetryMockClientCallback {
    calls: AtomicI64,
}

impl PhpObject for RetryMockClientCallback {
    fn class(&self) -> &str {
        RETRY_MOCK_CLIENT_CALLBACK
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke").then(|| {
            let calls = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            let code = if calls < 2 { 500 } else { 200 };
            Ok(ResponseObject::value(
                MOCK_RESPONSE,
                MockResponse::new("", php_array!["http_code" => code]),
            ))
        })
    }
}

/// Declares the container constructors of the controllers,
/// `MockClientCallback` and `TransportDecorator` (`__construct($inner)`).
pub fn register_services(registry: &mut DiRegistry) {
    for class in [HTTP_CLIENT_CONTROLLER, HTTP_CLIENT_MOCKING_CONTROLLER] {
        registry.add_implementation(
            ClassMetadata::class(class)
                .with_constructor(move |_| Ok(ServiceObject::new(class).into_value())),
        );
    }
    registry.add_implementation(
        ClassMetadata::class(MOCK_CLIENT_CALLBACK)
            .with_constructor(|_| Ok(Value::new_object(MockClientCallback))),
    );
    registry.add_implementation(
        ClassMetadata::class(RETRY_MOCK_CLIENT_CALLBACK)
            .with_constructor(|_| Ok(Value::new_object(RetryMockClientCallback::default()))),
    );
    registry.add_implementation(ClassMetadata::class(TRANSPORT_DECORATOR).with_constructor(
        |arguments| {
            let inner = arguments
                .get(&0.into())
                .or_else(|| arguments.get(&"inner".into()))
                .and_then(HttpClientObject::of)
                .ok_or_else(|| {
                    symfony_dependency_injection::Error::new(
                        symfony_dependency_injection::ErrorKind::Other("TypeError".to_owned()),
                        format!(
                            "{TRANSPORT_DECORATOR}::__construct(): Argument #1 ($inner) must be of type {HTTP_CLIENT_INTERFACE}"
                        ),
                    )
                })?;
            Ok(SharedClient::new(
                TRANSPORT_DECORATOR,
                TransportDecorator {
                    inner: inner.clone(),
                },
                Some(inner),
            )
            .to_value())
        },
    ));
}

fn thrown(error: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(error)
}

/// The client argument at `index`.
fn client(arguments: &[Value], index: usize) -> Result<SharedClient, Throwable> {
    arguments
        .get(index)
        .and_then(HttpClientObject::of)
        .ok_or_else(|| {
            PhpException::new(PhpClass::Error, "The client argument is missing.").throwable()
        })
}

/// `$client->request($method, $url, $options)`.
fn request(
    client: &SharedClient,
    method: &str,
    url: &str,
    options: PhpArray,
) -> Result<Response, Throwable> {
    client
        .request(method, url.as_bytes(), options)
        .map_err(thrown)
}

/// `HttpClientController::index($httpClient, $symfonyHttpClient)`.
fn index(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let http_client = client(arguments, 0)?;
    let symfony_http_client = client(arguments, 1)?;
    request(&http_client, "GET", "https://symfony.com/", PhpArray::new())?;

    request(&symfony_http_client, "GET", "/", PhpArray::new())?;
    request(
        &symfony_http_client,
        "POST",
        "/",
        php_array!["body" => "foo"],
    )?;
    request(
        &symfony_http_client,
        "POST",
        "/",
        php_array!["body" => php_array!["foo" => "bar"]],
    )?;
    request(
        &symfony_http_client,
        "POST",
        "/",
        php_array!["json" => php_array!["foo" => "bar"]],
    )?;
    request(
        &symfony_http_client,
        "POST",
        "/",
        php_array![
            "headers" => php_array!["X-Test-Header" => "foo"],
            "json" => php_array!["foo" => "bar"],
        ],
    )?;
    request(
        &symfony_http_client,
        "POST",
        "/empty-body",
        php_array!["body" => ""],
    )?;
    request(
        &symfony_http_client,
        "GET",
        "/doc/current/index.html",
        PhpArray::new(),
    )?;

    let response =
        HttpResponse::new(None::<&str>, 200, ResponseHeaderBag::empty()).map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `HttpClientMockingController::__invoke($httpClient)`.
fn mocking_invoke(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let http_client = client(arguments, 0)?;
    let response = request(&http_client, "GET", "https://example.com/", PhpArray::new())?;
    let content = response.get_content(true).map_err(thrown)?;
    let response = HttpResponse::new(
        Some(content.to_string_lossy().as_ref()),
        200,
        ResponseHeaderBag::empty(),
    )
    .map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The action `method` of `class`, whose parameters are the clients
/// `parameters`.
fn action(
    class: &str,
    method: &str,
    parameters: &[&str],
    body: fn(&Value, &[Value]) -> Result<ControllerResult, Throwable>,
) -> Method {
    let name = format!("{class}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(
        parameters
            .iter()
            .map(|p| Parameter::new(*p).typed(HTTP_CLIENT_INTERFACE)),
    );
    Method::new(method, unbound).with_this(body)
}

/// The program the two controllers are.
pub fn http_client_controllers_program() -> Program {
    let mut classes = ClassRegistry::new();
    let declared = classes
        .declare_class(Class::new(HTTP_CLIENT_CONTROLLER).with_method(action(
            HTTP_CLIENT_CONTROLLER,
            "index",
            &["httpClient", "symfonyHttpClient"],
            index,
        )))
        .and_then(|()| {
            classes.declare_class(
                Class::new(HTTP_CLIENT_MOCKING_CONTROLLER).with_method(action(
                    HTTP_CLIENT_MOCKING_CONTROLLER,
                    "__invoke",
                    &["httpClient"],
                    mocking_invoke,
                )),
            )
        });
    if let Err(error) = declared {
        panic!("HttpClient controllers: {error:?}");
    }
    Program::new(classes, Registry::default())
}

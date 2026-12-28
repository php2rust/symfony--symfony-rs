//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\HttpClientTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `HttpClient`
//! test case (`functional_app`); its `TestBundle` classes are in
//! `functional_http_client`. What PHP traced, what `TransportDecorator`
//! saw, the transport chains and the mocked response are also compared
//! with PHP's (`data/functional/HttpClient.json`). The real transport
//! differs: PHP's `HttpClient::create()` gives a `CurlHttpClient` (the
//! oracle has ext-curl), this port's a `NativeHttpClient`
//! (`symfony_http_client::http_client`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/HttpClientTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use php2rs_rustfony_framework_bundle::test::TestContainer;
use php2rs_rustfony_framework_bundle::test::http_client_assertions::{
    assert_http_client_request, assert_http_client_request_count, assert_not_http_client_request,
};
use php2rs_rustfony_framework_bundle::test::phpunit::AssertionError;
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_http_client::contracts::{HttpClientInterface as _, ResponseInterface};
use symfony_http_client::data_collector::http_client_data_collector::HttpClientDataCollector;
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject, MOCK_HTTP_CLIENT, ResponseObject, SharedClient,
    mock_response_value,
};
use symfony_http_client::mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::profiler::services::ProfileObject;
use symfony_var_dumper::Data;

use super::functional_app::{Case, data, with_test_case};
use super::functional_client::boot;
use super::functional_http_client::{
    TRANSPORT_DECORATOR, TRANSPORT_REQUESTS, http_client_controllers_program,
};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\HttpClientTest";

/// What PHP recorded of the runs.
fn recorded() -> &'static Json {
    &data("HttpClient").expect("recorded")["kernels"]["config.yml"]["http_client_runs"]
}

/// `createClient(['test_case' => 'HttpClient', 'root_config' =>
/// 'config.yml', 'debug' => true])`, then the request of `path` (after
/// `enableProfiler()` when `profile`); the profile `getProfile()` gives.
fn request(case: &Case, path: &str, profile: bool) -> (i64, Option<Value>) {
    let client = case
        .create_client(
            &php_array!["test_case" => "HttpClient", "root_config" => "config.yml", "debug" => true],
            &PhpArray::new(),
        )
        .expect("createClient");
    client.with_mut(|browser| {
        if profile {
            browser.enable_profiler().expect("enableProfiler");
        }
        browser
            .request("GET", path, RequestOptions::default())
            .expect("request");
        let status = browser
            .get_response()
            .expect("getResponse")
            .with(Response::get_status_code);
        (status, browser.get_profile().expect("getProfile"))
    })
}

/// A test on the profiled request of `/http_client_call`.
fn with_profile(name: &str, test: impl FnOnce(Option<&Value>)) {
    symfony_http_kernel::program::declare(http_client_controllers_program());
    with_test_case(CLASS, name, |case| {
        let (status, profile) = request(case, "/http_client_call", true);
        assert_eq!(recorded()["call"]["status"].as_i64(), Some(status));
        test(profile.as_ref());
    });
}

/// `static::getContainer()->get($id)`.
fn service(case: &Case, id: &str) -> Value {
    let container = case.get_container().expect("getContainer");
    TestContainer::from_value(&container)
        .expect("the test container")
        .get(id, InvalidBehavior::Exception)
        .expect(id)
        .expect(id)
}

/// `collectTransportChain($client)`: the classes from the client to the
/// innermost transport.
fn collect_transport_chain(client: &Value) -> Vec<String> {
    let mut chain = Vec::new();
    let mut client = HttpClientObject::of(client);
    while let Some(c) = client {
        chain.push(c.class().to_owned());
        client = c.inner_client();
    }
    chain
}

/// PHP's chain of `id`, with this port's real transport for PHP's
/// `CurlHttpClient` (module documentation).
fn recorded_chain(id: &str) -> Vec<String> {
    recorded()["chains"][id]
        .as_array()
        .expect("a chain")
        .iter()
        .filter_map(Json::as_str)
        .map(|class| {
            class.replace(
                "Symfony\\Component\\HttpClient\\CurlHttpClient",
                "Symfony\\Component\\HttpClient\\NativeHttpClient",
            )
        })
        .collect()
}

/// `$data[$key]` of a `Data` value.
fn data_get(data: &Value, key: &str) -> Value {
    Data::from_value(data).map_or(Value::Null, |d| d.get(&Key::from(key)))
}

/// `$data->getValue(true)`, or the value itself.
fn data_value(value: &Value) -> Value {
    Data::from_value(value).map_or_else(|| value.clone(), |d| d.get_value(true))
}

/// A value as the recorder's `json_encode()` wrote it.
fn json_of(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::String(s) => Json::String(s.to_string_lossy().into_owned()),
        Value::Array(a) if a.is_list() => Json::Array(a.values().map(json_of).collect()),
        Value::Array(a) => Json::Object(
            a.iter()
                .map(|(k, v)| (String::from_utf8_lossy(&k.bytes()).into_owned(), json_of(v)))
                .collect(),
        ),
        other => panic!("unexpected value {other:?}"),
    }
}

/// The failure message of an assertion that must fail.
fn failure(result: Result<(), AssertionError>) -> String {
    let error = result.expect_err("the assertion fails");
    assert!(error.is_assertion_failed(), "{error}");
    error.message()
}

#[test]
fn testHttpClientAssertions() {
    with_profile("testHttpClientAssertions", |profile| {
        let none = PhpArray::new();
        let sf = "symfony.http_client";
        assert_http_client_request(
            profile,
            "https://symfony.com/",
            "GET",
            &Value::Null,
            &none,
            "http_client",
        )
        .expect("1");
        assert_http_client_request(
            profile,
            "https://symfony.com/",
            "GET",
            &Value::Null,
            &none,
            sf,
        )
        .expect("2");
        assert_http_client_request(
            profile,
            "https://symfony.com/",
            "POST",
            &Value::from("foo"),
            &none,
            sf,
        )
        .expect("3");
        let foo_bar = Value::Array(php_array!["foo" => "bar"]);
        assert_http_client_request(profile, "https://symfony.com/", "POST", &foo_bar, &none, sf)
            .expect("4");
        assert_http_client_request(profile, "https://symfony.com/", "POST", &foo_bar, &none, sf)
            .expect("5");
        assert_http_client_request(
            profile,
            "https://symfony.com/",
            "POST",
            &foo_bar,
            &php_array!["X-Test-Header" => "foo"],
            sf,
        )
        .expect("6");
        assert_http_client_request(
            profile,
            "https://symfony.com/doc/current/index.html",
            "GET",
            &Value::Null,
            &none,
            sf,
        )
        .expect("7");
        assert_not_http_client_request(profile, "https://laravel.com", "GET", sf).expect("8");

        assert_http_client_request_count(profile, 7, sf).expect("count");

        // The traces, as PHP's collector gave them.
        let profile = ProfileObject::of(profile.expect("a profile")).expect("a Profile");
        let collector = profile.get_collector("http_client").expect("http_client");
        let collector = collector.lock().expect("collector");
        let clients = collector
            .as_any()
            .downcast_ref::<HttpClientDataCollector>()
            .expect("an HttpClientDataCollector")
            .get_clients();
        let mut by_client = serde_json::Map::new();
        for (id, client) in clients.iter() {
            let traces = client
                .as_array()
                .and_then(|c| c.get(&Key::from("traces")))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let traces: Vec<Json> = traces
                .values()
                .map(|trace| {
                    let trace = trace.as_array().expect("a trace");
                    let get = |k: &str| trace.get(&Key::from(k)).cloned().unwrap_or_default();
                    let option = |k: &str| data_value(&data_get(&get("options"), k));
                    serde_json::json!({
                        "method": json_of(&get("method")),
                        "url": json_of(&get("url")),
                        "info_url": json_of(&data_get(&get("info"), "url")),
                        "body": json_of(&option("body")),
                        "json": json_of(&option("json")),
                        "headers": json_of(&option("headers")),
                    })
                })
                .collect();
            by_client.insert(
                String::from_utf8_lossy(&id.bytes()).into_owned(),
                Json::Array(traces),
            );
        }
        assert_eq!(recorded()["call"]["clients"], Json::Object(by_client));
    });
}

#[test]
fn testAssertHttpClientRequestFailsWhenBodyDoesNotMatch() {
    with_profile(
        "testAssertHttpClientRequestFailsWhenBodyDoesNotMatch",
        |profile| {
            let message = failure(assert_http_client_request(
                profile,
                "https://symfony.com/",
                "POST",
                &Value::Array(php_array!["foo" => "baz"]),
                &PhpArray::new(),
                "symfony.http_client",
            ));
            assert!(message.contains("The request \"POST\" - \"https://symfony.com/\" has been called, but with a different body or different headers."), "{message}");
        },
    );
}

#[test]
fn testAssertHttpClientRequestFailsWhenHeadersDoNotMatch() {
    with_profile(
        "testAssertHttpClientRequestFailsWhenHeadersDoNotMatch",
        |profile| {
            let message = failure(assert_http_client_request(
                profile,
                "https://symfony.com/",
                "POST",
                &Value::Null,
                &php_array!["X-Test-Header" => "bar"],
                "symfony.http_client",
            ));
            assert!(message.contains("The request \"POST\" - \"https://symfony.com/\" has been called, but with a different body or different headers."), "{message}");
        },
    );
}

#[test]
fn testAssertHttpClientRequestFailsWhenTheRequestHasNotBeenCalled() {
    with_profile(
        "testAssertHttpClientRequestFailsWhenTheRequestHasNotBeenCalled",
        |profile| {
            let message = failure(assert_http_client_request(
                profile,
                "https://symfony.com/never-called",
                "POST",
                &Value::Null,
                &PhpArray::new(),
                "symfony.http_client",
            ));
            assert!(message.contains("The expected request has not been called: \"POST\" - \"https://symfony.com/never-called\""), "{message}");
        },
    );
}

#[test]
fn testAssertHttpClientRequestMatchesAnEmptyBody() {
    with_profile("testAssertHttpClientRequestMatchesAnEmptyBody", |profile| {
        assert_http_client_request(
            profile,
            "https://symfony.com/empty-body",
            "POST",
            &Value::from(""),
            &PhpArray::new(),
            "symfony.http_client",
        )
        .expect("assertHttpClientRequest");
    });
}

#[test]
fn testHttpClientCanBeOverriddenInWebTestCase() {
    symfony_http_kernel::program::declare(http_client_controllers_program());
    with_test_case(
        CLASS,
        "testHttpClientCanBeOverriddenInWebTestCase",
        |case| {
            let client = case
            .create_client(
                &php_array!["test_case" => "HttpClient", "root_config" => "config.yml", "debug" => true],
                &PhpArray::new(),
            )
            .expect("createClient");
            let mocked_content = "Request Mocked successfully!";
            let response =
                ResponseObject::of(&mock_response_value(mocked_content)).expect("a response");
            let mock = MockHttpClient::with_factory(ResponseFactory::response(
                FactoryItem::Response(response),
            ));
            let container = case.get_container().expect("getContainer");
            TestContainer::from_value(&container)
                .expect("the test container")
                .set(
                    HTTP_CLIENT_INTERFACE,
                    SharedClient::new(MOCK_HTTP_CLIENT, mock, None).to_value(),
                )
                .expect("set");

            let (status, content) = client.with_mut(|browser| {
                browser
                    .request("GET", "/http_client_mock", RequestOptions::default())
                    .expect("request");
                let response = browser.get_response().expect("getResponse");
                (
                    response.with(Response::get_status_code),
                    response.with(|r| r.get_content().map(|c| c.to_string_lossy().into_owned())),
                )
            });

            assert_eq!(Some(mocked_content.to_owned()), content);
            let expected = &recorded()["mock"];
            assert_eq!(expected[0].as_i64(), Some(status));
            assert_eq!(expected[1].as_str(), content.as_deref());
        },
    );
}

#[test]
fn testTransportDecoratorsKeepRunningWhenMockResponseFactoryIsSet() {
    symfony_http_kernel::program::declare(http_client_controllers_program());
    TRANSPORT_REQUESTS.with_borrow_mut(Vec::clear);
    with_test_case(
        CLASS,
        "testTransportDecoratorsKeepRunningWhenMockResponseFactoryIsSet",
        |case| {
            request(case, "/http_client_call", false);

            let requests = TRANSPORT_REQUESTS.with_borrow(Clone::clone);
            assert!(
                !requests.is_empty(),
                "A decorator of \"http_client.transport\" with the default priority must be invoked while the mock factory is active."
            );
            let expected: Vec<&str> = recorded()["call"]["transport_requests"]
                .as_array()
                .expect("requests")
                .iter()
                .filter_map(Json::as_str)
                .collect();
            assert_eq!(expected, requests);

            let chain = collect_transport_chain(&service(case, "http_client"));
            assert!(chain.iter().any(|c| c == TRANSPORT_DECORATOR));
            assert_eq!(
                Some(MOCK_HTTP_CLIENT),
                chain.last().map(String::as_str),
                "The mock must be the innermost part of the transport chain."
            );
            assert_eq!(recorded_chain("http_client"), chain);
        },
    );
}

#[test]
fn testScopedClientCanOptOutFromTheMockResponseFactory() {
    with_test_case(
        CLASS,
        "testScopedClientCanOptOutFromTheMockResponseFactory",
        |case| {
            case.create_client(
            &php_array!["test_case" => "HttpClient", "root_config" => "config.yml", "debug" => true],
            &PhpArray::new(),
        )
        .expect("createClient");

            let chain = collect_transport_chain(&service(case, "test.not_mocked.http_client"));
            assert!(
                !chain.iter().any(|c| c == MOCK_HTTP_CLIENT),
                "A scoped client with \"mock_response_factory: false\" must not end up on the mock transport."
            );
            assert_eq!(recorded_chain("test.not_mocked.http_client"), chain);

            let chain = collect_transport_chain(&service(case, "symfony.http_client"));
            assert_eq!(
                Some(MOCK_HTTP_CLIENT),
                chain.last().map(String::as_str),
                "A scoped client inheriting the top-level factory must end up on the mock transport."
            );
            assert_eq!(recorded_chain("symfony.http_client"), chain);
        },
    );
}

#[test]
fn testScopedClientRetriesAgainstTheNextBaseUri() {
    TRANSPORT_REQUESTS.with_borrow_mut(Vec::clear);
    with_test_case(CLASS, "testScopedClientRetries", |case| {
        boot(
            case,
            &php_array!["test_case" => "HttpClientRetry", "root_config" => "config.yml"],
        );
        let client =
            HttpClientObject::of(&service(case, "test.rotating.http_client")).expect("a client");
        client
            .request("GET", b"/posts/1", PhpArray::new())
            .expect("request")
            .get_status_code()
            .expect("getStatusCode");

        // the second attempt goes to the fallback URI, and the scoped options still apply to it
        let requests = TRANSPORT_REQUESTS.with_borrow(Clone::clone);
        assert_eq!(
            [
                "GET https://a.example.com/posts/1 X-Scoped: yes",
                "GET https://b.example.com/posts/1 X-Scoped: yes",
            ]
            .as_slice(),
            requests
        );
        assert_eq!(
            data("HttpClientRetry").expect("recorded")["kernels"]["config.yml"]["http_client_retry_run"],
            Json::from(requests)
        );
    });
}

/// `requestCachedResource($mockedContent)`.
fn request_cached_resource(case: &Case, mocked_content: &str) -> String {
    let transport =
        HttpClientObject::of(&service(case, "http_client.mock_transport")).expect("a client");
    let transport: Arc<MockHttpClient> = transport.downcast().expect("a MockHttpClient");
    let response: Arc<dyn ResponseInterface> = MockResponse::new(
        mocked_content,
        php_array!["response_headers" => php_array!["cache-control" => "max-age=300"]],
    );
    transport.set_response_factory(ResponseFactory::response(FactoryItem::Response(response)));

    HttpClientObject::of(&service(case, "test.cached.http_client"))
        .expect("a client")
        .request("GET", b"/", PhpArray::new())
        .expect("request")
        .get_content(true)
        .expect("getContent")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testCachedResponsesAreClearedWhenTheKernelIsShutDown() {
    with_test_case(CLASS, "testCachedAreCleared", |case| {
        let options = php_array!["test_case" => "HttpClient", "root_config" => "config.yml"];
        boot(case, &options);
        assert_eq!("first", request_cached_resource(case, "first"));
        assert_eq!("first", request_cached_resource(case, "second"));

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        boot(case, &options);
        assert_eq!("second", request_cached_resource(case, "second"));
    });
}

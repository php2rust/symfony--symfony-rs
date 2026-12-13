//! Port of Symfony\Bundle\FrameworkBundle\Tests\Controller\RedirectControllerTest.php.
//!
//! The URL generator mock is a service object whose `generate()` checks
//! its arguments (`->with()`; `equalTo()` is loose, as PHPUnit's) and counts its calls (`->expects()`).
//! `$controller($request)` is [`RedirectController::invoke`]. Data
//! providers are `#[case]`s.
//!
//! Upstream: symfony/framework-bundle Tests/Controller/RedirectControllerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::compare::loose_equals;
use php_value::vars::parse_str;
use php_value::{Handle, PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_framework_bundle::controller::{Error, IgnoreAttributes, RedirectController};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

/// `UrlGeneratorInterface::ABSOLUTE_URL`.
const ABSOLUTE_URL: i64 = 0;

/// `new Request([], [], $attributes)`.
fn request(attributes: PhpArray) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            attributes,
            ..Parameters::default()
        })
        .unwrap(),
    )
}

/// `createRequestObject($scheme, $host, $port, $baseUrl, $queryString,
/// $attributes)`.
fn create_request_object(
    scheme: &str,
    host: &str,
    port: i64,
    base_url: &str,
    query_string: &str,
    attributes: PhpArray,
) -> RequestHandle {
    let query = if query_string.is_empty() {
        PhpArray::new()
    } else {
        parse_str(query_string.as_bytes())
    };
    let http_host = if port == 0 {
        host.to_owned()
    } else {
        format!("{host}:{port}")
    };

    Handle::new(
        Request::new(Parameters {
            query,
            attributes,
            server: php_array![
                "HTTPS" => scheme == "https",
                "HTTP_HOST" => http_host,
                "SERVER_PORT" => port,
                "SCRIPT_FILENAME" => base_url,
                "REQUEST_URI" => base_url,
                "QUERY_STRING" => query_string,
            ],
            ..Parameters::default()
        })
        .unwrap(),
    )
}

/// `createRedirectController($httpPort, $httpsPort)`.
#[expect(clippy::similar_names, reason = "upstream's httpPort and httpsPort")]
const fn create_redirect_controller(
    http_port: Option<i64>,
    https_port: Option<i64>,
) -> RedirectController {
    RedirectController::new(None, http_port, https_port)
}

/// `assertRedirectUrl($returnResponse, $expectedUrl)`.
fn assert_redirect_url(response: &Response, expected_url: &str) {
    assert!(
        response.is_redirect(Some(expected_url.as_bytes())),
        "Expected: {expected_url}\nGot:      {:?}",
        response.headers().get("Location", None)
    );
}

/// The status code of the `HttpException` a call fails with.
fn http_status<T: std::fmt::Debug>(result: Result<T, Error>) -> i64 {
    match result {
        Err(Error::Http(error)) => error.get_status_code(),
        other => panic!(
            "Expected Symfony\\Component\\HttpKernel\\Exception\\HttpException to be thrown, got {other:?}"
        ),
    }
}

/// The message of the `\RuntimeException` a call fails with.
fn runtime_message<T: std::fmt::Debug>(result: Result<T, Error>) -> String {
    match result {
        Err(Error::Runtime(message)) => message,
        other => panic!("Expected \\RuntimeException to be thrown, got {other:?}"),
    }
}

/// The calls of a mock.
#[derive(Debug, Clone, Default)]
struct Calls(Arc<AtomicUsize>);

impl Calls {
    fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// `createMock(UrlGeneratorInterface::class)` whose `generate()` expects
/// `$route` and `$parameters` (and `ABSOLUTE_URL`), and returns `$url`.
fn url_generator(calls: &Calls, route: &str, parameters: PhpArray, url: &str) -> Value {
    let calls = calls.clone();
    let route = Value::from(route);
    let parameters = Value::Array(parameters);
    let url = Value::from(url);
    ServiceObject::new("Mock_UrlGeneratorInterface")
        .implements("Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface")
        .method("generate", move |_, arguments| -> DiResult<Value> {
            calls.0.fetch_add(1, Ordering::SeqCst);
            assert_eq!(arguments.first(), Some(&route));
            // `equalTo()`: PHPUnit's equality, which ignores the order of keys.
            assert!(
                arguments
                    .get(1)
                    .is_some_and(|given| loose_equals(given, &parameters)),
                "{:?} is not equal to {parameters:?}",
                arguments.get(1)
            );
            assert_eq!(arguments.get(2), Some(&Value::Int(ABSOLUTE_URL)));
            Ok(url.clone())
        })
        .into_value()
}

#[test]
fn testEmptyRoute() {
    let request_handle = request(PhpArray::new());
    let controller = RedirectController::default();

    assert_eq!(
        410,
        http_status(controller.redirect_action(
            &request_handle,
            "",
            true,
            &IgnoreAttributes::default(),
            false,
            false
        ))
    );
    assert_eq!(
        404,
        http_status(controller.redirect_action(
            &request_handle,
            "",
            false,
            &IgnoreAttributes::default(),
            false,
            false
        ))
    );

    let request_handle =
        request(php_array!["_route_params" => php_array!["route" => "", "permanent" => true]]);
    assert_eq!(410, http_status(controller.invoke(&request_handle)));

    let request_handle =
        request(php_array!["_route_params" => php_array!["route" => "", "permanent" => false]]);
    assert_eq!(404, http_status(controller.invoke(&request_handle)));
}

/// `$ignoreAttributes` of the provider: `false`, `true` or a list.
fn ignore_value(ignore: &IgnoreAttributes) -> Value {
    match ignore {
        IgnoreAttributes::All(all) => Value::Bool(*all),
        IgnoreAttributes::Names(names) => {
            Value::Array(PhpArray::list(names.iter().cloned().map(Value::String)))
        }
    }
}

/// `provider()`.
fn names(names: &[&str]) -> IgnoreAttributes {
    IgnoreAttributes::Names(names.iter().copied().map(PhpString::from).collect())
}

#[rstest]
#[case::_0(true, false, false, IgnoreAttributes::All(false), 301, php_array!["additional-parameter" => "value"])]
#[case::_1(false, false, false, IgnoreAttributes::All(false), 302, php_array!["additional-parameter" => "value"])]
#[case::_2(false, false, false, IgnoreAttributes::All(true), 302, PhpArray::new())]
#[case::_3(false, false, false, names(&["additional-parameter"]), 302, PhpArray::new())]
#[case::_4(true, true, false, IgnoreAttributes::All(false), 308, php_array!["additional-parameter" => "value"])]
#[case::_5(false, true, false, IgnoreAttributes::All(false), 307, php_array!["additional-parameter" => "value"])]
#[case::_6(false, true, false, IgnoreAttributes::All(true), 307, PhpArray::new())]
#[case::_7(false, true, true, names(&["additional-parameter"]), 307, PhpArray::new())]
fn testRoute(
    #[case] permanent: bool,
    #[case] keep_request_method: bool,
    #[case] keep_query_params: bool,
    #[case] ignore_attributes: IgnoreAttributes,
    #[case] expected_code: i64,
    #[case] expected_attributes: PhpArray,
) {
    let route = "new-route";
    let url = "/redirect-url";
    let attributes = php_array![
        "route" => route,
        "permanent" => permanent,
        "_route" => "current-route",
        "_route_params" => php_array![
            "route" => route,
            "permanent" => permanent,
            "additional-parameter" => "value",
            "ignoreAttributes" => ignore_value(&ignore_attributes),
            "keepRequestMethod" => keep_request_method,
            "keepQueryParams" => keep_query_params,
        ],
    ];

    let request_handle = request(attributes);

    let calls = Calls::default();
    let router = url_generator(&calls, route, expected_attributes, url);

    let controller = RedirectController::new(Some(router), None, None);

    let return_response = controller
        .redirect_action(
            &request_handle,
            route,
            permanent,
            &ignore_attributes,
            keep_request_method,
            keep_query_params,
        )
        .unwrap();
    assert_redirect_url(&return_response, url);
    assert_eq!(expected_code, return_response.get_status_code());

    let return_response = controller.invoke(&request_handle).unwrap();
    assert_redirect_url(&return_response, url);
    assert_eq!(expected_code, return_response.get_status_code());

    assert_eq!(2, calls.count());
}

#[test]
fn testEmptyPath() {
    let request_handle = request(PhpArray::new());
    let controller = RedirectController::default();

    assert_eq!(
        410,
        http_status(controller.url_redirect_action(
            &request_handle,
            "",
            true,
            None,
            None,
            None,
            false
        ))
    );
    assert_eq!(
        404,
        http_status(controller.url_redirect_action(
            &request_handle,
            "",
            false,
            None,
            None,
            None,
            false
        ))
    );

    let request_handle =
        request(php_array!["_route_params" => php_array!["path" => "", "permanent" => true]]);
    assert_eq!(410, http_status(controller.invoke(&request_handle)));

    let request_handle =
        request(php_array!["_route_params" => php_array!["path" => "", "permanent" => false]]);
    assert_eq!(404, http_status(controller.invoke(&request_handle)));
}

#[test]
fn testFullURL() {
    let request_handle = request(PhpArray::new());
    let controller = RedirectController::default();

    let return_response = controller
        .url_redirect_action(
            &request_handle,
            "http://foo.bar/",
            false,
            None,
            None,
            None,
            false,
        )
        .unwrap();
    assert_redirect_url(&return_response, "http://foo.bar/");
    assert_eq!(302, return_response.get_status_code());

    let request_handle =
        request(php_array!["_route_params" => php_array!["path" => "http://foo.bar/"]]);
    let return_response = controller.invoke(&request_handle).unwrap();
    assert_redirect_url(&return_response, "http://foo.bar/");
    assert_eq!(302, return_response.get_status_code());
}

#[test]
fn testFullURLWithMethodKeep() {
    let request_handle = request(PhpArray::new());
    let controller = RedirectController::default();

    let return_response = controller
        .url_redirect_action(
            &request_handle,
            "http://foo.bar/",
            false,
            None,
            None,
            None,
            true,
        )
        .unwrap();
    assert_redirect_url(&return_response, "http://foo.bar/");
    assert_eq!(307, return_response.get_status_code());

    let request_handle = request(php_array![
        "_route_params" => php_array!["path" => "http://foo.bar/", "keepRequestMethod" => true]
    ]);
    let return_response = controller.invoke(&request_handle).unwrap();
    assert_redirect_url(&return_response, "http://foo.bar/");
    assert_eq!(307, return_response.get_status_code());
}

#[test]
fn testProtocolRelative() {
    let request_handle = request(PhpArray::new());
    let controller = RedirectController::default();

    let return_response = controller
        .url_redirect_action(
            &request_handle,
            "//foo.bar/",
            false,
            None,
            None,
            None,
            false,
        )
        .unwrap();
    assert_redirect_url(&return_response, "http://foo.bar/");
    assert_eq!(302, return_response.get_status_code());

    let return_response = controller
        .url_redirect_action(
            &request_handle,
            "//foo.bar/",
            false,
            Some("https"),
            None,
            None,
            false,
        )
        .unwrap();
    assert_redirect_url(&return_response, "https://foo.bar/");
    assert_eq!(302, return_response.get_status_code());
}

#[test]
#[expect(clippy::similar_names, reason = "upstream's httpPort and httpsPort")]
fn testUrlRedirectDefaultPorts() {
    let host = "www.example.com";
    let base_url = "/base";
    let path = "/redirect-path";
    let http_port = 1080;
    let https_port = 1443;

    let expected_url = format!("https://{host}:{https_port}{base_url}{path}");
    let request_handle = create_request_object(
        "http",
        host,
        http_port,
        base_url,
        "",
        php_array!["_route_params" => php_array!["path" => path, "scheme" => "https"]],
    );
    let controller = create_redirect_controller(None, Some(https_port));
    let return_value = controller
        .url_redirect_action(
            &request_handle,
            path,
            false,
            Some("https"),
            None,
            None,
            false,
        )
        .unwrap();
    assert_redirect_url(&return_value, &expected_url);
    let return_value = controller.invoke(&request_handle).unwrap();
    assert_redirect_url(&return_value, &expected_url);

    let expected_url = format!("http://{host}:{http_port}{base_url}{path}");
    let request_handle = create_request_object(
        "https",
        host,
        http_port,
        base_url,
        "",
        php_array!["_route_params" => php_array!["path" => path, "scheme" => "http"]],
    );
    let controller = create_redirect_controller(Some(http_port), None);
    let return_value = controller
        .url_redirect_action(
            &request_handle,
            path,
            false,
            Some("http"),
            None,
            None,
            false,
        )
        .unwrap();
    assert_redirect_url(&return_value, &expected_url);
    let return_value = controller.invoke(&request_handle).unwrap();
    assert_redirect_url(&return_value, &expected_url);
}

/// `?int` of the provider, as a route parameter.
fn nullable(value: Option<i64>) -> Value {
    value.map_or(Value::Null, Value::Int)
}

#[rstest]
// Standard ports
#[case::_0("http", None, None, "http", 80, "")]
#[case::_1("http", Some(80), None, "http", 80, "")]
#[case::_2("https", None, None, "http", 80, "")]
#[case::_3("https", Some(80), None, "http", 80, "")]
#[case::_4("http", None, None, "https", 443, "")]
#[case::_5("http", None, Some(443), "https", 443, "")]
#[case::_6("https", None, None, "https", 443, "")]
#[case::_7("https", None, Some(443), "https", 443, "")]
// Non-standard ports
#[case::_8("http", None, None, "http", 8080, ":8080")]
#[case::_9("http", Some(4080), None, "http", 8080, ":4080")]
#[case::_10("http", Some(80), None, "http", 8080, "")]
#[case::_11("https", None, None, "http", 8080, "")]
#[case::_12("https", None, Some(8443), "http", 8080, ":8443")]
#[case::_13("https", None, Some(443), "http", 8080, "")]
#[case::_14("https", None, None, "https", 8443, ":8443")]
#[case::_15("https", None, Some(4443), "https", 8443, ":4443")]
#[case::_16("https", None, Some(443), "https", 8443, "")]
#[case::_17("http", None, None, "https", 8443, "")]
#[case::_18("http", Some(8080), Some(4443), "https", 8443, ":8080")]
#[case::_19("http", Some(80), Some(4443), "https", 8443, "")]
fn testUrlRedirect(
    #[case] scheme: &str,
    #[case] http_port: Option<i64>,
    #[case] https_port: Option<i64>,
    #[case] request_scheme: &str,
    #[case] request_port: i64,
    #[case] expected_port: &str,
) {
    let host = "www.example.com";
    let base_url = "/base";
    let path = "/redirect-path";
    let expected_url = format!("{scheme}://{host}{expected_port}{base_url}{path}");

    let request_handle = create_request_object(
        request_scheme,
        host,
        request_port,
        base_url,
        "",
        php_array!["_route_params" => php_array![
            "path" => path,
            "scheme" => scheme,
            "httpPort" => nullable(http_port),
            "httpsPort" => nullable(https_port),
        ]],
    );
    let controller = create_redirect_controller(None, None);

    let return_value = controller
        .url_redirect_action(
            &request_handle,
            path,
            false,
            Some(scheme),
            http_port,
            https_port,
            false,
        )
        .unwrap();
    assert_redirect_url(&return_value, &expected_url);

    let return_value = controller.invoke(&request_handle).unwrap();
    assert_redirect_url(&return_value, &expected_url);
}

#[rstest]
#[case::_0("http://www.example.com/base/redirect-path", "/redirect-path", "")]
#[case::_1(
    "http://www.example.com/base/redirect-path?foo=bar",
    "/redirect-path?foo=bar",
    ""
)]
#[case::_2(
    "http://www.example.com/base/redirect-path?f.o=bar",
    "/redirect-path",
    "f.o=bar"
)]
#[case::_3(
    "http://www.example.com/base/redirect-path?f.o=bar&a.c=example",
    "/redirect-path?f.o=bar",
    "a.c=example"
)]
#[case::_4(
    "http://www.example.com/base/redirect-path?f.o=bar&a.c=example&b.z=def",
    "/redirect-path?f.o=bar",
    "a.c=example&b.z=def"
)]
fn testPathQueryParams(#[case] expected_url: &str, #[case] path: &str, #[case] query_string: &str) {
    let scheme = "http";
    let host = "www.example.com";
    let base_url = "/base";
    let port = 80;

    let request_handle = create_request_object(
        scheme,
        host,
        port,
        base_url,
        query_string,
        php_array!["_route_params" => php_array!["path" => path, "scheme" => scheme, "httpPort" => port]],
    );

    let controller = create_redirect_controller(None, None);

    let return_value = controller
        .url_redirect_action(
            &request_handle,
            path,
            false,
            Some(scheme),
            Some(port),
            None,
            false,
        )
        .unwrap();
    assert_redirect_url(&return_value, expected_url);

    let return_value = controller.invoke(&request_handle).unwrap();
    assert_redirect_url(&return_value, expected_url);
}

#[test]
fn testRedirectWithQuery() {
    let scheme = "http";
    let host = "www.example.com";
    let base_url = "/base";
    let port = 80;

    let request_handle = create_request_object(
        scheme,
        host,
        port,
        base_url,
        "b.se=zaza&f[%2525][%26][%3D][p.c]=d",
        php_array!["_route_params" => php_array!["base2" => "zaza"]],
    );
    let calls = Calls::default();
    let url_generator = url_generator(
        &calls,
        "/test",
        php_array![
            "b.se" => "zaza",
            "base2" => "zaza",
            "f" => php_array!["%25" => php_array!["&" => php_array!["=" => php_array!["p.c" => "d"]]]],
        ],
        "/test?b.se=zaza&base2=zaza&f[%2525][%26][%3D][p.c]=d",
    );

    let controller = RedirectController::new(Some(url_generator), None, None);
    assert_redirect_url(
        &controller
            .redirect_action(
                &request_handle,
                "/test",
                false,
                &IgnoreAttributes::All(false),
                false,
                true,
            )
            .unwrap(),
        "/test?b.se=zaza&base2=zaza&f[%2525][%26][%3D][p.c]=d",
    );

    request_handle.with_mut(|request| {
        request.attributes_mut().set(
            "_route_params",
            Value::Array(php_array![
                "base2" => "zaza",
                "route" => "/test",
                "ignoreAttributes" => false,
                "keepRequestMethod" => false,
                "keepQueryParams" => true,
            ]),
        );
    });
    assert_redirect_url(
        &controller.invoke(&request_handle).unwrap(),
        "/test?b.se=zaza&base2=zaza&f[%2525][%26][%3D][p.c]=d",
    );

    assert_eq!(2, calls.count());
}

#[test]
fn testRedirectWithQueryWithRouteParamsOveriding() {
    let scheme = "http";
    let host = "www.example.com";
    let base_url = "/base";
    let port = 80;

    let request_handle = create_request_object(
        scheme,
        host,
        port,
        base_url,
        "b.se=zaza",
        php_array!["_route_params" => php_array!["b.se" => "zouzou"]],
    );
    let calls = Calls::default();
    let url_generator = url_generator(
        &calls,
        "/test",
        php_array!["b.se" => "zouzou"],
        "/test?b.se=zouzou",
    );

    let controller = RedirectController::new(Some(url_generator), None, None);
    assert_redirect_url(
        &controller
            .redirect_action(
                &request_handle,
                "/test",
                false,
                &IgnoreAttributes::All(false),
                false,
                true,
            )
            .unwrap(),
        "/test?b.se=zouzou",
    );

    request_handle.with_mut(|request| {
        request.attributes_mut().set(
            "_route_params",
            Value::Array(php_array![
                "b.se" => "zouzou",
                "route" => "/test",
                "ignoreAttributes" => false,
                "keepRequestMethod" => false,
                "keepQueryParams" => true,
            ]),
        );
    });
    assert_redirect_url(
        &controller.invoke(&request_handle).unwrap(),
        "/test?b.se=zouzou",
    );

    assert_eq!(2, calls.count());
}

#[test]
fn testMissingPathOrRouteParameter() {
    assert_eq!(
        "The parameter \"path\" or \"route\" is required to configure the redirect action in \"_redirect\" routing configuration.",
        runtime_message(
            RedirectController::default().invoke(&request(php_array!["_route" => "_redirect"]))
        )
    );
}

#[test]
fn testAmbiguousPathAndRouteParameter() {
    assert_eq!(
        "Ambiguous redirection settings, use the \"path\" or \"route\" parameter, not both: \"/foo\" and \"bar\" found respectively in \"_redirect\" routing configuration.",
        runtime_message(RedirectController::default().invoke(&request(php_array![
            "_route" => "_redirect",
            "_route_params" => php_array!["path" => "/foo", "route" => "bar"],
        ])))
    );
}

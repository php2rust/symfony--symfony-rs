//! Port of Symfony\Component\Routing\Tests\Controller\RedirectControllerTest.php.
//!
//! The URL generator mock is a service object whose `generate()` checks
//! its arguments (`->with()`; `equalTo()` is loose, as PHPUnit's) and counts its calls (`->expects()`).
//! `$controller($request)` is [`RedirectController::invoke`]. Data
//! providers are `#[case]`s.
//!
//! Upstream: symfony/routing Tests/Controller/RedirectControllerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_routing::controller::redirect_controller::{
    Error, IgnoreAttributes, RedirectController,
};
use php2rs_rustfony_routing::request_context::RequestContext;
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::RouteCollection;
use php2rs_rustfony_routing::url_generator::{
    ConfigurableRequirementsInterface, ReferenceType, UrlGenerator, UrlGeneratorInterface,
};
use rstest::rstest;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dependency_injection::{Error as DiError, ErrorKind, Result as DiResult};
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
        Err(Error::HttpStatus(status) | Error::Http(status, _)) => status,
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
            "_stateless" => true,
            "_firewall" => "main",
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
fn testKeptQueryParamsCannotChooseTheHostWithBytesParseUrlReplaces() {
    let generator = ServiceObject::new("Mock_UrlGeneratorInterface")
        .implements("Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface")
        .method("generate", |_, arguments| -> DiResult<Value> {
            let domain = match &arguments[1] {
                Value::Array(parameters) => parameters.get(&"domain".into()).cloned(),
                _ => None,
            };
            let domain = domain.and_then(|domain| domain.to_php_string());
            let domain = domain.unwrap_or_else(|| "example.com".into());
            Ok(Value::string(format!(
                "http://m.{}/",
                domain.to_string_lossy()
            )))
        })
        .into_value();

    // parse_url() replaces control characters with "_", and more bytes depending on the locale
    let request = create_request_object(
        "http",
        "www.example.com",
        80,
        "",
        "domain=attacker.test%09",
        PhpArray::new(),
    );
    set_route_params(&request, PhpArray::new());

    let response = RedirectController::new(Some(generator), None, None)
        .redirect_action(
            &request,
            "target",
            false,
            &IgnoreAttributes::All(false),
            false,
            true,
        )
        .unwrap();

    assert_redirect_url(&response, "http://m.example.com/");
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

#[rstest]
#[case("", "@foo.bar", "http://www.example.com/@foo.bar")]
#[case("", ".foo.bar", "http://www.example.com/.foo.bar")]
#[case("/base", "redirect-path", "http://www.example.com/base/redirect-path")]
fn testPathWithoutLeadingSlash(
    #[case] base_url: &str,
    #[case] path: &str,
    #[case] expected_url: &str,
) {
    let request =
        create_request_object("http", "www.example.com", 80, base_url, "", PhpArray::new());
    let controller = create_redirect_controller(None, None);

    assert_redirect_url(
        &url_redirect(&controller, &request, path, None),
        expected_url,
    );

    set_route_params(&request, php_array!["path" => path]);
    assert_redirect_url(&controller.invoke(&request).unwrap(), expected_url);
}

#[rstest]
#[case("https:\\\\foo.bar", "http://www.example.com/https:\\\\foo.bar")]
#[case("https:/foo.bar", "http://www.example.com/https:/foo.bar")]
#[case("HTTP:foo.bar", "http://www.example.com/HTTP:foo.bar")]
#[case("mailto:foo@bar.com", "mailto:foo@bar.com")]
fn testUrlWithoutHost(#[case] path: &str, #[case] expected_url: &str) {
    let request = create_request_object("http", "www.example.com", 80, "", "", PhpArray::new());
    let controller = create_redirect_controller(None, None);

    assert_redirect_url(
        &url_redirect(&controller, &request, path, None),
        expected_url,
    );
}

#[rstest]
#[case("https", "https://www.example.com/home")]
#[case("HTTPS", "https://www.example.com/home")]
#[case("https:evil.example#", "http://www.example.com/home")]
#[case("javascript", "http://www.example.com/home")]
#[case("", "http://www.example.com/home")]
fn testUrlRedirectUsesOnlyHttpOrHttpsSchemes(#[case] scheme: &str, #[case] expected_url: &str) {
    let request = create_request_object(
        "http",
        "www.example.com",
        80,
        "",
        "",
        php_array!["_route_params" => php_array!["path" => "/home", "scheme" => scheme]],
    );
    let controller = create_redirect_controller(None, None);

    assert_redirect_url(
        &url_redirect(&controller, &request, "/home", Some(scheme)),
        expected_url,
    );
    assert_redirect_url(&controller.invoke(&request).unwrap(), expected_url);
}

/// `$controller->urlRedirectAction($request, $path, false, $scheme)`.
fn url_redirect(
    controller: &RedirectController,
    request: &RequestHandle,
    path: &str,
    scheme: Option<&str>,
) -> symfony_http_foundation::redirect_response::RedirectResponse {
    controller
        .url_redirect_action(request, path, false, scheme, None, None, false)
        .unwrap()
}

/// `$request->attributes->set('_route_params', $params)`.
fn set_route_params(request: &RequestHandle, params: PhpArray) {
    request.with_mut(|request| {
        request
            .attributes_mut()
            .set("_route_params", Value::Array(params));
    });
}

/// `new RedirectControllerRouter($generator)`: `generate()` is the
/// generator's, and the routes cannot be read.
fn redirect_controller_router(generator: UrlGenerator) -> Value {
    ServiceObject::new(
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Controller\\RedirectControllerRouter",
    )
    .implements("Symfony\\Component\\Routing\\RouterInterface")
    .method("generate", move |_, arguments| -> DiResult<Value> {
        let [
            Value::String(name),
            Value::Array(parameters),
            Value::Int(ABSOLUTE_URL),
        ] = arguments
        else {
            panic!("generate($name, $parameters, ABSOLUTE_URL) expected: {arguments:?}");
        };
        generator
            .generate(
                name.as_bytes(),
                parameters.clone(),
                ReferenceType::AbsoluteUrl,
            )
            .map(Value::String)
            .map_err(|e| {
                DiError::new(
                    ErrorKind::Other(e.class().name().to_owned()),
                    e.message().to_string_lossy(),
                )
            })
    })
    .into_value()
}

/// `new RequestContext('', 'GET', 'www.example.com')`.
fn context() -> RequestContext {
    RequestContext::new("", "GET", "www.example.com", "http", 80, 443, "/", "", None)
}

/// `$controller->redirectAction($request, 'target', false, false, false,
/// true)` of a request to `http://www.example.com` with `$queryString`.
fn redirect_to_target(
    generator: UrlGenerator,
    query_string: &str,
    route_params: PhpArray,
) -> Result<symfony_http_foundation::redirect_response::RedirectResponse, Error> {
    let request = create_request_object(
        "http",
        "www.example.com",
        80,
        "",
        query_string,
        PhpArray::new(),
    );
    set_route_params(&request, route_params);

    RedirectController::new(Some(redirect_controller_router(generator)), None, None)
        .redirect_action(
            &request,
            "target",
            false,
            &IgnoreAttributes::All(false),
            false,
            true,
        )
}

/// `new Route($path, $defaults, $requirements, [], $host)`.
fn route(path: &str, defaults: PhpArray, requirements: PhpArray, host: &str) -> Route {
    Route::with(
        path,
        Arguments {
            defaults,
            requirements,
            host: host.into(),
            ..Arguments::default()
        },
    )
    .unwrap()
}

#[rstest]
// a host placeholder without a requirement takes any label, whatever strict_requirements is set to
#[case::no_requirement_strict("{brand}.com", php_array![], "brand=attacker", Some(true), "http://example.com/", "/")]
#[case::no_requirement_lax("{brand}.com", php_array![], "brand=attacker", Some(false), "http://example.com/", "/")]
#[case::no_requirement_unchecked("{brand}.com", php_array![], "brand=attacker", None, "http://example.com/", "/")]
#[case::digits("{brand}.com", php_array![], "brand=2130706433", None, "http://example.com/", "/")]
// with a requirement, the check is skipped when strict_requirements is null
#[case::requirement_unchecked("m.{domain}", php_array!["domain" => "example\\.com"], "domain=attacker.test", None, "http://m.example.com/", "/")]
#[case::requirement_strict("{brand}.com", php_array!["brand" => "[a-z]{1,8}"], "brand=attacker", Some(true), "http://example.com/", "/")]
#[case::ipv4_mapped_ipv6_literal_unchecked("{domain}", php_array!["domain" => ".+"], "domain=[::ffff:185.199.108.153]", None, "http://example.com/", "/")]
#[case::ipv4_mapped_ipv6_literal_strict("{domain}", php_array!["domain" => ".+"], "domain=[::ffff:185.199.108.153]", Some(true), "http://example.com/", "/")]
#[case::nat64_ipv6_literal("{domain}", php_array![], "domain=[64:ff9b::185.199.108.153]", None, "http://example.com/", "/")]
#[case::unspecified_ipv6_literal("{domain}", php_array![], "domain=[::]", None, "http://example.com/", "/")]
#[case::requirement_rejects_alternate_values("{domain}", php_array!["domain" => "example\\.com|[a-z]+[1-8]\\.[a-z.]+"], "domain=evil8.example", Some(true), "http://example.com/", "/")]
// a query parameter that the host of the target route does not use is kept
#[case::unrelated_param("m.{domain}", php_array!["domain" => "example\\.com"], "utm_source=mail", None, "http://m.example.com/?utm_source=mail", "/")]
#[case::unrelated_param_and_host_param("m.{domain}", php_array!["domain" => "example\\.com"], "domain=attacker.test&utm_source=mail", None, "http://m.example.com/?utm_source=mail", "/")]
#[case::unrelated_param_found_in_the_host("m.{domain}", php_array![], "utm_source=example", None, "http://m.example.com/?utm_source=example", "/")]
// the query string can still fill a mandatory placeholder of the path, even one found in the host
#[case::mandatory_path_placeholder("m.{domain}", php_array!["id" => "\\d+"], "domain=attacker.test&id=5", None, "http://m.example.com/post/5", "/post/{id}")]
#[case::path_placeholder_found_in_the_host("m.{domain}", php_array!["domain" => "example\\.com", "section" => "[a-z]+"], "section=example", Some(true), "http://m.example.com/example", "/{section}")]
fn testKeptQueryParamsCannotChooseTheHost(
    #[case] host: &str,
    #[case] requirements: PhpArray,
    #[case] query_string: &str,
    #[case] strict_requirements: Option<bool>,
    #[case] expected_url: &str,
    #[case] path: &str,
) {
    let mut routes = RouteCollection::new();
    routes.add(
        "target",
        route(
            path,
            php_array!["domain" => "example.com", "brand" => "example"],
            requirements,
            host,
        ),
        0,
    );

    let mut generator = UrlGenerator::new(routes, context(), None, None);
    generator.set_strict_requirements(strict_requirements);

    assert_redirect_url(
        &redirect_to_target(generator, query_string, PhpArray::new()).unwrap(),
        expected_url,
    );
}

#[test]
fn testKeptQueryParamsCannotFillAHostPlaceholderWithoutDefault() {
    let mut routes = RouteCollection::new();
    routes.add(
        "target",
        route(
            "/",
            PhpArray::new(),
            PhpArray::new(),
            "{tenant}.example.com",
        ),
        0,
    );

    let generator = UrlGenerator::new(routes, context(), None, None);

    match redirect_to_target(generator, "tenant=attacker", PhpArray::new()) {
        Err(Error::Router(e)) => assert_eq!(
            "Symfony\\Component\\Routing\\Exception\\MissingMandatoryParametersException",
            e.class()
        ),
        other => panic!("MissingMandatoryParametersException expected, got {other:?}"),
    }
}

#[rstest]
#[case::requirement_strict(Some(true))]
#[case::requirement_lax(Some(false))]
fn testKeptQueryParamsThatCannotGenerateAUrl(#[case] strict_requirements: Option<bool>) {
    let mut routes = RouteCollection::new();
    routes.add(
        "target",
        route(
            "/post/{id}",
            PhpArray::new(),
            php_array!["id" => "\\d+"],
            "",
        ),
        0,
    );

    let mut generator = UrlGenerator::new(routes, context(), None, None);
    generator.set_strict_requirements(strict_requirements);

    assert_eq!(
        404,
        http_status(redirect_to_target(generator, "id=abc", PhpArray::new()))
    );
}

#[rstest]
// a mandatory placeholder of the target route is still filled from the query string
#[case::mandatory("/post/{id}", php_array![], php_array!["id" => "\\d+"], "id=5", "http://www.example.com/post/5")]
#[case::with_a_default("/post/{id}", php_array!["id" => "1"], php_array!["id" => "\\d+"], "id=5", "http://www.example.com/post/5")]
#[case::and_an_unrelated_param("/post/{id}", php_array![], php_array!["id" => "\\d+"], "id=5&utm_source=mail", "http://www.example.com/post/5?utm_source=mail")]
#[case::locale("/{_locale}/home", php_array!["_locale" => "en"], php_array!["_locale" => "en|fr"], "_locale=fr", "http://www.example.com/fr/home")]
fn testKeptQueryParamsStillFillThePath(
    #[case] path: &str,
    #[case] defaults: PhpArray,
    #[case] requirements: PhpArray,
    #[case] query_string: &str,
    #[case] expected_url: &str,
) {
    let mut routes = RouteCollection::new();
    routes.add("target", route(path, defaults, requirements, ""), 0);

    let generator = UrlGenerator::new(routes, context(), None, None);

    assert_redirect_url(
        &redirect_to_target(generator, query_string, PhpArray::new()).unwrap(),
        expected_url,
    );
}

/// The hosts of the `en`, `fr` and `fr_CA` routes.
const LOCALE_IN_HOST: [&str; 3] = [
    "example.{_locale}",
    "example.{_locale}",
    "example.{_locale}",
];
const HOST_PER_LOCALE: [&str; 3] = ["www.example.com", "www.example.fr", "www.example.ca"];
const HOST_PER_MARKET: [&str; 3] = [
    "shop.example.{market}",
    "{_locale}.example.com",
    "{_locale}.example.com",
];

#[rstest]
#[case::locale_in_the_host(LOCALE_IN_HOST, "_locale=fr", "http://example.fr/a-propos", None)]
#[case::locale_with_a_suffix_in_the_host(
    LOCALE_IN_HOST,
    "_locale=fr_attacker.test",
    "http://example.fr/a-propos",
    None
)]
#[case::locale_left_to_the_default_one_in_the_host(
    LOCALE_IN_HOST,
    "_locale=0",
    "http://example.en/about",
    None
)]
#[case::regional_locale_in_the_host(
    LOCALE_IN_HOST,
    "_locale=fr_CA",
    "http://example.fr_CA/a-propos-ca",
    None
)]
#[case::regional_locale_with_a_suffix_in_the_host(
    LOCALE_IN_HOST,
    "_locale=fr_CA_attacker.test",
    "http://example.fr/a-propos",
    None
)]
#[case::host_per_locale(HOST_PER_LOCALE, "_locale=fr", "http://www.example.fr/a-propos", None)]
#[case::host_per_locale_locale_with_a_region(
    HOST_PER_LOCALE,
    "_locale=fr_FR",
    "http://www.example.fr/a-propos",
    None
)]
#[case::host_per_regional_locale(
    HOST_PER_LOCALE,
    "_locale=fr_CA",
    "http://www.example.ca/a-propos-ca",
    None
)]
#[case::host_placeholder_of_the_default_locale(
    HOST_PER_MARKET,
    "market=attacker.test",
    "http://shop.example.com/about",
    None
)]
#[case::host_placeholder_of_another_locale(
    HOST_PER_MARKET,
    "_locale=fr_FR&market=attacker.test",
    "http://fr.example.com/a-propos?market=attacker.test",
    None
)]
#[case::locale_of_the_source_route_with_a_suffix(
    LOCALE_IN_HOST,
    "",
    "http://example.fr/a-propos",
    Some("fr_attacker.test")
)]
#[case::locale_of_the_source_route_with_a_suffix_and_a_query_string(
    LOCALE_IN_HOST,
    "utm_source=mail",
    "http://example.fr/a-propos?utm_source=mail",
    Some("fr_attacker.test")
)]
fn testParamsSelectingALocalizedRoute(
    #[case] hosts: [&str; 3],
    #[case] query_string: &str,
    #[case] expected_url: &str,
    #[case] locale_param: Option<&str>,
) {
    let mut routes = RouteCollection::new();
    for ((locale, path), host) in [
        ("en", "/about"),
        ("fr", "/a-propos"),
        ("fr_CA", "/a-propos-ca"),
    ]
    .into_iter()
    .zip(hosts)
    {
        routes.add(
            format!("target.{locale}").as_str(),
            route(
                path,
                php_array!["_locale" => locale, "_canonical_route" => "target", "market" => "com"],
                php_array!["_locale" => locale],
                host,
            ),
            0,
        );
    }

    let mut generator = UrlGenerator::new(routes, context(), None, Some("en".into()));
    generator.set_strict_requirements(None);

    let route_params = locale_param.map_or_default(|locale| php_array!["_locale" => locale]);
    assert_redirect_url(
        &redirect_to_target(generator, query_string, route_params).unwrap(),
        expected_url,
    );
}

#[test]
fn testKeptQueryParamsAreCheckedAgainWhenOneIsLeftOut() {
    let mut routes = RouteCollection::new();
    routes.add(
        "target",
        route(
            "/shop",
            php_array!["market" => "com"],
            PhpArray::new(),
            "shop.example.{market}",
        ),
        0,
    );
    routes.add(
        "target.fr",
        route(
            "/boutique",
            php_array!["_locale" => "fr", "_canonical_route" => "target"],
            php_array!["_locale" => "fr"],
            "{_locale}.example.com",
        ),
        0,
    );

    let mut generator = UrlGenerator::new(routes, context(), None, Some("en".into()));
    generator.set_strict_requirements(None);

    assert_redirect_url(
        &redirect_to_target(
            generator,
            "_locale=fr&market=attacker.test&utm_source=mail",
            PhpArray::new(),
        )
        .unwrap(),
        "http://shop.example.com/shop?utm_source=mail",
    );
}

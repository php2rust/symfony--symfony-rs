//! Port of `Tests/Authentication/DefaultAuthenticationSuccessHandlerTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authentication/DefaultAuthenticationSuccessHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::authentication::{
    AuthenticationSuccessHandlerInterface, DefaultAuthenticationSuccessHandler,
};
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::{NullToken, TokenRef};

use crate::common::mock_session;
use crate::http_utils_test::get_url_generator;

/// `new HttpUtils($urlGenerator)`, `generate()` returning
/// `http://localhost/login`.
fn http_utils() -> Arc<HttpUtils> {
    Arc::new(HttpUtils::new(
        get_url_generator("http://localhost/login"),
        None,
        None,
        None,
    ))
}

fn token() -> TokenRef {
    Arc::new(NullToken)
}

/// `Request::create($uri, 'GET', [], [], [], $server)`.
fn create(uri: &str, server: PhpArray) -> Request {
    Request::create_with(
        uri,
        Create {
            server,
            ..Default::default()
        },
    )
    .unwrap()
}

/// `Request::create($uri, 'POST', [], [], [], $server)`.
fn post(uri: &str, server: PhpArray) -> Request {
    Request::create_with(
        uri,
        Create {
            method: Some("POST".into()),
            server,
            ..Create::default()
        },
    )
    .unwrap()
}

fn referer(referer: &str) -> PhpArray {
    php_array!["HTTP_REFERER" => referer]
}

/// `$handler->onAuthenticationSuccess($request, new NullToken())->getTargetUrl()`.
fn target_url(handler: &DefaultAuthenticationSuccessHandler, request: &RequestHandle) -> String {
    let response = handler
        .on_authentication_success(request, &token())
        .unwrap()
        .unwrap();
    response.with(|r| {
        r.redirect_target_url()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    })
}

#[rstest]
#[case::default(create("/", PhpArray::new()), PhpArray::new(), "/")]
#[case::forced_target_path(
    create("/", PhpArray::new()),
    php_array!["always_use_default_target_path" => true, "default_target_path" => "/dashboard"],
    "/dashboard"
)]
#[case::target_path_as_query_string(
    create("/?_target_path=/dashboard", PhpArray::new()),
    PhpArray::new(),
    "/dashboard"
)]
#[case::target_path_name_as_query_string_is_customized(
    create("/?_my_target_path=/dashboard", PhpArray::new()),
    php_array!["target_path_parameter" => "_my_target_path"],
    "/dashboard"
)]
#[case::target_path_name_as_query_string_is_customized_and_nested(
    create("/?_target_path[value]=/dashboard", PhpArray::new()),
    php_array!["target_path_parameter" => "_target_path[value]"],
    "/dashboard"
)]
#[case::target_path_as_referer(
    create("/", referer("http://localhost/dashboard")),
    php_array!["use_referer" => true],
    "/dashboard"
)]
#[case::target_path_as_referer_is_ignored_if_not_configured(
    create("/", referer("http://localhost/dashboard")),
    PhpArray::new(),
    "/"
)]
#[case::target_path_as_referer_when_referer_not_set(create("/", PhpArray::new()), php_array!["use_referer" => true], "/")]
#[case::target_path_as_referer_when_referer_is_question_mark(
    create("/", referer("?")),
    php_array!["use_referer" => true],
    "/"
)]
#[case::target_path_should_be_different_than_login_url(
    create("/", referer("http://localhost/login")),
    php_array!["use_referer" => true, "login_path" => "/login"],
    "/"
)]
#[case::target_path_should_be_different_than_login_url_query_string_does_not_matter(
    create("/", referer("http://localhost/login?t=1&p=2")),
    php_array!["use_referer" => true, "login_path" => "/login"],
    "/"
)]
#[case::target_path_should_be_different_than_login_url_login_path_as_a_route(
    create("/", referer("http://localhost/login?t=1&p=2")),
    php_array!["use_referer" => true, "login_path" => "login_route"],
    "/"
)]
#[case::target_path_should_be_different_than_the_current_url(
    post("/login_check", referer("http://localhost/login_check")),
    php_array!["use_referer" => true],
    "/"
)]
#[case::target_path_should_be_different_than_the_current_url_query_string_does_not_matter(
    post("/login_check?a=1", referer("http://localhost/login_check?t=1&p=2")),
    php_array!["use_referer" => true],
    "/"
)]
#[case::target_path_should_be_different_than_the_current_url_base_url_is_taken_into_account(
    post(
        "/app/login_check",
        php_array![
            "SCRIPT_FILENAME" => "/var/www/app/index.php",
            "SCRIPT_NAME" => "/app/index.php",
            "HTTP_REFERER" => "http://localhost/app/login_check",
        ],
    ),
    php_array!["use_referer" => true],
    "/app/"
)]
fn testRequestRedirections(
    #[case] request: Request,
    #[case] options: PhpArray,
    #[case] redirected_url: &str,
) {
    let handler = DefaultAuthenticationSuccessHandler::new(http_utils(), &options, None);
    if request.has_session(false) {
        handler.set_firewall_name("admin");
    }

    assert_eq!(
        format!("http://localhost{redirected_url}"),
        target_url(&handler, &Handle::new(request))
    );
}

#[test]
fn testRequestRedirectionsWithTargetPathInSessions() {
    let session = mock_session();
    session
        .set(
            "_security.admin.target_path",
            Value::from("/admin/dashboard"),
        )
        .unwrap();
    let mut request = create("/", PhpArray::new());
    request.set_session(session.clone());

    let handler = DefaultAuthenticationSuccessHandler::new(http_utils(), &PhpArray::new(), None);
    handler.set_firewall_name("admin");

    assert_eq!(
        "http://localhost/admin/dashboard",
        target_url(&handler, &Handle::new(request))
    );
    assert!(!session.has("_security.admin.target_path").unwrap());
}

/// The session mock that must not be read becomes a session holding a
/// target path: a read would redirect there, a removal would drop it.
#[test]
fn testStatelessRequestRedirections() {
    let session = mock_session();
    session
        .set(
            "_security.admin.target_path",
            Value::from("/admin/dashboard"),
        )
        .unwrap();
    let mut request = create("/", PhpArray::new());
    request.set_session(session.clone());
    request
        .attributes_mut()
        .set("_stateless", Value::from(true));

    let handler = DefaultAuthenticationSuccessHandler::new(http_utils(), &PhpArray::new(), None);
    handler.set_firewall_name("admin");

    assert_eq!(
        "http://localhost/",
        target_url(&handler, &Handle::new(request))
    );
    assert!(session.has("_security.admin.target_path").unwrap());
}

/// `createMock(LoggerInterface::class)`, keeping the `debug()` messages.
#[derive(Default)]
struct DebugLogger {
    messages: Mutex<Vec<String>>,
}

impl LoggerInterface for DebugLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        if level == LogLevel::Debug {
            self.messages.lock().unwrap().push(message.to_owned());
        }
    }
}

#[test]
fn testTargetPathFromRequestWithInvalidUrl() {
    let options = php_array!["target_path_parameter" => "_my_target_path"];
    let mut request = create("/", PhpArray::new());
    request
        .attributes_mut()
        .set("_my_target_path", Value::from("some_route_name"));
    let logger = Arc::new(DebugLogger::default());

    let handler = DefaultAuthenticationSuccessHandler::new(
        Arc::new(HttpUtils::new(get_url_generator(""), None, None, None)),
        &options,
        Some(logger.clone()),
    );
    handler
        .on_authentication_success(&Handle::new(request), &token())
        .unwrap();

    assert_eq!(
        vec!["Ignoring query parameter \"_my_target_path\": not a valid URL.".to_owned()],
        *logger.messages.lock().unwrap()
    );
}

#[test]
fn testTargetPathWithAbsoluteUrlFromRequest() {
    let options = php_array!["target_path_parameter" => "_my_target_path"];
    let mut request = create("/", PhpArray::new());
    request.attributes_mut().set(
        "_my_target_path",
        Value::from("https://localhost/some-path"),
    );

    let handler = DefaultAuthenticationSuccessHandler::new(
        Arc::new(HttpUtils::new(get_url_generator(""), None, None, None)),
        &options,
        None,
    );

    assert_eq!(
        "https://localhost/some-path",
        target_url(&handler, &Handle::new(request))
    );
}

#[test]
fn testTargetPathFromRequestWithoutHostIsIgnored() {
    for target_path in [
        "http",
        "httpx",
        "https:",
        "http:///some-path",
        "http:80",
        "httpx:8080",
    ] {
        let mut request = create("/", PhpArray::new());
        request
            .attributes_mut()
            .set("_target_path", Value::from(target_path));

        // a request to the generator would give this URL
        let handler = DefaultAuthenticationSuccessHandler::new(
            Arc::new(HttpUtils::new(
                get_url_generator("/generated"),
                None,
                None,
                None,
            )),
            &PhpArray::new(),
            None,
        );

        assert_eq!(
            "http://localhost/",
            target_url(&handler, &Handle::new(request))
        );
    }
}

#[test]
fn testTargetPathWithCustomHttpSchemeFromRequest() {
    for target_path in [
        "http+app://client/return",
        "httpx://localhost/some-path",
        "https+app://client/return",
    ] {
        let mut request = create("/", PhpArray::new());
        request
            .attributes_mut()
            .set("_target_path", Value::from(target_path));

        let handler = DefaultAuthenticationSuccessHandler::new(
            Arc::new(HttpUtils::default()),
            &PhpArray::new(),
            None,
        );

        assert_eq!(target_path, target_url(&handler, &Handle::new(request)));
    }
}

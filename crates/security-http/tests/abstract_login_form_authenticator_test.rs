//! Port of `Tests/Authenticator/AbstractLoginFormAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AbstractLoginFormAuthenticatorTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_security_http::authenticator::abstract_login_form_authenticator;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};

use crate::common::{collect_unsupported_reasons, create_request};

/// `Request::create($uri, 'POST', [], [], [], $server)` with the server
/// variables of a front controller at `script_name`.
fn request(uri: &str, script_name: &str) -> Request {
    Request::create_with(
        uri,
        Create {
            method: Some("POST".into()),
            server: php_array![
                "DOCUMENT_ROOT" => "/var/www/app/public",
                "PHP_SELF" => script_name,
                "SCRIPT_FILENAME" => "/var/www/app/public/index.php",
                "SCRIPT_NAME" => script_name,
            ],
            ..Default::default()
        },
    )
    .unwrap()
}

/// `ConcreteFormAuthenticator($loginUrl)->supports($request)`: the
/// default `supports()` with the login URL.
#[rstest]
#[case::login("/login", "http://localhost/login", "/index.php", true)]
#[case::other_path("/login", "http://localhost/somepath", "/index.php", false)]
#[case::folder_login(
    "/folder/login",
    "http://localhost/folder/login",
    "/folder/index.php",
    true
)]
#[case::folder_other_path(
    "/folder/login",
    "http://localhost/folder/somepath",
    "/folder/index.php",
    false
)]
#[case::front_controller_login(
    "/index.php/login",
    "http://localhost/index.php/login",
    "/index.php",
    true
)]
#[case::front_controller_other_path(
    "/index.php/login",
    "http://localhost/index.php/somepath",
    "/index.php",
    false
)]
fn testSupports(
    #[case] login_url: &str,
    #[case] uri: &str,
    #[case] script_name: &str,
    #[case] expected: bool,
) {
    let mut request = request(uri, script_name);
    assert_eq!(
        expected,
        abstract_login_form_authenticator::supports(&mut request, login_url.as_bytes()).unwrap()
    );
}

#[test]
fn testUnsupportedReasons() {
    for (uri, method, expected_reasons) in [
        (
            "/login",
            "GET",
            vec!["the request method is \"GET\", and only POST is supported"],
        ),
        (
            "/somepath",
            "POST",
            vec!["the request path \"/somepath\" does not match the login URL \"/login\""],
        ),
        ("/login", "POST", vec![]),
    ] {
        let request = create_request(uri, method, PhpArray::new());
        let reasons = collect_unsupported_reasons(&request);

        assert_eq!(
            expected_reasons.is_empty(),
            request
                .with_mut(|r| abstract_login_form_authenticator::supports(r, b"/login"))
                .unwrap()
        );
        assert_eq!(expected_reasons, reasons.all());
    }
}

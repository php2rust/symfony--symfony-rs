//! `Tests\EntryPoint\RedirectAuthenticationEntryPointTest`.
//!
//! Upstream: symfony/security-http Tests/EntryPoint/RedirectAuthenticationEntryPointTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_security_http::entry_point::{
    AuthenticationEntryPointInterface, RedirectAuthenticationEntryPoint,
};
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use rstest::rstest;
use symfony_http_foundation::response::Response;
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use crate::common::{create_request, http_utils};
use crate::http_utils_test::StubGenerator;

fn start(http_utils: Arc<HttpUtils>, path: &str, exception: Option<&Error>) -> Response {
    RedirectAuthenticationEntryPoint::new(http_utils, path)
        .start(
            &create_request("https://example.com/admin", "GET", PhpArray::new()),
            exception,
        )
        .unwrap()
}

fn target_url(response: &Response) -> String {
    response
        .redirect_target_url()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[rstest]
fn testStartRedirectsToThePath() {
    let exception = Error::new(Class::Authentication, "");
    let response = start(http_utils(), "/login", Some(&exception));

    assert_eq!(302, response.get_status_code());
    assert_eq!("https://example.com/login", target_url(&response));
}

#[rstest]
fn testStartRedirectsToTheAbsoluteUrl() {
    let http_utils = HttpUtils::new(None, None, Some("{^https?://%s$}i"), None);

    let response = start(Arc::new(http_utils), "https://sso.example.com/login", None);

    assert_eq!("https://sso.example.com/login", target_url(&response));
}

#[rstest]
fn testStartRedirectsToTheRoute() {
    let url_generator = Arc::new(StubGenerator::expecting(
        "https://example.com/login",
        ("app_login", PhpArray::new(), ReferenceType::AbsoluteUrl),
    ));
    let http_utils = HttpUtils::new(Some(url_generator.clone()), None, None, None);

    let response = start(Arc::new(http_utils), "app_login", None);

    assert_eq!("https://example.com/login", target_url(&response));
    assert_eq!(1, url_generator.calls());
}

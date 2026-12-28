//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\FirewallEntryPointTest.php.
//!
//! Upstream: symfony/security-bundle Tests/Functional/FirewallEntryPointTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;

use super::app::{data, with_test_case};
use super::bundles::RESPONSE_TEXT;

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\FirewallEntryPointTest";

/// The status, content and location of `GET /secure/resource`, for the
/// test `name`.
fn response(name: &str, root_config: &str) -> Option<(i64, String, Option<String>)> {
    with_test_case(CLASS, name, |case| {
        let client = case
            .create_client(
                &php_array![
                    "test_case" => "FirewallEntryPoint",
                    "root_config" => root_config,
                ],
                &PhpArray::new(),
            )
            .expect("createClient");
        client.with_mut(|browser| {
            browser
                .request("GET", "/secure/resource", RequestOptions::default())
                .expect("request");
            let response = browser.get_response().expect("getResponse");
            response.with(|r| {
                (
                    r.get_status_code(),
                    r.get_content()
                        .map_or_default(|c| c.to_string_lossy().into_owned()),
                    r.headers()
                        .get("Location", None)
                        .map(|l| l.to_string_lossy().into_owned()),
                )
            })
        })
    })
}

#[test]
fn testItUsesTheConfiguredEntryPointFromTheExceptionListenerWithFormLoginAndNoCredentials() {
    let Some((_, content, _)) = response(
        "testItUsesTheConfiguredEntryPointFromTheExceptionListenerWithFormLoginAndNoCredentials",
        "config_form_login.yml",
    ) else {
        return;
    };
    assert_eq!(RESPONSE_TEXT, content, "Custom entry point wasn't started");
}

#[test]
fn testEntryPointPathRedirectsToAnAbsoluteUrl() {
    let Some((status, _, location)) = response(
        "testEntryPointPathRedirectsToAnAbsoluteUrl",
        "config_entry_point_path.yml",
    ) else {
        return;
    };
    assert_eq!(302, status);
    assert_eq!(Some("https://sso.example.com/login"), location.as_deref());
}

#[test]
fn the_responses_are_php_s() {
    for root_config in ["config_form_login.yml", "config_entry_point_path.yml"] {
        let Some((status, content, _)) = response(root_config, root_config) else {
            return;
        };
        let recorded = &data(CLASS).expect("recorded")["kernels"][root_config]["requests"][0];
        assert_eq!(recorded[2].as_i64(), Some(status));
        assert_eq!(recorded[3].as_str(), Some(content.as_str()));
    }
}

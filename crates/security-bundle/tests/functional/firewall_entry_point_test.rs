//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\FirewallEntryPointTest.php.
//!
//! Upstream: symfony/security-bundle Tests/Functional/FirewallEntryPointTest.php

use php_value::{PhpArray, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;

use super::app::{data, with_test_case};
use super::bundles::RESPONSE_TEXT;

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\FirewallEntryPointTest";

/// The status and content of `GET /secure/resource`.
fn response() -> Option<(i64, String)> {
    with_test_case(
        CLASS,
        "testItUsesTheConfiguredEntryPointFromTheExceptionListenerWithFormLoginAndNoCredentials",
        |case| {
            let client = case
                .create_client(
                    &php_array![
                        "test_case" => "FirewallEntryPoint",
                        "root_config" => "config_form_login.yml",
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
                    )
                })
            })
        },
    )
}

#[test]
fn testItUsesTheConfiguredEntryPointFromTheExceptionListenerWithFormLoginAndNoCredentials() {
    let Some((_, content)) = response() else {
        return;
    };
    assert_eq!(RESPONSE_TEXT, content, "Custom entry point wasn't started");
}

#[test]
fn the_response_is_php_s() {
    let Some((status, content)) = response() else {
        return;
    };
    let recorded =
        &data(CLASS).expect("recorded")["kernels"]["config_form_login.yml"]["requests"][0];
    assert_eq!(recorded[2].as_i64(), Some(status));
    assert_eq!(recorded[3].as_str(), Some(content.as_str()));
}

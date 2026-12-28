//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ErrorHandlerWebTestCase.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `ErrorHandler`
//! test case (`functional_app`): `FrameworkBundle`'s `errors` routes under
//! `/_error`, without debug. The response is also compared with PHP's
//! (`data/functional/ErrorHandler.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ErrorHandlerWebTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;

use super::functional_app::{data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ErrorHandlerWebTestCase";

#[test]
fn testHtmlErrorResponseOnCliContext() {
    let recorded = &data("ErrorHandler").expect("recorded")["kernels"]["config.yml"]["responses"]["/_error/500.html"];
    with_test_case(CLASS, "testHtmlErrorResponseOnCliContext", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "ErrorHandler", "root_config" => "config.yml", "debug" => false],
                &PhpArray::new(),
            )
            .expect("createClient");
        let (status, content) = client.with_mut(|browser| {
            browser
                .request("GET", "/_error/500.html", RequestOptions::default())
                .expect("request");
            let response = browser.get_response().expect("getResponse");
            response.with(|r| {
                (
                    r.get_status_code(),
                    r.get_content()
                        .map_or_default(|c| c.to_string_lossy().into_owned()),
                )
            })
        });

        assert_eq!(500, status);
        assert!(content.contains("<!DOCTYPE html>"));
        assert!(content.contains("Oops! An Error Occurred"));
        // PHP's response to the same request.
        assert_eq!(recorded[0].as_i64(), Some(status));
        assert_eq!(recorded[1].as_str(), Some(content.as_str()));
    });
}

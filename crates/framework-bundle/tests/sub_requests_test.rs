//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SubRequestsTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Session` test
//! case (`functional_app`); `SubRequestController` is
//! `functional_sub_request_controller`, with
//! `SubRequestServiceResolutionController` (test case
//! `ControllerServiceResolution`). The responses are also compared with
//! PHP's (`data/functional/Session.json`,
//! `data/functional/ControllerServiceResolution.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SubRequestsTest.php
#![allow(non_snake_case)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_http_kernel::program;

use super::functional_app::{data, with_test_case};
use super::functional_sub_request_controller::{
    sub_request_controller_program, sub_request_service_resolution_controller_program,
};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SubRequestsTest";

#[test]
fn testStateAfterSubRequest() {
    program::declare(sub_request_controller_program());
    with_test_case(CLASS, "testStateAfterSubRequest", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "Session", "root_config" => "config.yml"],
                &PhpArray::new(),
            )
            .expect("createClient");
        let content = client.with_mut(|browser| {
            browser
                .request(
                    "GET",
                    "https://localhost/subrequest/en",
                    RequestOptions::default(),
                )
                .expect("request");
            let response = browser.get_response().expect("getResponse");
            response.with(|r| {
                r.get_content()
                    .map_or_default(|c| c.to_string_lossy().into_owned())
            })
        });

        assert_eq!(
            "--fr/json--en/html--fr/json--http://localhost/subrequest/fragment/en",
            content
        );
        // PHP's response to the same request.
        let recorded = &data("Session").expect("recorded")["kernels"]["config.yml"]["responses"]["https://localhost/subrequest/en"];
        assert_eq!(recorded[1].as_str(), Some(content.as_str()));
    });
}

#[test]
fn testSubRequestControllerServicesAreResolved() {
    program::declare(sub_request_service_resolution_controller_program());
    with_test_case(
        CLASS,
        "testSubRequestControllerServicesAreResolved",
        |case| {
            let client = case
            .create_client(
                &php_array!["test_case" => "ControllerServiceResolution", "root_config" => "config.yml"],
                &PhpArray::new(),
            )
            .expect("createClient");
            let content = client.with_mut(|browser| {
                browser
                    .request(
                        "GET",
                        "https://localhost/subrequest",
                        RequestOptions::default(),
                    )
                    .expect("request");
                let response = browser.get_response().expect("getResponse");
                response.with(|r| {
                    r.get_content()
                        .map_or_default(|c| c.to_string_lossy().into_owned())
                })
            });

            assert_eq!("---", content);
            // PHP's response to the same request.
            let recorded = &data("ControllerServiceResolution").expect("recorded")["kernels"]["config.yml"]
                ["responses"]["https://localhost/subrequest"];
            assert_eq!(recorded[1].as_str(), Some(content.as_str()));
        },
    );
}

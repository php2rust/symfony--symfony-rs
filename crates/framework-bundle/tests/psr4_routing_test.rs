//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\Psr4RoutingTest.php.
//!
//! The `Psr4Routing` test case imports `TestBundle`'s controller directory
//! with the PSR-4 attribute loader (`path` and `namespace`); the test is
//! `AbstractAttributeRoutingTestCase`'s (`annotated_controller_test`). The
//! responses are also compared with PHP's
//! (`data/functional/Psr4Routing.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Psr4RoutingTest.php
#![allow(non_snake_case)]

use super::annotated_controller_test::{ROUTES, annotated_controller};
use super::functional_app::data;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Psr4RoutingTest";

/// `getTestCaseApp()`.
const TEST_CASE_APP: &str = "Psr4Routing";

#[test]
fn testAnnotatedController() {
    let recorded = &data(TEST_CASE_APP).expect("recorded")["kernels"]["config.yml"];
    for (i, (path, expected_value)) in ROUTES.into_iter().enumerate() {
        let Some((status, content, url)) =
            annotated_controller(CLASS, TEST_CASE_APP, &format!("route{i}"), path)
        else {
            return;
        };
        assert_eq!(200, status, "{path}");
        assert_eq!(expected_value, content, "{path}");
        assert_eq!("/annotated/create-transaction", url, "{path}");
        // PHP's response to the same request, and its generated URL.
        let expected = &recorded["responses"][format!("/annotated{path}")];
        assert_eq!(expected[0].as_i64(), Some(status), "{path}");
        assert_eq!(expected[1].as_str(), Some(content.as_str()), "{path}");
        assert_eq!(recorded["generated"].as_str(), Some(url.as_str()), "{path}");
    }
}

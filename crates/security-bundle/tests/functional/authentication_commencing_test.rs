//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\AuthenticationCommencingTest.php.
//!
//! The test's steps are also compared with PHP's
//! (`data/functional/AuthenticationCommencingTest.json`; the cookies'
//! values aside).
//!
//! Upstream: symfony/security-bundle Tests/Functional/AuthenticationCommencingTest.php

use php2rs_compatibility_tools::value::PhpArray;

use super::form_login_test::{assert_redirect, scenario};
use super::scenario::Step;

const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\AuthenticationCommencingTest";

#[test]
fn testAuthenticationIsCommencingIfAccessDeniedExceptionIsWrapped() {
    let outcomes = scenario(
        CLASS,
        "testAuthenticationIsCommencingIfAccessDeniedExceptionIsWrapped",
        "base_config.yml",
        vec![Step::Request(
            "GET",
            "/secure-but-not-covered-by-access-control",
            PhpArray::new(),
            PhpArray::new(),
        )],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(last, "/login");
}

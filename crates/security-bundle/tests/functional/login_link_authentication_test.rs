//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\LoginLinkAuthenticationTest.php.
//!
//! The steps are also compared with PHP's
//! (`data/functional/LoginLinkAuthenticationTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/LoginLinkAuthenticationTest.php

use php_value::{Value, php_array};

use super::app::with_test_case;
use super::scenario::{Outcome, Step, assert_recorded, run_with};

const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\LoginLinkAuthenticationTest";

#[test]
fn testLoginLinkSuccess() {
    with_test_case(CLASS, "testLoginLinkSuccess", |case| {
        let outcomes = run_with(
            case,
            "LoginLink",
            "config.yml",
            true,
            vec![
                Step::LoginLink("/get-login-link", "weaverryan", "foo"),
                Step::RequestLink,
                Step::RequestLink,
                Step::RequestLink,
            ],
        );
        let Outcome::Bools(contains) = &outcomes[0] else {
            panic!("createLoginLink(): {:?}", outcomes[0]);
        };
        assert_eq!(&vec![true, true, true], contains);
        assert_eq!(200, outcomes[1].status());
        let content =
            php_value::json::decode_assoc(outcomes[1].content().as_bytes(), 512, false)
                .expect("JSON content");
        assert_eq!(
            Value::Array(php_array!["message" => "Welcome weaverryan!"]),
            content
        );
        assert_eq!(200, outcomes[2].status());
        assert_eq!(
            302,
            outcomes[3].status(),
            "Should redirect with an error because max uses are only 2"
        );
        assert_recorded(CLASS, "testLoginLinkSuccess", &outcomes);
    });
}

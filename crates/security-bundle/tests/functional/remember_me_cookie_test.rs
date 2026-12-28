//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\RememberMeCookieTest.php.
//!
//! Each case's response is also compared with PHP's
//! (`data/functional/RememberMeCookieTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/RememberMeCookieTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use rstest::rstest;

use super::app::with_test_case;
use super::scenario::{Outcome, Step, assert_recorded, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\RememberMeCookieTest";

/// The login of the test with `root_config`, over HTTPS or not: the
/// response.
fn login(name: &str, root_config: &str, https: bool) -> Option<Outcome> {
    let scenario = format!("{name} {}", if https { "https" } else { "http" });
    with_test_case(CLASS, &scenario.replace(' ', "-"), |case| {
        let outcomes = run(
            case,
            "RememberMeCookie",
            root_config,
            vec![Step::Request(
                "POST",
                "/login",
                php_array!["_username" => "test", "_password" => "test"],
                php_array!["HTTPS" => Value::Int(i64::from(https))],
            )],
        );
        assert_recorded(CLASS, &scenario, &outcomes);
        outcomes.into_iter().next().expect("the response")
    })
}

// getSessionRememberMeSecureCookieFlagAutoHttpsMap()
#[rstest]
#[case::https(true, true)]
#[case::http(false, false)]
fn testSessionRememberMeSecureCookieFlagAuto(
    #[case] https: bool,
    #[case] expected_secure_flag: bool,
) {
    let Some(response) = login(
        "testSessionRememberMeSecureCookieFlagAuto",
        "config.yml",
        https,
    ) else {
        return;
    };
    let cookie = response.cookie("REMEMBERME").expect("REMEMBERME");
    assert_eq!(expected_secure_flag, cookie.4);
}

#[rstest]
#[case::https(true, true)]
#[case::http(false, false)]
fn testRememberMeCookieDefaults(#[case] https: bool, #[case] expected_secure_flag: bool) {
    let Some(response) = login("testRememberMeCookieDefaults", "config_defaults.yml", https) else {
        return;
    };
    let cookie = response.cookie("REMEMBERME").expect("REMEMBERME");
    assert_eq!(expected_secure_flag, cookie.4);
    // Cookie::SAMESITE_LAX
    assert_eq!(Some("lax"), cookie.6.as_deref());
}

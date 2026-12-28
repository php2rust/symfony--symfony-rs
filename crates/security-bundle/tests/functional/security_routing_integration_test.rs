//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\SecurityRoutingIntegrationTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/SecurityRoutingIntegrationTest.json`; the cookies'
//! values aside). A test's clients are made in the order upstream makes
//! them (`createClient()`, `ensureKernelShutdown()`), then used by
//! index ([`Step::UseClient`]).
//!
//! Upstream: symfony/security-bundle Tests/Functional/SecurityRoutingIntegrationTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use rstest::rstest;

use super::form_login_test::{assert_redirect, get, scenario};
use super::scenario::{Outcome, Step};

const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\SecurityRoutingIntegrationTest";

/// The login form of `/login`, submitted with `johannes`'s credentials.
fn login() -> Vec<Step> {
    vec![
        get("/login"),
        Step::Submit(
            "login",
            php_array!["_username" => "johannes", "_password" => "test"],
        ),
    ]
}

/// `assertAllowed()`: the request found no route (404).
fn assert_allowed(outcome: &Outcome) {
    assert_eq!(404, outcome.status());
}

/// `assertRestricted()`: the request was redirected (302).
fn assert_restricted(outcome: &Outcome) {
    assert_eq!(302, outcome.status());
}

/// `createClient($options, ['REMOTE_ADDR' => $address])` after
/// `ensureKernelShutdown()`.
fn client_at(address: &'static str) -> Step {
    Step::NewClient(php_array!["REMOTE_ADDR" => address])
}

#[rstest]
#[case::base_config(
    "testRoutingErrorIsNotExposedForProtectedResourceWhenAnonymous #0",
    "base_config.yml"
)]
#[case::routes_as_path(
    "testRoutingErrorIsNotExposedForProtectedResourceWhenAnonymous #1",
    "routes_as_path.yml"
)]
fn testRoutingErrorIsNotExposedForProtectedResourceWhenAnonymous(
    #[case] name: &str,
    #[case] root_config: &str,
) {
    let outcomes = scenario(CLASS, name, root_config, vec![get("/protected_resource")]);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(last, "/login");
}

#[rstest]
#[case::base_config("testRoutingErrorIsExposedWhenNotProtected #0", "base_config.yml")]
#[case::routes_as_path("testRoutingErrorIsExposedWhenNotProtected #1", "routes_as_path.yml")]
fn testRoutingErrorIsExposedWhenNotProtected(#[case] name: &str, #[case] root_config: &str) {
    let outcomes = scenario(CLASS, name, root_config, vec![get("/unprotected_resource")]);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(404, last.status(), "{}", last.content());
}

#[rstest]
#[case::base_config(
    "testRoutingErrorIsNotExposedForProtectedResourceWhenLoggedInWithInsufficientRights #0",
    "base_config.yml"
)]
#[case::routes_as_path(
    "testRoutingErrorIsNotExposedForProtectedResourceWhenLoggedInWithInsufficientRights #1",
    "routes_as_path.yml"
)]
fn testRoutingErrorIsNotExposedForProtectedResourceWhenLoggedInWithInsufficientRights(
    #[case] name: &str,
    #[case] root_config: &str,
) {
    let mut steps = login();
    steps.push(get("/highly_protected_resource"));
    let outcomes = scenario(CLASS, name, root_config, steps);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_ne!(404, last.status());
}

#[rstest]
#[case::base_config("testSecurityConfigurationForSingleIPAddress #0", "base_config.yml")]
#[case::routes_as_path("testSecurityConfigurationForSingleIPAddress #1", "routes_as_path.yml")]
fn testSecurityConfigurationForSingleIPAddress(#[case] name: &str, #[case] root_config: &str) {
    let outcomes = scenario(
        CLASS,
        name,
        root_config,
        vec![
            Step::Server(php_array!["REMOTE_ADDR" => "10.10.10.10"]),
            client_at("10.10.20.10"),
            Step::UseClient(0),
            get("/secured-by-one-ip"),
            Step::UseClient(1),
            get("/secured-by-one-ip"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_allowed(&outcomes[3]);
    assert_restricted(last);
}

#[rstest]
#[case::base_config(
    "testSecurityConfigurationForMultipleIPAddresses #0",
    "base_config.yml"
)]
#[case::routes_as_path(
    "testSecurityConfigurationForMultipleIPAddresses #1",
    "routes_as_path.yml"
)]
fn testSecurityConfigurationForMultipleIPAddresses(#[case] name: &str, #[case] root_config: &str) {
    let outcomes = scenario(
        CLASS,
        name,
        root_config,
        vec![
            Step::Server(php_array!["REMOTE_ADDR" => "1.1.1.1"]),
            client_at("2.2.2.2"),
            client_at("203.0.113.0"),
            client_at("192.168.1.1"),
            Step::UseClient(0),
            get("/secured-by-two-ips"),
            Step::UseClient(1),
            get("/secured-by-two-ips"),
            Step::UseClient(0),
            get("/secured-by-one-real-ip"),
            Step::UseClient(0),
            get("/secured-by-one-real-ipv6"),
            Step::UseClient(2),
            get("/secured-by-one-real-ip-with-mask"),
            Step::UseClient(3),
            get("/secured-by-two-ips"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_allowed(&outcomes[5]);
    assert_allowed(&outcomes[7]);
    assert_restricted(&outcomes[9]);
    assert_restricted(&outcomes[11]);
    assert_allowed(&outcomes[13]);
    assert_restricted(last);
}

#[rstest]
#[case::base_config("testSecurityConfigurationForExpression #0", "base_config.yml")]
#[case::routes_as_path("testSecurityConfigurationForExpression #1", "routes_as_path.yml")]
fn testSecurityConfigurationForExpression(#[case] name: &str, #[case] root_config: &str) {
    let outcomes = scenario(
        CLASS,
        name,
        root_config,
        vec![
            Step::Server(php_array!["HTTP_USER_AGENT" => "Firefox 1.0"]),
            get("/protected-via-expression"),
            Step::NewClient(PhpArray::new()),
            get("/protected-via-expression"),
            Step::NewClient(PhpArray::new()),
            get("/protected-via-expression"),
            Step::FollowRedirect,
            Step::Submit(
                "login",
                php_array!["_username" => "johannes", "_password" => "test"],
            ),
            get("/protected-via-expression"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_allowed(&outcomes[1]);
    assert_restricted(&outcomes[3]);
    assert_redirect(&outcomes[7], "/protected-via-expression");
    assert_allowed(last);
}

#[test]
fn testInvalidIpsInAccessControl() {
    let outcomes = scenario(
        CLASS,
        "testInvalidIpsInAccessControl",
        "invalid_ip_access_control.yml",
        Vec::new(),
    );
    let Some(Outcome::Thrown(chain)) = outcomes.first() else {
        assert!(outcomes.is_empty(), "the kernel booted: {outcomes:?}");
        return;
    };
    assert_eq!(
        (
            "LogicException",
            "The given value \"256.357.458.559\" in the \"security.access_control\" config option is not a valid IP address."
        ),
        (chain[0].0.as_str(), chain[0].1.as_str())
    );
}

#[test]
fn testPublicHomepage() {
    let outcomes = scenario(
        CLASS,
        "testPublicHomepage",
        "base_config.yml",
        vec![
            get("/en/"),
            Step::CacheDirective("public"),
            Step::UsageIndex,
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(200, outcomes[0].status(), "{}", outcomes[0].content());
    assert_eq!(Outcome::Bool(true), outcomes[1]);
    assert_eq!(&Outcome::Int(0), last);
}

#[test]
fn testChannelRedirectDoesNotUseThePortOfAPreviousRequest() {
    let outcomes = scenario(
        CLASS,
        "testChannelRedirectDoesNotUseThePortOfAPreviousRequest",
        "base_config.yml",
        vec![
            Step::DisableReboot,
            get("https://localhost:8443/en/"),
            get("http://localhost/secured-by-https"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(301, last.status());
    assert_eq!(Some("https://localhost/secured-by-https"), last.location());
}

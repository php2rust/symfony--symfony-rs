//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\JsonLoginLdapTest.php.
//!
//! The kernel boot and the login request are also compared with PHP's
//! (`data/functional/JsonLoginLdapTest.json`). The response is a
//! `JsonResponse`: its JSON content is compared decoded, as upstream
//! does.
//!
//! Upstream: symfony/security-bundle Tests/Functional/JsonLoginLdapTest.php

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::json_login_ldap_bundle::{self, CheckedIdentifiers, mock_ldap_adapter};
use super::scenario::{Outcome, Step, assert_recorded, run_with};
use super::steps::{set_service, with};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\JsonLoginLdapTest";

#[test]
fn testKernelBoot() {
    with_test_case(CLASS, "testKernelBoot", |case| {
        // `self::createKernel([...])`, then `$kernel->boot()`.
        case.boot_kernel(
            &php_array!["test_case" => "JsonLoginLdap", "root_config" => "config.yml"],
        )
        .expect("the kernel boots");
        // PHP's kernel booted too: no error outcome.
        assert_recorded(CLASS, "testKernelBoot", &[]);
    });
}

#[test]
fn testDefaultJsonLdapLoginSuccess() {
    program::declare(json_login_ldap_bundle::program());
    with_test_case(CLASS, "testDefaultJsonLdapLoginSuccess", |case| {
        let outcomes = run_with(
            case,
            "JsonLoginLdap",
            &["config.yml"],
            true,
            vec![
                Step::LdapStub,
                Step::Json(
                    "POST",
                    "/login",
                    r#"{"user": {"login": "spomky", "password": "foo"}}"#,
                ),
            ],
        );
        let response = &outcomes[1];
        assert_eq!(200, response.status());
        let decoded = php2rs_compatibility_tools::value::json::decode_assoc(
            response.content().as_bytes(),
            512,
            false,
        )
        .expect("JSON content");
        assert_eq!(
            Value::Array(php_array![
                "message" => "Welcome @spomky!",
                "roles" => Value::Array(php_array!["ROLE_SUPER_ADMIN", "ROLE_USER"]),
            ]),
            decoded
        );
        assert_recorded(CLASS, "testDefaultJsonLdapLoginSuccess", &outcomes);
    });
}

/// The mocked directory, then a JSON login with `content` and, for
/// `basic`, HTTP basic requests: the outcomes, with the identifiers whose
/// password the directory checked after each request.
fn ldap_users_only(
    name: &str,
    root_config: &str,
    before: Vec<Step>,
    content: &'static str,
    basic: Option<PhpArray>,
) -> Vec<Outcome> {
    let checked = CheckedIdentifiers::default();
    let adapter = Arc::clone(&checked);
    let checks = || {
        let checked = Arc::clone(&checked);
        with(move |_| {
            let mut checked = checked.lock().unwrap_or_else(PoisonError::into_inner);
            Outcome::Text(std::mem::take(&mut *checked).join(","))
        })
    };
    let mut steps = before;
    steps.push(with(move |client| {
        let adapter = mock_ldap_adapter(adapter);
        set_service(
            client,
            "Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\Adapter",
            adapter,
        );
        Outcome::None
    }));
    steps.push(Step::Json("POST", "/login", content));
    steps.push(checks());
    if let Some(server) = basic {
        steps.push(Step::Request("GET", "/login", PhpArray::new(), server));
        steps.push(checks());
    }
    program::declare(json_login_ldap_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run_with(case, "JsonLoginLdap", &[root_config], true, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default()
}

/// The checked identifiers.
fn checked(identifiers: &str) -> Outcome {
    Outcome::Text(identifiers.to_owned())
}

#[test]
fn testLdapUsersOnlyLeavesOtherProvidersToTheRegularPasswordChecker() {
    let outcomes = ldap_users_only(
        "testLdapUsersOnlyLeavesOtherProvidersToTheRegularPasswordChecker",
        "ldap_users_only.yml",
        Vec::new(),
        r#"{"user":{"login":"bob","password":"db-pass"}}"#,
        None,
    );
    let [_, response, identifiers] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(&checked(""), identifiers);
}

#[test]
fn testLdapUsersOnlyStillRejectsAWrongPasswordFromAnotherProvider() {
    let outcomes = ldap_users_only(
        "testLdapUsersOnlyStillRejectsAWrongPasswordFromAnotherProvider",
        "ldap_users_only.yml",
        Vec::new(),
        r#"{"user":{"login":"bob","password":"nope"}}"#,
        None,
    );
    let [_, response, identifiers] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!(&checked(""), identifiers);
}

#[test]
fn testLdapUsersOnlyStillBindsLdapUsers() {
    let outcomes = ldap_users_only(
        "testLdapUsersOnlyStillBindsLdapUsers",
        "ldap_users_only.yml",
        Vec::new(),
        r#"{"user":{"login":"spomky","password":"ldap-pass"}}"#,
        None,
    );
    let [_, response, identifiers] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(&checked("spomky"), identifiers);
}

#[test]
fn testLdapUsersOnlyAppliesToItsOwnAuthenticator() {
    let outcomes = ldap_users_only(
        "testLdapUsersOnlyAppliesToItsOwnAuthenticator",
        "ldap_users_only_mixed.yml",
        vec![Step::DisableReboot],
        r#"{"user":{"login":"bob","password":"db-pass"}}"#,
        Some(php_array!["PHP_AUTH_USER" => "bob", "PHP_AUTH_PW" => "db-pass"]),
    );
    let [_, _, json, json_checked, basic, basic_checked] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, json.status());
    assert_eq!(&checked(""), json_checked);
    assert_eq!(401, basic.status());
    assert_eq!(&checked("bob"), basic_checked);
}

//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\JsonLoginLdapTest.php.
//!
//! The kernel boot and the login request are also compared with PHP's
//! (`data/functional/JsonLoginLdapTest.json`). The response is a
//! `JsonResponse`: its JSON content is compared decoded, as upstream
//! does.
//!
//! Upstream: symfony/security-bundle Tests/Functional/JsonLoginLdapTest.php

use php_value::{Value, php_array};
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::json_login_ldap_bundle;
use super::scenario::{Step, assert_recorded, run_with};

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
        let decoded = php_value::json::decode_assoc(response.content().as_bytes(), 512, false)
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

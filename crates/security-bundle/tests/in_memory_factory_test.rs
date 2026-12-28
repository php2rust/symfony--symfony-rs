//! `InMemoryFactory::create()`: the child definition of
//! `security.user.provider.in_memory` with the configured users (no
//! upstream test of its own; `SecurityExtensionTest` covers it through the
//! extension).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::security::user_provider::{
    InMemoryFactory, UserProviderFactoryInterface,
};
use symfony_dependency_injection::{ContainerBuilder, Parameter};

#[test]
fn create_adds_the_users_with_the_build_id_as_default_password() {
    let mut container = ContainerBuilder::new();
    let config = php_array![
        "users" => php_array![
            "kevin" => php_array!["password" => "pass", "roles" => php_array!["ROLE_USER"]],
            "anon" => php_array!["password" => Value::Null, "roles" => PhpArray::new()],
        ],
    ];

    InMemoryFactory::new()
        .create(
            &mut container,
            "security.user.provider.concrete.users",
            &config,
        )
        .unwrap();

    let definition = container
        .get_definition("security.user.provider.concrete.users")
        .unwrap();
    let users = definition.argument(0).unwrap();
    let users = users.as_array().unwrap();
    assert_eq!(
        (
            definition.parent(),
            users
                .get(&Key::from("kevin"))
                .cloned()
                .map(|u| u.identical(&Value::Array(php_array![
                    "password" => "pass",
                    "roles" => php_array!["ROLE_USER"]
                ]))),
            users
                .get(&Key::from("anon"))
                .and_then(Value::as_array)
                .and_then(|u| u.get(&Key::from("password")))
                .and_then(Parameter::from_value)
                .map(|p| p.id().to_owned()),
        ),
        (
            Some("security.user.provider.in_memory".to_owned()),
            Some(true),
            Some("container.build_id".to_owned())
        )
    );
}

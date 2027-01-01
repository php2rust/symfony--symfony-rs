//! The order in which the factories add their services to a container is
//! PHP's (`data/factory_order.json`, `scripts/record.sh
//! security-bundle-factory-order`): a compiled container keeps it.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface, FormLoginFactory, JsonLoginFactory, LoginLinkFactory,
};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_dependency_injection::ContainerBuilder;

use super::process_config;

#[rstest]
#[case::form_login(FormLoginFactory::new(), php_array![])]
#[case::json_login(
    JsonLoginFactory::new(),
    php_array!["success_handler" => "app.success", "failure_handler" => "app.failure"]
)]
#[case::login_link(
    LoginLinkFactory::new(),
    php_array!["check_route" => "check", "signature_properties" => php_array!["id"]]
)]
fn services_are_in_the_order_of_php(
    #[case] factory: impl AuthenticatorFactoryInterface,
    #[case] config: PhpArray,
) {
    let recorded: Json = serde_json::from_str(include_str!("../data/factory_order.json")).unwrap();
    let key = factory.get_key();
    let config = process_config(&factory, key, config);
    let mut container = ContainerBuilder::new();

    factory
        .create_authenticator(&mut container, "main", &config, Some("users"))
        .unwrap();

    let ids: Vec<String> = container
        .get_definitions()
        .iter()
        .map(|(id, _)| id.to_string())
        .filter(|id| id != "service_container")
        .collect();
    assert_eq!(recorded[key][1], json!(ids));
}

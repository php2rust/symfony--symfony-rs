//! Tests of `DependencyInjection/Security/Factory`.
//!
//! Upstream: none

mod access_token_factory_test;
mod login_link_factory_test;
mod login_throttling_factory_test;
mod oidc_login_factory_test;
mod remember_me_factory_test;

use php_value::{PhpArray, Value};
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_security_bundle::dependency_injection::security::factory::AuthenticatorFactoryInterface;

/// `$factory->addConfiguration($nodeDefinition = new ArrayNodeDefinition($name))`,
/// then `$node->finalize($node->normalize($config))`.
pub(crate) fn process_config(
    factory: &dyn AuthenticatorFactoryInterface,
    name: &str,
    config: PhpArray,
) -> PhpArray {
    let node_definition = ArrayNodeDefinition::new(name);
    factory.add_configuration(&node_definition).unwrap();
    let node = node_definition.get_node(false).unwrap();
    let normalized = node.normalize(Value::Array(config)).unwrap();
    node.finalize(normalized)
        .unwrap()
        .as_array()
        .cloned()
        .unwrap()
}

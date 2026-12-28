//! The unit tests of the bundle's compiler passes of Symfony 8.2, one
//! module for each upstream test class.
//!
//! Upstream: none

mod container_builder_debug_dump_pass_test;
mod default_cache_pools_pass_test;
mod default_message_bus_pass_test;
mod find_command_bundles_pass_test;
mod json_schema_config_dump_pass_test;
mod remove_secrets_loader_without_vault_pass_test;
mod report_missing_dependencies_pass_test;
mod test_state_pass_test;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

/// `new Reference($id)` as a value.
fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// `$container->register($id, $class)`.
fn register(container: &mut ContainerBuilder, id: &str, class: Option<&str>) -> Definition {
    container
        .register(id, class)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
}

/// `[]`.
fn none() -> PhpArray {
    PhpArray::new()
}

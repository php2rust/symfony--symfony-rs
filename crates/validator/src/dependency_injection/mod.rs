//! The `DependencyInjection` namespace: the compiler passes that give the
//! validator services their constraint validators, initializers,
//! attribute mappings and auto-mapping loaders; [`services`], the
//! validator services of a booted container and their constructors.
//!
//! Upstream: none

mod add_auto_mapping_configuration_pass;
mod add_constraint_validators_pass;
mod add_validator_initializers_pass;
mod add_validator_security_expression_language_provider_pass;
mod attribute_metadata_pass;
pub mod comparison_services;
mod remove_missing_dependencies_pass;
pub mod services;
pub mod validator_services;

pub use add_auto_mapping_configuration_pass::AddAutoMappingConfigurationPass;
pub use add_constraint_validators_pass::AddConstraintValidatorsPass;
pub use add_validator_initializers_pass::AddValidatorInitializersPass;
pub use add_validator_security_expression_language_provider_pass::AddValidatorSecurityExpressionLanguageProviderPass;
pub use attribute_metadata_pass::AttributeMetadataPass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
pub use remove_missing_dependencies_pass::RemoveMissingDependenciesPass;
pub use services::{ConstraintValidatorObject, register_classes};

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The array key a PHP value is, as `$array[$value]` makes it.
fn key_of(value: &Value) -> Key {
    Key::from_value(value).unwrap_or_else(|| Key::from(string_of(value)))
}

/// `$tag[0][$attribute]` when it is set (`isset()`).
fn first_tag_attribute(tag: &PhpArray, attribute: &str) -> Option<Value> {
    let Some(Value::Array(first)) = tag.get(&Key::Int(0)) else {
        return None;
    };
    first
        .get(&Key::from(attribute))
        .filter(|value| !value.is_null())
        .cloned()
}

//! Port of the `DependencyInjection` namespace: the compiler passes that
//! wire the blind indexes and the encrypted columns, and the constructors
//! of the listeners.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod configure_encrypted_columns;
mod register_blind_indexes_pass;
mod register_encrypted_columns_pass;
pub mod services;

pub use configure_encrypted_columns::{ConfigureEncryptedColumns, PreviousConfigurator};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
pub use register_blind_indexes_pass::RegisterBlindIndexesPass;
pub use register_encrypted_columns_pass::RegisterEncryptedColumnsPass;
pub use services::register_classes;
use symfony_dependency_injection::exception::Error;

/// `new \LogicException($message)`.
fn logic(message: &str) -> Error {
    symfony_dependency_injection::exception::from_thrown("LogicException", message)
}

/// `(string) $value`, for a message.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$array[$key] ?? null`.
fn item<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key)).filter(|value| !value.is_null())
}

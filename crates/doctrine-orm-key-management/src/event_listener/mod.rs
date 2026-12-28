//! Port of the `EventListener` namespace: the listeners of the ORM events
//! `onFlush` and `loadClassMetadata`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod blind_index_listener;
mod encrypted_column_listener;

pub use blind_index_listener::{BlindIndexListener, BlindIndexLocator, BlindIndexLocatorInterface};
pub use encrypted_column_listener::EncryptedColumnListener;
use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_event_manager::ListenerError;
use php2rust_doctrine_persistence::php_reflection::{
    PropertyInfo, ReflectionClass, ReflectionProperty,
};

/// `$reflection->getProperties()` of a class and of its parent classes: the
/// first property of each name, from the class to its root.
fn properties(class: Option<&ReflectionClass>) -> Result<Vec<ReflectionProperty>, Thrown> {
    let mut properties: Vec<ReflectionProperty> = Vec::new();
    let mut current = class.cloned();
    while let Some(class) = current {
        for name in class.info().properties().iter().map(PropertyInfo::name) {
            if !properties.iter().any(|p| p.get_name() == name) {
                properties.push(ReflectionProperty::new(class.get_name(), name)?);
            }
        }
        current = class.get_parent_class();
    }
    Ok(properties)
}

/// PHP's `TypeError` for event arguments of another class.
fn unexpected_event(class: &str, method: &str) -> ListenerError {
    Box::new(Thrown::new(
        "TypeError",
        format!("{class}::{method}(): Argument #1 ($event) is of an unexpected type"),
        0,
    ))
}

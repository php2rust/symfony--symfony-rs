//! `$entity->$name = $value` for symfony/property-access: an ORM entity
//! keeps its declared properties itself (php2rust-doctrine-orm's
//! `EntityObject`), so the accessor writes its public properties through
//! the entity, as PHP writes them on the object.
//!
//! Upstream: none

use php_value::{Object, Thrown, Value};
use php2rust_doctrine_orm::object::EntityObject;
use symfony_property_access::property_accessor::register_property_writer;

/// Registers the writer of entities' properties with the property
/// accessor (once; a later call does nothing).
pub fn register() {
    register_property_writer(write);
}

/// `$entity->$name = $value`, or `None` for an object that is not an
/// entity or a property its class does not declare.
fn write(object: &Object, name: &str, value: &Value) -> Option<Result<(), Thrown>> {
    let entity = object.downcast_ref::<EntityObject>()?;
    match entity.assign(name, value.clone()) {
        Ok(true) => Some(Ok(())),
        Ok(false) => None,
        Err(thrown) => Some(Err(thrown)),
    }
}

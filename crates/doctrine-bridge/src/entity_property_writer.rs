//! `$entity->$name = $value` for symfony/property-access: an ORM entity
//! keeps its declared properties itself (php2rust-doctrine-orm's
//! `EntityObject`), so the accessor writes its public properties through
//! the entity, as PHP writes them on the object: a typed property takes
//! the value as coercive mode converts it, or throws PHP's `TypeError`
//! (which the accessor turns into its `InvalidTypeException`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::reflection::display_class_name;
use php2rs_compatibility_tools::value::reflection::types::{Scope, coerce};
use php2rs_compatibility_tools::value::{Object, Thrown, Value};
use php2rust_doctrine_orm::object::EntityObject;
use symfony_property_access::property_accessor::register_property_writer;
use symfony_type_info::class_table;

/// Registers the writer of entities' properties with the property
/// accessor (once; a later call does nothing).
pub fn register() {
    register_property_writer(write);
}

/// `$entity->$name = $value`, or `None` for an object that is not an
/// entity or a property its class does not declare.
fn write(object: &Object, name: &str, value: &Value) -> Option<Result<(), Thrown>> {
    let entity = object.downcast_ref::<EntityObject>()?;
    let value = match typed(object.class(), name, value) {
        Ok(value) => value,
        Err(thrown) => return Some(Err(thrown)),
    };
    match entity.assign(name, value) {
        Ok(true) => Some(Ok(())),
        Ok(false) => None,
        Err(thrown) => Some(Err(thrown)),
    }
}

/// `value` as PHP assigns it to the property `name` of `class` (its
/// declaration in the class table): coerced to the declared type, or
/// PHP's `TypeError`. An undeclared or untyped property takes it as it
/// is.
fn typed(class: &str, name: &str, value: &Value) -> Result<Value, Thrown> {
    let Some(entry) = class_table::get(class) else {
        return Ok(value.clone());
    };
    let Some(property) = entry.info.get_property(name) else {
        return Ok(value.clone());
    };
    let Some(ty) = &property.ty else {
        return Ok(value.clone());
    };
    let declaring_class = if property.class.is_empty() {
        class
    } else {
        property.class.as_str()
    };
    let scope = Scope {
        declaring_class,
        parent_class: if declaring_class == entry.info.name {
            entry.info.parent()
        } else {
            None
        },
        called_class: class,
    };
    match coerce(ty, value, scope) {
        Ok(value) => Ok(value),
        Err(Ok(thrown)) => Err(thrown),
        Err(Err(_)) => Err(Thrown::new(
            "TypeError",
            format!(
                "Cannot assign {} to property {}::${name} of type {}",
                value.value_name(),
                display_class_name(declaring_class),
                ty.for_messages(scope)
            ),
            0,
        )),
    }
}

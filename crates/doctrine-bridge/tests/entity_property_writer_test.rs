//! The property accessor writes a public property of an entity through
//! `entity_property_writer`.
//!
//! Upstream: none

use php_value::Value;
use php_value::reflection::{ClassInfo, PropertyInfo};
use php2rust_doctrine_orm::object::EntityObject;
use symfony_doctrine_bridge::entity_property_writer;
use symfony_property_access::PropertyAccess;
use symfony_property_access::property_accessor::PropertyAccessorInterface;
use symfony_type_info::class_table;

use crate::doctrine_test_helper::{FIXTURES, declare_fixtures};

#[test]
fn the_accessor_writes_a_public_property_of_an_entity() {
    declare_fixtures();
    let class = format!("{FIXTURES}SingleIntIdEntity");
    // the class as PHP's reflection describes it to the accessor
    if class_table::get(&class).is_none() {
        let mut property = PropertyInfo::new("name");
        class.clone_into(&mut property.class);
        let mut info = ClassInfo::new(class.as_str());
        info.properties.push(property);
        class_table::declare_class(info);
    }
    entity_property_writer::register();

    let entity = EntityObject::instantiate(&class).unwrap();
    let mut value = Value::Object(entity.clone());
    PropertyAccess::create_property_accessor()
        .set_value(&mut value, "name".into(), Value::from("Fabien"))
        .unwrap();

    assert_eq!(Some(Value::from("Fabien")), entity.get("name"));
}

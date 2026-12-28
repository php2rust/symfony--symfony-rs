//! The property accessor writes a public property of an entity through
//! `entity_property_writer`, and calls its setters with the arguments that
//! the class declares.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo,
};
use php2rs_rustfony_doctrine_bridge::entity_property_writer;
use php2rust_doctrine_orm::object::{EntityObject, register_method, void_method};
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

#[test]
fn a_value_the_declared_type_refuses_is_an_invalid_type() {
    declare_fixtures();
    let class = format!("{FIXTURES}SingleStringIdEntity");
    // a typed property, as `public string $name;` declares it
    if class_table::get(&class).is_none() {
        let mut property = PropertyInfo::new("name").typed("string");
        class.clone_into(&mut property.class);
        let mut info = ClassInfo::new(class.as_str());
        info.properties.push(property);
        class_table::declare_class(info);
    }
    entity_property_writer::register();

    let entity = EntityObject::instantiate(&class).unwrap();
    let mut value = Value::Object(entity.clone());
    let accessor = PropertyAccess::create_property_accessor();
    let error = accessor
        .set_value(
            &mut value,
            "name".into(),
            Value::Array(php2rs_compatibility_tools::value::php_array!["pretzels"]),
        )
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\PropertyAccess\\Exception\\InvalidTypeException: Expected argument of type \"string\", \"array\" given at property path \"name\".",
        error.to_string()
    );
    // a scalar is coerced, as PHP's coercive mode does
    accessor
        .set_value(&mut value, "name".into(), Value::Int(42))
        .unwrap();
    assert_eq!(Some(Value::from("42")), entity.get("name"));
}

/// `public function setName(string $name): void` of an entity: its
/// argument is coerced or refused as in a PHP call.
#[test]
fn a_setter_of_an_entity_takes_the_declared_type() {
    declare_fixtures();
    let class = format!("{FIXTURES}SingleIntIdWithPrivateNameEntity");
    if class_table::get(&class).is_none() {
        let mut setter =
            MethodInfo::new("setName").parameter(ParameterInfo::new("name").typed("string"));
        class.clone_into(&mut setter.class);
        class_table::declare_class(ClassInfo::new(class.as_str()).method(setter));
    }
    register_method(
        &class,
        "setName",
        void_method(|this, call| {
            let entity = this.downcast_ref::<EntityObject>().unwrap();
            entity.assign("name", call.argument(0)).map(drop)
        }),
    );

    let entity = EntityObject::instantiate(&class).unwrap();
    let mut value = Value::Object(entity.clone());
    let accessor = PropertyAccess::create_property_accessor();
    let error = accessor
        .set_value(&mut value, "name".into(), Value::Null)
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\PropertyAccess\\Exception\\InvalidTypeException: Expected argument of type \"string\", \"null\" given at property path \"name\".",
        error.to_string()
    );
    accessor
        .set_value(&mut value, "name".into(), Value::Int(42))
        .unwrap();
    assert_eq!(Some(Value::from("42")), entity.get("name"));
}

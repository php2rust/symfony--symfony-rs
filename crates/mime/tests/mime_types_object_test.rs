//! The `mime_types` service object (`dependency_injection::mime_types_object`):
//! `new MimeTypes($map)`, `registerGuesser()` with a guesser service of
//! another class, and the lookups, called by name as a container calls
//! them.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_mime::MimeTypes;
use php2rs_rustfony_mime::dependency_injection::mime_types_object::{
    MIME_TYPES, MimeTypesObject, construct,
};
use php2rs_rustfony_mime::dependency_injection::register_classes;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::definition::Definition;

/// A guesser service: `isGuesserSupported()` is true, `guessMimeType()`
/// gives a fixed type.
#[derive(Debug)]
struct FixedGuesser;

impl PhpObject for FixedGuesser {
    fn class(&self) -> &'static str {
        "App\\FixedGuesser"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "App\\FixedGuesser",
            "Symfony\\Component\\Mime\\MimeTypeGuesserInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        vec!["isGuesserSupported".to_owned(), "guessMimeType".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        match name {
            "isGuesserSupported" => Some(Ok(Value::Bool(true))),
            "guessMimeType" => Some(Ok(Value::from("application/x-fixed"))),
            _ => None,
        }
    }
}

fn call(service: &Value, name: &str, arguments: &[Value]) -> Value {
    service
        .as_object()
        .expect("an object")
        .call_method(name, arguments)
        .expect("a method")
        .expect("no exception")
}

#[test]
fn the_service_registers_an_object_guesser_and_asks_it_first() {
    let service = construct(&PhpArray::new()).unwrap();
    assert!(MimeTypesObject::of(&service).is_some());

    call(
        &service,
        "registerGuesser",
        &[Value::new_object(FixedGuesser)],
    );

    assert_eq!(
        Value::from("application/x-fixed"),
        call(&service, "guessMimeType", &[Value::from(file!())])
    );
}

#[test]
fn the_constructor_map_is_asked_before_the_tables() {
    let service =
        construct(&php_array![0 => php_array!["text/x-custom" => php_array!["foo"]]]).unwrap();

    assert_eq!(
        Value::Array(PhpArray::list([Value::from("foo")])),
        call(&service, "getExtensions", &[Value::from("text/x-custom")])
    );
    assert_eq!(
        Value::Array(PhpArray::list([Value::from("text/x-custom")])),
        call(&service, "getMimeTypes", &[Value::from("foo")])
    );
}

#[test]
fn register_guesser_refuses_a_value_that_is_not_a_guesser() {
    let service = construct(&PhpArray::new()).unwrap();
    let thrown = service
        .as_object()
        .unwrap()
        .call_method("registerGuesser", &[Value::from("nope")])
        .unwrap()
        .expect_err("a TypeError");
    assert_eq!("TypeError", thrown.class);
}

/// `<service class="Symfony\Component\Mime\MimeTypes" constructor="getDefault"/>`.
#[test]
fn a_service_can_be_the_default_mime_types() {
    let mut classes = ClassRegistry::new();
    register_classes(&mut classes);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    let definition = Definition::new(Some(MIME_TYPES), PhpArray::new());
    definition.set_factory(Value::Array(PhpArray::list([
        MIME_TYPES.into(),
        "getDefault".into(),
    ])));
    definition.set_public(true);
    container.set_definition("mime", definition).unwrap();

    let service = container
        .get("mime", InvalidBehavior::Exception)
        .unwrap()
        .expect("a service");

    let types = MimeTypesObject::of(&service).expect("the MIME types");
    assert!(Arc::ptr_eq(&types, &MimeTypes::get_default()));
}

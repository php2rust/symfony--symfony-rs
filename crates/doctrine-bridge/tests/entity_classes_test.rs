//! `entity_classes::declare()`: one call makes an entity known to the
//! forms, the validator and the property accessor.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_rustfony_doctrine_bridge::entity_classes;
use php2rust_doctrine_orm::object::{EntityObject, method, register_method, void_method};
use php2rust_doctrine_persistence::php_reflection::{
    self, MethodInfo, NewInstanceFn, register_class,
};
use rstest::rstest;
use symfony_property_access::PropertyAccess;
use symfony_property_access::property_accessor::PropertyAccessorInterface;
use symfony_type_info::class_table;

const RECORD: &str = "App\\EntityClasses\\Record";
const NOTE: &str = "App\\EntityClasses\\Note";

fn instance_of(class: &'static str) -> NewInstanceFn {
    Arc::new(move || Ok(EntityObject::object(class).expect("a declared class")))
}

/// ```php
/// interface Titled extends \Stringable {}
/// abstract class Record implements Titled {
///     protected ?int $id = null;
///     private bool $locked = false;
///     private function lock(): void {}
/// }
/// class Note extends Record implements \Countable {
///     public string $title;
///     private mixed $extra = null;
///     public function __construct(?string $title = null) {} // the body only
///     public function rename(string $from, string $to): void {}
///     public function getTitle(): string {}      // the body only
///     public function setTitle(string $title): void {}
///     public function settle(): void {}
/// }
/// ```
fn note() -> ClassInfo {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_class(
            php_reflection::ClassInfo::interface("App\\EntityClasses\\Titled")
                .implements("Stringable"),
        );
        let locked = php_reflection::PropertyInfo::typed("locked", "bool", false);
        register_class(
            php_reflection::ClassInfo::class(RECORD)
                .implements("App\\EntityClasses\\Titled")
                .property(
                    php_reflection::PropertyInfo::typed("id", "int", true)
                        .protected()
                        .default_value(Value::Null),
                )
                .property(locked.private().default_value(Value::Bool(false)))
                .method(MethodInfo::new("lock").visibility(php_reflection::Visibility::Private))
                .new_instance(instance_of(RECORD)),
        );
        register_class(
            php_reflection::ClassInfo::class(NOTE)
                .extends(RECORD)
                .implements("Countable")
                .property(php_reflection::PropertyInfo::typed(
                    "title", "string", false,
                ))
                .property(
                    php_reflection::PropertyInfo::typed("extra", "mixed", true)
                        .private()
                        .default_value(Value::Null),
                )
                .method(MethodInfo::new("rename").required_parameters(2))
                .new_instance(instance_of(NOTE)),
        );
        let title = |this: &php2rs_compatibility_tools::value::Object| {
            let entity = this.downcast_ref::<EntityObject>();
            entity.and_then(|entity| entity.get("title"))
        };
        register_method(
            NOTE,
            "getTitle",
            method(move |this, _| Ok(title(this).unwrap_or_default())),
        );
        register_method(
            NOTE,
            "setTitle",
            void_method(|this, call| {
                let entity = this.downcast_ref::<EntityObject>().unwrap();
                entity.assign("title", call.argument(0)).map(drop)
            }),
        );
        register_method(
            NOTE,
            "__construct",
            void_method(|this, call| {
                let entity = this.downcast_ref::<EntityObject>().unwrap();
                match call.argument(0) {
                    Value::Null => Ok(()),
                    title => entity.assign("title", title).map(drop),
                }
            }),
        );
        register_method(NOTE, "settle", void_method(|_, _| Ok(())));
        assert!(entity_classes::declare(NOTE));
    });
    class_table::get(NOTE).unwrap().info.clone()
}

#[test]
fn the_parents_and_all_interfaces_are_declared() {
    let info = note();
    assert_eq!(vec![RECORD], info.parents);
    assert_eq!(
        vec!["Countable", "App\\EntityClasses\\Titled", "Stringable"],
        info.interfaces
    );
    assert!(class_table::exists(RECORD));
}

#[rstest]
#[case::public("title", Visibility::Public, Some("string"))]
#[case::inherited("id", Visibility::Protected, Some("int|null"))]
#[case::mixed("extra", Visibility::Private, Some("mixed"))]
fn a_property_keeps_its_declaration(
    #[case] name: &str,
    #[case] visibility: Visibility,
    #[case] ty: Option<&str>,
) {
    let info = note();
    let property = info.get_property(name).unwrap();
    let expected = ty.map(|ty| PropertyInfo::new(name).typed(ty).ty.unwrap());
    assert_eq!(
        (visibility, expected),
        (property.visibility, property.ty.clone())
    );
}

#[test]
fn a_private_property_of_a_parent_is_not_a_property_of_the_class() {
    assert!(!note().has_property("locked"));
}

#[rstest]
#[case::declared("rename", 2)]
#[case::getter_with_a_body("getTitle", 0)]
#[case::setter_with_a_body("setTitle", 1)]
#[case::a_word_that_starts_as_a_setter("settle", 0)]
fn a_method_has_its_parameters(#[case] name: &str, #[case] count: usize) {
    let info = note();
    let method = info.get_method(name).unwrap();
    assert_eq!(count, method.number_of_required_parameters());
}

#[test]
fn the_accessor_calls_a_setter_that_has_only_a_body() {
    note();
    let mut value = Value::Object(EntityObject::object(NOTE).unwrap());
    let accessor = PropertyAccess::create_property_accessor();
    accessor
        .set_value(&mut value, "title".into(), Value::from("Hello"))
        .unwrap();
    assert_eq!(
        Value::from("Hello"),
        accessor.get_value(&value, "title".into()).unwrap()
    );
}

#[test]
fn a_form_knows_the_class() {
    note();
    assert!(symfony_form::php::class_exists(NOTE));
}

/// The empty data of a form for the class is `new Note()`.
#[test]
fn a_form_makes_a_new_entity_with_its_constructor() {
    note();
    let entity = symfony_form::php::new_instance(NOTE).unwrap();
    assert_eq!(Some(NOTE), entity.as_object().map(|note| note.class()));
}

#[test]
fn a_form_gives_the_arguments_to_the_constructor() {
    note();
    let entity = symfony_form::php::new_instance_args(NOTE, &["Hello".into()]).unwrap();
    let entity = entity.as_object().unwrap();
    let title = entity.downcast_ref::<EntityObject>().unwrap().get("title");
    assert_eq!(Some(Value::from("Hello")), title);
}

#[test]
fn a_declared_class_keeps_its_declaration() {
    let class = "App\\EntityClasses\\Kept";
    register_class(php_reflection::ClassInfo::class(class));
    class_table::declare_class(ClassInfo::new(class).property(PropertyInfo::new("own")));
    assert!(entity_classes::declare(class));
    assert!(class_table::get(class).unwrap().info.has_property("own"));
}

#[test]
fn an_unknown_class_is_not_declared() {
    assert!(!entity_classes::declare("App\\EntityClasses\\Unknown"));
}

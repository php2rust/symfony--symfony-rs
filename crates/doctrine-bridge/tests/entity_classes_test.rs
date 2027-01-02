//! `entity_classes::declare()`: one call makes an entity known to the
//! forms, the validator and the property accessor.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::entity_classes;
use php2rust_doctrine_orm::collection_object::{self, ArrayCollectionObject};
use php2rust_doctrine_orm::object::{EntityObject, method, register_method, void_method};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::php_reflection::{
    self, MethodInfo, NewInstanceFn, register_class,
};
use rstest::rstest;
use symfony_form::extension::core::types::{collection_type, text_type};
use symfony_form::forms;
use symfony_property_access::PropertyAccess;
use symfony_property_access::property_accessor::PropertyAccessorInterface;
use symfony_type_info::class_table;
use symfony_validator::validator::ValidatorInterface;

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

/// PHP declares an interface with the class that implements it, and the
/// validator reads the metadata of each interface.
#[rstest]
#[case::of_the_parent("App\\EntityClasses\\Titled")]
#[case::of_the_interface("Stringable")]
#[case::own("Countable")]
fn an_interface_of_the_class_exists(#[case] interface: &str) {
    note();
    assert!(class_table::interface_exists(interface));
}

#[test]
fn the_validator_reads_an_entity_with_interfaces() {
    note();
    let entity = Value::Object(EntityObject::object(NOTE).unwrap());
    let errors = symfony_validator::validation::create_validator().validate(&entity, None, None);
    assert_eq!(0, errors.unwrap().count());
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

/// A form type can have `data_class` => `PersistentCollection::class`.
#[test]
fn a_form_knows_the_collection_of_the_orm() {
    note();
    entity_classes::declare(NOTE);

    assert!(symfony_form::php::class_exists(
        "Doctrine\\ORM\\PersistentCollection"
    ));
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

fn title(entity: &Value) -> Option<Value> {
    let entity = entity.as_object()?.downcast_ref::<EntityObject>()?;
    entity.get("title")
}

#[test]
fn a_form_clones_an_entity() {
    note();
    let entity = symfony_form::php::new_instance_args(NOTE, &["Old".into()]).unwrap();
    let copy = symfony_form::php::clone_object(&entity).unwrap();
    let changed = copy.as_object().unwrap();
    changed
        .downcast_ref::<EntityObject>()
        .unwrap()
        .assign("title", "New".into())
        .unwrap();
    assert_eq!(
        (Some("Old".into()), Some("New".into())),
        (title(&entity), title(&copy))
    );
}

/// `$form->submit(['new'])` for a collection that is not by reference. The
/// object of the entity gets no new element: only its adder changes it.
#[test]
fn a_collection_field_does_not_change_the_collection_of_the_entity() {
    note();
    let known = Value::from("known");
    let collection = Value::Object(ArrayCollectionObject::new(PhpArray::list([known])));
    let options = php_array![
        "data_class" => Value::Null,
        "by_reference" => false,
        "allow_add" => true,
        "entry_type" => text_type::CLASS,
    ];
    let form = forms::create_form_factory()
        .create(collection_type::CLASS, collection.clone(), options)
        .unwrap();
    let submitted = PhpArray::list(["known", "added"].map(Value::from));
    form.submit(submitted.into(), true).unwrap();
    let count = |collection: &Value| run_now(collection_object::get_values(collection));
    let submitted = form.get_data().unwrap();
    assert_eq!(
        (1, 2),
        (
            count(&collection).unwrap().len(),
            count(&submitted).unwrap().len()
        )
    );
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

/// The session gives back the user of an application.
#[test]
fn unserialize_knows_the_entity() {
    note();
    entity_classes::declare(NOTE);
    let (classes, constants) = (Classes::new(), Registry::empty());
    let data = br#"O:22:"App\EntityClasses\Note":1:{s:5:"title";s:5:"first";}"#;
    let note = Unserializer::new(&classes, &constants)
        .allow_all()
        .unserialize(data)
        .unwrap()
        .unwrap();
    assert_eq!(note.as_object().unwrap().class(), NOTE);
}

/// `class_exists()` and `new ReflectionClass()` find the collections of an
/// entity.
#[test]
fn the_collections_are_classes() {
    note();
    entity_classes::declare(NOTE);
    let entry = class_table::get("Doctrine\\ORM\\PersistentCollection").unwrap();
    assert_eq!(
        entry.info.parents,
        ["Doctrine\\Common\\Collections\\AbstractLazyCollection"]
    );
    assert!(class_table::exists(
        "Doctrine\\Common\\Collections\\ArrayCollection"
    ));
}

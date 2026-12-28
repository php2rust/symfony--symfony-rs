//! Port of Tests/Validator/Constraints/TwigTest.php, with its `TwigDummy`
//! class (declared in the class table, with its attributes).
//!
//! Upstream: symfony/twig-bridge Tests/Validator/Constraints/TwigTest.php

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_twig_bridge::validator::constraints::Twig;
use symfony_type_info::class_table::{self, ClassKind};
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

const DUMMY: &str = "Symfony\\Bridge\\Twig\\Tests\\Validator\\Constraints\\TwigDummy";

/// `class TwigDummy`: `#[Twig]` on `$a`, `#[Twig(message: 'myMessage')]`
/// on `$b`, `#[Twig(groups: ['my_group'], payload: 'some attached
/// data')]` on `$c`, `#[Twig(skipDeprecations: false)]` on `$d`.
fn declare_dummy() {
    Twig::register();
    let mut info = ClassInfo::new(DUMMY);
    info.properties = ["a", "b", "c", "d"]
        .map(|name| PropertyInfo {
            name: name.to_owned(),
            class: DUMMY.to_owned(),
            visibility: Visibility::Private,
            set_visibility: None,
            kind: PropertyKind::Instance,
            hooks: Hooks::None,
            ty: None,
            default: Some(Value::Null),
        })
        .to_vec();
    class_table::declare(info, ClassKind::Class);
    let named = |name: &str, value: Value| (Some(name.to_owned()), Argument::Value(value));
    let attribute = |arguments| Attribute {
        name: Twig::CLASS.to_owned(),
        arguments,
    };
    attribute::declare(
        DUMMY,
        ClassAttributes {
            class: Vec::new(),
            properties: vec![
                ("a".to_owned(), vec![attribute(Vec::new())]),
                (
                    "b".to_owned(),
                    vec![attribute(vec![named("message", Value::from("myMessage"))])],
                ),
                (
                    "c".to_owned(),
                    vec![attribute(vec![
                        named(
                            "groups",
                            Value::Array(PhpArray::list([Value::from("my_group")])),
                        ),
                        named("payload", Value::from("some attached data")),
                    ])],
                ),
                (
                    "d".to_owned(),
                    vec![attribute(vec![named(
                        "skipDeprecations",
                        Value::Bool(false),
                    )])],
                ),
            ],
            methods: Vec::new(),
        },
    );
}

/// The first constraint on property `$property`.
fn constraint(metadata: &ClassMetadata, property: &str) -> Twig {
    let constraints = metadata.get_property_metadata(property)[0].get_constraints();
    constraints[0].downcast_ref::<Twig>().unwrap().clone()
}

#[test]
fn testAttributes() {
    declare_dummy();
    let mut metadata = ClassMetadata::new(DUMMY);
    let loader = AttributeLoader::default();
    assert!(loader.load_class_metadata(&mut metadata).unwrap());

    let b_constraint = constraint(&metadata, "b");
    assert_eq!("myMessage", b_constraint.message);
    assert_eq!(
        vec!["Default".to_owned(), "TwigDummy".to_owned()],
        b_constraint.base.groups()
    );

    let c_constraint = constraint(&metadata, "c");
    assert_eq!(vec!["my_group".to_owned()], c_constraint.base.groups());
    assert_eq!(Value::from("some attached data"), c_constraint.base.payload);

    let d_constraint = constraint(&metadata, "d");
    assert!(!d_constraint.skip_deprecations);
}

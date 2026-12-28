//! Port of the upstream test `Tests/Validator/Constraints/UserPasswordTest.php`.
//!
//! Upstream: symfony/security-core Tests/Validator/Constraints/UserPasswordTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_rustfony_security_core::validator::constraints::UserPassword;
use rstest::rstest;
use symfony_type_info::class_table::{self, ClassKind};
use symfony_validator::Constraint;
use symfony_validator::constraints::Common;
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

const DUMMY: &str =
    "Symfony\\Component\\Security\\Core\\Tests\\Validator\\Constraints\\UserPasswordDummy";

/// `class UserPasswordDummy`: `#[UserPassword]` on `$a`,
/// `#[UserPassword(service: 'my_service', message: 'myMessage')]` on `$b`,
/// `#[UserPassword(groups: ['my_group'], payload: 'some attached data')]`
/// on `$c`.
fn declare_dummy() {
    UserPassword::register();
    let mut info = ClassInfo::new(DUMMY);
    info.properties = ["a", "b", "c"]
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
        name: UserPassword::CLASS.to_owned(),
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
                    vec![attribute(vec![
                        named("service", Value::from("my_service")),
                        named("message", Value::from("myMessage")),
                    ])],
                ),
                (
                    "c".to_owned(),
                    vec![attribute(vec![
                        named(
                            "groups",
                            Value::Array(php2rs_compatibility_tools::value::PhpArray::list([
                                Value::from("my_group"),
                            ])),
                        ),
                        named("payload", Value::from("some attached data")),
                    ])],
                ),
            ],
            methods: Vec::new(),
        },
    );
}

/// `(new AttributeLoader())->loadClassMetadata($metadata)` of the dummy.
fn dummy_metadata() -> ClassMetadata {
    declare_dummy();
    let mut metadata = ClassMetadata::new(DUMMY);
    assert!(
        AttributeLoader::default()
            .load_class_metadata(&mut metadata)
            .unwrap()
    );
    metadata
}

/// The first constraint on property `$property`.
fn constraint(metadata: &ClassMetadata, property: &str) -> UserPassword {
    let constraints = metadata.get_property_metadata(property)[0].get_constraints();
    constraints[0]
        .downcast_ref::<UserPassword>()
        .unwrap()
        .clone()
}

#[test]
fn testValidatedByStandardValidator() {
    let constraint = UserPassword::new(None, None, Common::default());

    assert_eq!(
        "security.validator.user_password",
        constraint.validated_by()
    );
}

/// `provideServiceValidatedConstraints()`.
#[rstest]
#[case::named_arguments(UserPassword::new(None, Some("my_service"), Common::default()))]
#[case::attribute(constraint(&dummy_metadata(), "b"))]
fn testValidatedByService(#[case] constraint: UserPassword) {
    assert_eq!("my_service", constraint.validated_by());
}

#[test]
fn testAttributes() {
    let metadata = dummy_metadata();

    let b_constraint = constraint(&metadata, "b");
    assert_eq!("myMessage", b_constraint.message);
    assert_eq!(
        vec!["Default".to_owned(), "UserPasswordDummy".to_owned()],
        b_constraint.base.groups()
    );
    assert_eq!(Value::Null, b_constraint.base.payload);

    let c_constraint = constraint(&metadata, "c");
    assert_eq!(vec!["my_group".to_owned()], c_constraint.base.groups());
    assert_eq!(Value::from("some attached data"), c_constraint.base.payload);
}

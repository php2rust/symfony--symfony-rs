//! Port of Symfony\Bridge\Doctrine\Tests\Validator\Constraints\EntityExistsTest,
//! with the `EntityExistsDummy*` classes of its file (declared in the
//! class table, with their attributes).
//!
//! Upstream: symfony/doctrine-bridge Tests/Validator/Constraints/EntityExistsTest.php

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_doctrine_bridge::validator::constraints::{
    EntityExists, EntityExistsOptions, EntityExistsValidator,
};
use rstest::rstest;
use symfony_type_info::class_table;
use symfony_validator::constraint::Constraint;
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

const SINGLE_INT_ID_ENTITY: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleIntIdEntity";
const MY_ENTITY: &str = "App\\Entity\\MyEntity";

/// `class $short { #[EntityExists(...$arguments)] public $type
/// $property; }`, and the constraint that the attribute loader reads.
fn load(
    short: &str,
    ty: &str,
    property: &str,
    arguments: Vec<(&'static str, Value)>,
) -> EntityExists {
    EntityExists::register();
    let class = format!("Symfony\\Bridge\\Doctrine\\Tests\\Validator\\Constraints\\{short}");
    class_table::declare_class(
        ClassInfo::new(&class).property(PropertyInfo::new(property).typed(ty)),
    );
    attribute::declare(
        &class,
        ClassAttributes {
            properties: vec![(
                property.to_owned(),
                vec![Attribute {
                    name: EntityExists::CLASS.to_owned(),
                    arguments: arguments
                        .into_iter()
                        .map(|(name, value)| (Some(name.to_owned()), Argument::Value(value)))
                        .collect(),
                }],
            )],
            ..ClassAttributes::default()
        },
    );

    let mut metadata = ClassMetadata::new(&class);
    assert!(
        AttributeLoader::default()
            .load_class_metadata(&mut metadata)
            .unwrap()
    );
    metadata.get_property_metadata(property)[0].get_constraints()[0]
        .downcast_ref::<EntityExists>()
        .unwrap()
        .clone()
}

#[rstest]
fn testAttributeWithDefaultOptions() {
    let constraint = load(
        "EntityExistsDummyOne",
        "int",
        "entityId",
        vec![("entityClass", Value::from(SINGLE_INT_ID_ENTITY))],
    );

    assert_eq!(
        (SINGLE_INT_ID_ENTITY, EntityExistsValidator::CLASS),
        (
            constraint.entity_class.as_str(),
            constraint.validated_by().as_ref()
        )
    );
    assert_eq!(
        (None, None, None),
        (
            constraint.em,
            constraint.identifier_field,
            constraint.repository_method
        )
    );
    assert_eq!(
        (
            vec!["Default".to_owned(), "EntityExistsDummyOne".to_owned()],
            "This value is not valid."
        ),
        (
            constraint.base.groups(),
            constraint.invalid_message.as_str()
        )
    );
}

#[rstest]
fn testAttributeWithIdentifierField() {
    let constraint = load(
        "EntityExistsDummyTwo",
        "string",
        "identifier",
        vec![
            ("entityClass", Value::from(MY_ENTITY)),
            ("message", Value::from("myMessage")),
            ("em", Value::from("my_own_entity_manager")),
            ("identifierField", Value::from("uuid")),
            ("groups", Value::from(php_array!["custom_group"])),
            ("payload", Value::from("payload")),
        ],
    );

    assert_eq!(
        (
            MY_ENTITY,
            "myMessage",
            Some("my_own_entity_manager"),
            Some("uuid"),
            None
        ),
        (
            constraint.entity_class.as_str(),
            constraint.message.as_str(),
            constraint.em.as_deref(),
            constraint.identifier_field.as_deref(),
            constraint.repository_method.as_deref()
        )
    );
    assert_eq!(
        (vec!["custom_group".to_owned()], Value::from("payload")),
        (constraint.base.groups(), constraint.base.payload)
    );
}

#[rstest]
fn testAttributeWithRepositoryMethod() {
    let constraint = load(
        "EntityExistsDummyThree",
        "string",
        "identifier",
        vec![
            ("entityClass", Value::from(MY_ENTITY)),
            ("repositoryMethod", Value::from("findByCustom")),
        ],
    );

    assert_eq!(
        (MY_ENTITY, Some("findByCustom"), None),
        (
            constraint.entity_class.as_str(),
            constraint.repository_method.as_deref(),
            constraint.identifier_field.as_deref()
        )
    );
}

#[rstest]
fn testAttributeWithInvalidMessage() {
    let constraint = load(
        "EntityExistsDummyFour",
        "int",
        "entityId",
        vec![
            ("entityClass", Value::from(SINGLE_INT_ID_ENTITY)),
            ("invalidMessage", Value::from("myInvalidMessage")),
        ],
    );

    assert_eq!("myInvalidMessage", constraint.invalid_message);
}

#[rstest]
fn testThrowsWhenIdentifierFieldAndRepositoryMethodAreSetTogether() {
    let error = EntityExists::new(
        MY_ENTITY,
        EntityExistsOptions {
            identifier_field: Some("id".to_owned()),
            repository_method: Some("findByCustom".to_owned()),
            ..EntityExistsOptions::default()
        },
    )
    .unwrap_err();

    assert!(
        error.is_a("Symfony\\Component\\Validator\\Exception\\ConstraintDefinitionException")
            && error.message
                == "The \"identifierField\" and \"repositoryMethod\" options cannot be used together.",
        "{error:?}"
    );
}

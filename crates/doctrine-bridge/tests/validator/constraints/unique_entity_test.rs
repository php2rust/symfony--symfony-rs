//! Port of Symfony\Bridge\Doctrine\Tests\Validator\Constraints\UniqueEntityTest,
//! with its `UniqueEntityDummyOne`, `UniqueEntityDummyTwo` and
//! `UniqueEntityDummyThree` classes (declared in the class table, with
//! their attributes).
//!
//! Upstream: symfony/doctrine-bridge Tests/Validator/Constraints/UniqueEntityTest.php

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::validator::constraints::UniqueEntity;
use rstest::rstest;
use symfony_type_info::class_table::{self, ClassKind};
use symfony_validator::constraint::Constraint;
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

const NAMESPACE: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Validator\\Constraints\\";

/// `(name, value)` of a named argument; `None` names a positional one.
type Arguments = Vec<(Option<&'static str>, Value)>;

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|value| Value::from(*value)),
    ))
}

/// `#[UniqueEntity(...$arguments)] class $short` with private, untyped
/// `properties`.
fn declare(short: &str, properties: &[&str], arguments: Arguments) -> String {
    UniqueEntity::register();
    let class = format!("{NAMESPACE}{short}");
    let mut info = ClassInfo::new(&class);
    info.properties = properties
        .iter()
        .map(|name| PropertyInfo {
            name: (*name).to_owned(),
            class: class.clone(),
            visibility: Visibility::Private,
            set_visibility: None,
            kind: PropertyKind::Instance,
            hooks: Hooks::None,
            ty: None,
            default: Some(Value::Null),
        })
        .collect();
    class_table::declare(info, ClassKind::Class);
    attribute::declare(
        &class,
        ClassAttributes {
            class: vec![Attribute {
                name: UniqueEntity::CLASS.to_owned(),
                arguments: arguments
                    .into_iter()
                    .map(|(name, value)| (name.map(str::to_owned), Argument::Value(value)))
                    .collect(),
            }],
            properties: Vec::new(),
            methods: Vec::new(),
        },
    );
    class
}

/// `$loader->loadClassMetadata($metadata)` and `[$constraint] =
/// $metadata->getConstraints()`.
fn load(class: &str) -> UniqueEntity {
    let mut metadata = ClassMetadata::new(class);
    let loader = AttributeLoader::default();
    assert!(loader.load_class_metadata(&mut metadata).unwrap());
    let constraints = metadata.get_constraints();
    constraints[0]
        .downcast_ref::<UniqueEntity>()
        .unwrap()
        .clone()
}

/// `#[UniqueEntity(['email'], message: 'myMessage')] class
/// UniqueEntityDummyOne`.
#[rstest]
fn testAttributeWithDefaultProperty() {
    let class = declare(
        "UniqueEntityDummyOne",
        &["email"],
        vec![
            (None, list(&["email"])),
            (Some("message"), Value::from("myMessage")),
        ],
    );
    let constraint = load(&class);
    assert_eq!(
        (
            list(&["email"]),
            Value::Bool(true),
            "doctrine.orm.validator.unique".to_owned(),
            vec!["Default".to_owned(), "UniqueEntityDummyOne".to_owned()],
        ),
        (
            constraint.fields.clone(),
            constraint.ignore_null.clone(),
            constraint.validated_by(),
            constraint.base.groups(),
        )
    );
}

/// `#[UniqueEntity(fields: ['isbn'], service: 'my_own_validator', em:
/// 'my_own_entity_manager', entityClass: 'App\Entity\MyEntity',
/// repositoryMethod: 'fetchDifferently')] class UniqueEntityDummyTwo`.
#[rstest]
fn testAttributeWithCustomizedService() {
    let class = declare(
        "UniqueEntityDummyTwo",
        &["isbn"],
        vec![
            (Some("fields"), list(&["isbn"])),
            (Some("service"), Value::from("my_own_validator")),
            (Some("em"), Value::from("my_own_entity_manager")),
            (Some("entityClass"), Value::from("App\\Entity\\MyEntity")),
            (Some("repositoryMethod"), Value::from("fetchDifferently")),
        ],
    );
    let constraint = load(&class);
    assert_eq!(
        (
            list(&["isbn"]),
            "my_own_validator".to_owned(),
            Some("my_own_entity_manager".to_owned()),
            Some("App\\Entity\\MyEntity".to_owned()),
            "fetchDifferently".to_owned(),
        ),
        (
            constraint.fields.clone(),
            constraint.validated_by(),
            constraint.em.clone(),
            constraint.entity_class.clone(),
            constraint.repository_method,
        )
    );
}

/// `#[UniqueEntity('uuid', ignoreNull: false, errorPath: 'id', payload:
/// 'some attached data', groups: ['some_group'])] class
/// UniqueEntityDummyThree`.
#[rstest]
fn testAttributeWithGroupsAndPaylod() {
    let class = declare(
        "UniqueEntityDummyThree",
        &["id", "uuid"],
        vec![
            (None, Value::from("uuid")),
            (Some("ignoreNull"), Value::Bool(false)),
            (Some("errorPath"), Value::from("id")),
            (Some("payload"), Value::from("some attached data")),
            (Some("groups"), list(&["some_group"])),
        ],
    );
    let constraint = load(&class);
    assert_eq!(
        (
            Value::from("uuid"),
            Some("id".to_owned()),
            Value::from("some attached data"),
            vec!["some_group".to_owned()],
        ),
        (
            constraint.fields.clone(),
            constraint.error_path.clone(),
            constraint.base.payload.clone(),
            constraint.base.groups(),
        )
    );
}

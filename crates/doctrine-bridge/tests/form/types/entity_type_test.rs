//! Port of Symfony\Bridge\Doctrine\Tests\Form\Type\EntityTypeTest: the
//! type over entities in an in-memory `SQLite` database.
//!
//! `setUp()` registers symfony/uid's `UuidType` and `UlidType` as the
//! `uuid` and `ulid` DBAL types; symfony/uid is not ported, so the tests
//! keep the `uuid` type of the other tests (`GuidType`), the schema leaves
//! out `UlidIdEntity` (no `ulid` type), and the uid tests stay pending.
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/Type/EntityTypeTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php_value::{Object, PhpArray, Value, php_array};
use php2rust_doctrine_orm::collection_object::ArrayCollectionObject;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use php2rust_doctrine_persistence::ObjectManager;
use rstest::{fixture, rstest};
use symfony_doctrine_bridge::form::doctrine_orm_extension::doctrine_orm_extension;
use symfony_doctrine_bridge::form::types::entity_type;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_form::form_factory::FormFactory;
use symfony_form::form_factory_interface::FormFactoryInterface;
use symfony_form::form_interface::FormRef;
use symfony_form::forms;

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager, fixture};
use crate::mocks::StubRegistry;

const TESTED_TYPE: &str = entity_type::CLASS;

fn class(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

/// `SingleIntIdEntity::class`.
fn single_ident_class() -> String {
    class("SingleIntIdEntity")
}

struct Case {
    em: Arc<EntityManager>,
    factory: Arc<FormFactory>,
}

/// `new $class($id, $name)` of a fixture whose constructor promotes `id`
/// and `name`.
fn entity(short: &str, id: i64, name: &str) -> Object {
    fixture(
        short,
        &[("id", Value::Int(id)), ("name", Value::from(name))],
    )
}

/// The factory over `registry`, as `getExtensions()` makes it.
fn factory_with(registry: Arc<StubRegistry>) -> Arc<FormFactory> {
    let mut builder = forms::create_form_factory_builder();
    builder.add_extension(Arc::new(doctrine_orm_extension(registry)));
    builder.get_form_factory()
}

#[fixture]
fn case() -> Case {
    let em = create_test_entity_manager(None);
    let manager: Arc<dyn ObjectManager> = em.clone();
    let registry = Arc::new(StubRegistry {
        managers: vec![("default".to_owned(), manager)],
        ..StubRegistry::default()
    });
    let classes: Vec<_> = [
        "GroupableEntity",
        "SingleIntIdEntity",
        "SingleIntIdNoToStringEntity",
        "SingleStringIdEntity",
        "SingleAssociationToIntIdEntity",
        "SingleStringCastableIdEntity",
        "CompositeIntIdEntity",
        "CompositeStringIdEntity",
        "UuidIdEntity",
    ]
    .iter()
    .map(|short| em.get_class_metadata(&class(short)).unwrap())
    .collect();
    let tool = SchemaTool::new(&(Arc::clone(&em) as Arc<dyn EntityManagerInterface>));
    let _ = run_now(tool.drop_schema(&classes));
    let _ = run_now(tool.create_schema(&classes));
    Case {
        em,
        factory: factory_with(registry),
    }
}

impl Case {
    /// `persist($entities)`: no clear, because entities managed by the
    /// choice field must be managed!
    fn persist(&self, entities: &[&Object]) {
        for entity in entities {
            self.em.persist(entity).unwrap();
        }
        run_now(self.em.flush()).unwrap();
    }

    fn create(&self, options: PhpArray) -> FormRef {
        self.factory
            .create_named("name", TESTED_TYPE, Value::Null, options)
            .unwrap()
    }
}

#[track_caller]
fn assert_same(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `assertEquals(new ArrayCollection($elements), $actual)`.
#[track_caller]
fn assert_collection(elements: &[&Object], actual: &Value) {
    let collection = ArrayCollectionObject::from_value(actual).expect("an ArrayCollection");
    let actual = collection.lock().to_array();
    assert_eq!(elements.len(), actual.len());
    for (expected, actual) in elements.iter().zip(actual.values()) {
        assert_same(&Value::Object(Arc::clone(expected)), actual);
    }
}

#[rstest]
fn testClassOptionIsRequired(case: Case) {
    let error = case
        .factory
        .create_named("name", TESTED_TYPE, Value::Null, PhpArray::new())
        .err()
        .unwrap();
    assert!(
        error.is_a("Symfony\\Component\\OptionsResolver\\Exception\\MissingOptionsException"),
        "{error:?}"
    );
}

#[rstest]
fn testInvalidClassOption(case: Case) {
    let error = case
        .factory
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            php_array!["class" => "foo"],
        )
        .err()
        .unwrap();
    assert!(
        error.is_a("Symfony\\Component\\Form\\Exception\\RuntimeException"),
        "{error:?}"
    );
}

#[rstest]
#[case::not_expanded(false)]
#[case::expanded(true)]
fn testChoiceTranslationDomainIsDisabledByDefault(case: Case, #[case] expanded: bool) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    case.persist(&[&entity1]);
    let field = case.create(php_array![
        "choices" => php_array![Value::Object(Arc::clone(&entity1))],
        "class" => single_ident_class(),
        "em" => "default",
        "expanded" => expanded,
    ]);
    if expanded {
        let option = field
            .get("1")
            .unwrap()
            .get_config()
            .get_option("translation_domain", Value::Null);
        assert_same(&Value::Bool(false), &option);
    } else {
        let option = field
            .get_config()
            .get_option("choice_translation_domain", Value::Null);
        assert_same(&Value::Bool(false), &option);
    }
}

#[rstest]
fn testSetDataSingleNull(case: Case) {
    let field = case.create(php_array![
        "multiple" => false,
        "em" => "default",
        "class" => single_ident_class(),
    ]);
    field.set_data(Value::Null).unwrap();
    assert_same(&Value::Null, &field.get_data().unwrap());
    assert_same(&Value::from(""), &field.get_view_data().unwrap());
}

/// `setData(null)` on a multiple field.
fn set_data_multiple_null(case: &Case, expanded: bool) {
    let field = case.create(php_array![
        "multiple" => true,
        "expanded" => expanded,
        "em" => "default",
        "class" => single_ident_class(),
    ]);
    field.set_data(Value::Null).unwrap();
    assert_same(&Value::Null, &field.get_data().unwrap());
    assert_same(
        &Value::from(PhpArray::new()),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSetDataMultipleExpandedNull(case: Case) {
    set_data_multiple_null(&case, true);
}

#[rstest]
fn testSetDataMultipleNonExpandedNull(case: Case) {
    set_data_multiple_null(&case, false);
}

#[rstest]
fn testSubmitSingleNonExpandedSingleIdentifier(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(php_array![
        "multiple" => false,
        "expanded" => false,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field.submit(Value::from("2"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&Value::Object(entity2), &field.get_data().unwrap());
    assert_same(&Value::from("2"), &field.get_view_data().unwrap());
}

#[rstest]
fn testSubmitMultipleNonExpandedSingleIdentifier(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(php_array![
        "multiple" => true,
        "expanded" => false,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field
        .submit(Value::from(php_array!["1", "3"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    assert_same(
        &Value::from(php_array!["1", "3"]),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitSingleExpanded(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(php_array![
        "multiple" => false,
        "expanded" => true,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field.submit(Value::from("2"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&Value::Object(entity2), &field.get_data().unwrap());
    assert_same(
        &Value::Bool(false),
        &field.get("1").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(true),
        &field.get("2").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Null,
        &field.get("1").unwrap().get_view_data().unwrap(),
    );
    assert_same(
        &Value::from("2"),
        &field.get("2").unwrap().get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitMultipleExpanded(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Bar");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(php_array![
        "multiple" => true,
        "expanded" => true,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field
        .submit(Value::from(php_array!["1", "3"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    assert_same(
        &Value::Bool(true),
        &field.get("1").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(false),
        &field.get("2").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(true),
        &field.get("3").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::from("1"),
        &field.get("1").unwrap().get_view_data().unwrap(),
    );
    assert_same(
        &Value::Null,
        &field.get("2").unwrap().get_view_data().unwrap(),
    );
    assert_same(
        &Value::from("3"),
        &field.get("3").unwrap().get_view_data().unwrap(),
    );
}

#[rstest]
fn testGetManagerForClassIfNoEm(case: Case) {
    let manager: Arc<dyn ObjectManager> = case.em;
    let registry = Arc::new(StubRegistry {
        manager_for_class: Some(manager),
        ..StubRegistry::default()
    });
    factory_with(Arc::clone(&registry))
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            php_array!["class" => single_ident_class(), "required" => false, "choice_label" => "name"],
        )
        .unwrap();
    assert_eq!(0, registry.get_manager_calls.load(Ordering::SeqCst));
    assert_eq!(
        vec![single_ident_class()],
        *registry.get_manager_for_class_calls.lock().unwrap()
    );
}

#[rstest]
fn testExplicitEm(case: Case) {
    let manager: Arc<dyn ObjectManager> = case.em;
    let registry = Arc::new(StubRegistry::default());
    factory_with(Arc::clone(&registry))
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            php_array![
                "em" => ObjectManagerObject::value(&manager),
                "class" => single_ident_class(),
                "choice_label" => "name",
            ],
        )
        .unwrap();
    assert_eq!(0, registry.get_manager_calls.load(Ordering::SeqCst));
    assert!(
        registry
            .get_manager_for_class_calls
            .lock()
            .unwrap()
            .is_empty()
    );
}

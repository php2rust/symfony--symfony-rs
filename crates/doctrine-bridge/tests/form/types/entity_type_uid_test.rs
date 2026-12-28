//! Port of Symfony\Bridge\Doctrine\Tests\Form\Type\EntityTypeTest, uid tests:
//! the `uid_format` option over `UuidIdEntity` and `UlidIdEntity`, with
//! the bridge's `UuidType` and `UlidType` as the `uuid` and `ulid` DBAL
//! types (see `tests/uid_main.rs`).
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/Type/EntityTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::doctrine_orm_extension::doctrine_orm_extension;
use php2rs_rustfony_doctrine_bridge::form::types::entity_type;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use php2rust_doctrine_persistence::ObjectManager;
use rstest::{fixture, rstest};
use symfony_form::callable::Callable;
use symfony_form::choice_list::view::ChoiceView;
use symfony_form::form_factory::FormFactory;
use symfony_form::form_factory_interface::FormFactoryInterface;
use symfony_form::form_interface::FormRef;
use symfony_form::forms;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Ulid, Uuid};

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager, fixture};
use crate::mocks::StubRegistry;
use crate::register_uid_types;

const TESTED_TYPE: &str = entity_type::CLASS;

const UUID: &str = "71c5fd46-3f16-4abb-bad7-90ac1e654a2d";

const ULID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";

struct Case {
    em: Arc<EntityManager>,
    factory: Arc<FormFactory>,
}

#[fixture]
fn case() -> Case {
    register_uid_types();
    let em = create_test_entity_manager(None);
    let manager: Arc<dyn ObjectManager> = em.clone();
    let registry = Arc::new(StubRegistry {
        managers: vec![("default".to_owned(), manager)],
        ..StubRegistry::default()
    });
    let classes: Vec<_> = ["UuidIdEntity", "UlidIdEntity"]
        .iter()
        .map(|short| {
            em.get_class_metadata(&format!("{FIXTURES}{short}"))
                .unwrap()
        })
        .collect();
    let tool = SchemaTool::new(&(Arc::clone(&em) as Arc<dyn EntityManagerInterface>));
    let _ = run_now(tool.drop_schema(&classes));
    run_now(tool.create_schema(&classes)).unwrap();
    let mut builder = forms::create_form_factory_builder();
    builder.add_extension(Arc::new(doctrine_orm_extension(registry)));
    Case {
        em,
        factory: builder.get_form_factory(),
    }
}

impl Case {
    /// `persist([$entity])`.
    fn persist(&self, entity: &Object) {
        self.em.persist(entity).unwrap();
        run_now(self.em.flush()).unwrap();
    }

    /// `createNamed('name', static::TESTED_TYPE, null, [...$options])`
    /// with `'em' => 'default'` and a `static fn () => 'label'` label.
    fn create(&self, class: &str, uid_format: Option<&str>) -> FormRef {
        let mut options = php_array![
            "em" => "default",
            "class" => format!("{FIXTURES}{class}"),
            "choice_label" => Callable::new(|_| Ok(Value::from("label"))).to_value(),
        ];
        if let Some(format) = uid_format {
            options.insert("uid_format", Value::from(format));
        }
        self.factory
            .create_named("name", TESTED_TYPE, Value::Null, options)
            .unwrap()
    }

    /// The `value`s of the view's choices.
    fn choice_values(&self, class: &str, uid_format: Option<&str>) -> Vec<Value> {
        let choices = self
            .create(class, uid_format)
            .create_view(None)
            .unwrap()
            .var("choices");
        let Value::Array(choices) = choices else {
            panic!("no choices: {choices:?}");
        };
        choices
            .values()
            .map(|choice| {
                let view = choice
                    .as_object()
                    .and_then(|object| object.downcast_ref::<ChoiceView>().cloned())
                    .expect("a choice view");
                Value::String(view.value)
            })
            .collect()
    }
}

/// `new UuidIdEntity($uuid)`.
fn uuid_entity(uuid: &Uuid) -> Object {
    fixture(
        "UuidIdEntity",
        &[("id", UidValue::value(Uid::Uuid(uuid.clone())))],
    )
}

/// `new UlidIdEntity($ulid)`.
fn ulid_entity(ulid: &Ulid) -> Object {
    fixture(
        "UlidIdEntity",
        &[("id", UidValue::value(Uid::Ulid(ulid.clone())))],
    )
}

fn uuid() -> Uuid {
    Uuid::from_string(UUID.as_bytes()).unwrap()
}

fn ulid() -> Ulid {
    Ulid::from_string(ULID.as_bytes()).unwrap()
}

fn uuid_choice_values(case: &Case, uid_format: Option<&str>) -> Vec<Value> {
    case.persist(&uuid_entity(&uuid()));
    case.choice_values("UuidIdEntity", uid_format)
}

fn ulid_choice_values(case: &Case, uid_format: Option<&str>) -> Vec<Value> {
    case.persist(&ulid_entity(&ulid()));
    case.choice_values("UlidIdEntity", uid_format)
}

#[rstest]
fn testUidFormatBase58WithUuid(case: Case) {
    assert_eq!(
        vec![Value::from(uuid().to_base58())],
        uuid_choice_values(&case, Some("base58"))
    );
}

#[rstest]
fn testUidFormatBase32WithUuid(case: Case) {
    assert_eq!(
        vec![Value::from(uuid().to_base32())],
        uuid_choice_values(&case, Some("base32"))
    );
}

#[rstest]
fn testUidFormatBase58WithUlid(case: Case) {
    assert_eq!(
        vec![Value::from(ulid().to_base58())],
        ulid_choice_values(&case, Some("base58"))
    );
}

#[rstest]
fn testUidFormatRfc4122WithUlid(case: Case) {
    assert_eq!(
        vec![Value::from(ulid().to_rfc4122())],
        ulid_choice_values(&case, Some("rfc4122"))
    );
}

#[rstest]
fn testSubmitWithUidFormat(case: Case) {
    let entity1 = uuid_entity(&uuid());
    case.persist(&entity1);
    let form = case.create("UuidIdEntity", Some("base58"));
    form.submit(Value::from(uuid().to_base58()), true).unwrap();
    assert_eq!(
        (true, true),
        (
            form.is_synchronized(),
            Value::Object(entity1).identical(&form.get_data().unwrap())
        )
    );
}

#[rstest]
fn testUidFormatDefaultBehavior(case: Case) {
    // Default behavior: UUID uses __toString() which is RFC4122 format
    assert_eq!(
        vec![Value::from(uuid().to_rfc4122())],
        uuid_choice_values(&case, None)
    );
}

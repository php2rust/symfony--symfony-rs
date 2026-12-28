//! Port of `EntityTypePerformanceTest`: forty entity fields over 300
//! entities, each built and viewed within the one second that
//! `FormPerformanceTestCase::setMaxRunningTime(1)` allows.
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/Type/EntityTypePerformanceTest.php

use std::sync::Arc;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::doctrine_orm_extension::doctrine_orm_extension;
use php2rs_rustfony_doctrine_bridge::form::types::entity_type;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use php2rust_doctrine_persistence::ObjectManager;
use rstest::{fixture, rstest};
use symfony_form::form_factory::FormFactory;
use symfony_form::form_factory_interface::FormFactoryInterface;
use symfony_form::forms;

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager, fixture};
use crate::mocks::StubRegistry;

/// `SingleIntIdEntity::class`.
fn entity_class() -> String {
    format!("{FIXTURES}SingleIntIdEntity")
}

struct Case {
    em: Arc<EntityManager>,
    factory: Arc<FormFactory>,
}

/// `$name = 65 + (int) \chr($id % 57)`: `(int)` of a one-character
/// string is its digit, or 0.
fn name(id: i64) -> i64 {
    let c = u8::try_from(id % 57).unwrap_or(0);
    65 + if c.is_ascii_digit() {
        i64::from(c - b'0')
    } else {
        0
    }
}

/// `getExtensions()` and `setUp()`: the schema of `SingleIntIdEntity`
/// with 300 entities.
#[fixture]
fn case() -> Case {
    let em = create_test_entity_manager(None);
    let manager: Arc<dyn ObjectManager> = em.clone();
    let registry = Arc::new(StubRegistry {
        managers: vec![("default".to_owned(), Arc::clone(&manager))],
        manager_for_class: Some(manager),
        ..StubRegistry::default()
    });
    let mut builder = forms::create_form_factory_builder();
    builder.add_extension(Arc::new(doctrine_orm_extension(registry)));
    let factory = builder.get_form_factory();

    let classes = vec![em.get_class_metadata(&entity_class()).unwrap()];
    let tool = SchemaTool::new(&(Arc::clone(&em) as Arc<dyn EntityManagerInterface>));
    let _ = run_now(tool.drop_schema(&classes));
    let _ = run_now(tool.create_schema(&classes));

    for id in 1..=300 {
        let entity = fixture(
            "SingleIntIdEntity",
            &[("id", Value::Int(id)), ("name", Value::Int(name(id)))],
        );
        em.persist(&entity).unwrap();
    }
    run_now(em.flush()).unwrap();

    Case { em, factory }
}

impl Case {
    /// `$this->em->createQuery('SELECT c FROM '.ENTITY_CLASS.' c')->getResult()`.
    fn choices(&self) -> Value {
        run_now(
            self.em
                .create_query(&format!("SELECT c FROM {} c", entity_class()))
                .get_object_result(),
        )
        .unwrap()
    }

    /// Forty entity fields with `options`, each viewed (forcing the
    /// loading of the choice list); the time it took.
    fn create_forty(&self, options: &PhpArray) -> Duration {
        let start = Instant::now();
        for _ in 0..40 {
            let mut merged = php_array!["class" => entity_class()];
            for (key, value) in options.iter() {
                merged.insert(key.clone(), value.clone());
            }
            let form = self
                .factory
                .create(entity_type::CLASS, Value::Null, merged)
                .unwrap();

            // force loading of the choice list
            form.create_view(None).unwrap();
        }
        start.elapsed()
    }
}

/// `setMaxRunningTime(1)`.
const MAX_RUNNING_TIME: Duration = Duration::from_secs(1);

/// This test case is realistic in collection forms where each
/// row contains the same entity field.
#[rstest]
fn testCollapsedEntityField(case: Case) {
    let time = case.create_forty(&PhpArray::new());
    assert!(
        time <= MAX_RUNNING_TIME,
        "expected running time: <= {MAX_RUNNING_TIME:?} but was: {time:?}"
    );
}

#[rstest]
fn testCollapsedEntityFieldWithChoices(case: Case) {
    let choices = case.choices();
    let time = case.create_forty(&php_array!["choices" => choices]);
    assert!(
        time <= MAX_RUNNING_TIME,
        "expected running time: <= {MAX_RUNNING_TIME:?} but was: {time:?}"
    );
}

#[rstest]
fn testCollapsedEntityFieldWithPreferredChoices(case: Case) {
    let choices = case.choices();
    let time = case.create_forty(&php_array!["preferred_choices" => choices]);
    assert!(
        time <= MAX_RUNNING_TIME,
        "expected running time: <= {MAX_RUNNING_TIME:?} but was: {time:?}"
    );
}

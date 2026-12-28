//! The mocked query builder of `ORMQueryBuilderLoaderTest`: upstream mocks
//! the builder's `getQuery()` and checks the one `setParameter()` call;
//! here a [`RecordingQuery`] stands in for the query through
//! `OrmQueryBuilderLoader::with_get_query`. Shared by the tests of the
//! main and the `uid` test binaries.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::form::choice_list::{
    EntityLoaderInterface, EntityQuery, OrmQueryBuilderLoader,
};
use php2rust_doctrine_dbal::ArrayParameterType;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::query_builder::QueryBuilder;

use crate::doctrine_test_helper::create_test_entity_manager;

pub type SetParameterCall = (String, PhpArray, ArrayParameterType);

/// The recorded calls of the mocked query and builder.
#[derive(Default)]
pub struct Calls {
    pub get_query: usize,
    pub set_parameter: Vec<SetParameterCall>,
}

/// The mocked query: `getResult()` gives `[]`.
struct RecordingQuery(Arc<Mutex<Calls>>);

impl EntityQuery for RecordingQuery {
    fn set_parameter(
        &self,
        key: &str,
        value: PhpArray,
        r#type: ArrayParameterType,
    ) -> Result<(), Thrown> {
        self.0
            .lock()
            .unwrap()
            .set_parameter
            .push((key.to_owned(), value, r#type));
        Ok(())
    }

    fn execute(&self) -> Result<Value, Thrown> {
        Ok(Value::from(PhpArray::new()))
    }

    fn get_result(&self) -> Result<Value, Thrown> {
        Ok(Value::from(PhpArray::new()))
    }
}

/// `$qb->select('e')->from($classname, 'e')` on a mocked builder of this
/// entity manager, and the loader over it.
pub fn loader_of(
    em: Arc<dyn EntityManagerInterface>,
    class: &str,
) -> (OrmQueryBuilderLoader, Arc<Mutex<Calls>>) {
    let class = class.to_owned();
    let calls = Arc::new(Mutex::new(Calls::default()));
    let recorded = Arc::clone(&calls);
    let loader = OrmQueryBuilderLoader::with_get_query(
        Arc::new(move || {
            let mut qb: QueryBuilder = em.create_query_builder();
            qb.select(vec![Value::from("e")])?.from(&class, "e", None)?;
            Ok(qb)
        }),
        Arc::new(move |_qb: &QueryBuilder| {
            recorded.lock().unwrap().get_query += 1;
            Ok(Box::new(RecordingQuery(Arc::clone(&recorded))) as Box<dyn EntityQuery>)
        }),
    );
    (loader, calls)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the cases build the values inline"
)]
pub fn check(class: &str, identifier: &str, values: PhpArray, expected: SetParameterCall) {
    check_on(
        create_test_entity_manager(None),
        class,
        identifier,
        &values,
        expected,
    );
}

/// [`check()`], on this entity manager.
pub fn check_on(
    em: Arc<dyn EntityManagerInterface>,
    class: &str,
    identifier: &str,
    values: &PhpArray,
    expected: SetParameterCall,
) {
    let (loader, calls) = loader_of(em, class);
    loader.get_entities_by_ids(identifier, values).unwrap();
    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.get_query);
    assert_eq!(vec![expected], calls.set_parameter);
}

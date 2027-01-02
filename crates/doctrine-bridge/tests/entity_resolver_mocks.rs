//! PHPUnit's mocks of `ObjectManager`, `ObjectRepository` and
//! `ExpressionLanguage` for the entity value resolver tests: the mocked
//! calls are recorded and checked with the result.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::argument_resolver::entity_value_resolver::ExpressionEvaluator;
use php2rs_rustfony_doctrine_bridge::attribute::map_entity::MapEntity;
use php2rust_doctrine_persistence::mapping::{ClassMetadata, ClassMetadataFactory};
use php2rust_doctrine_persistence::{ObjectManager, ObjectRepository};

use crate::mocks::StubRegistry;

pub type Find = Box<dyn Fn(&Value) -> Result<Option<Object>, Thrown> + Send + Sync>;
/// The `evaluate()` calls: the expression and the variables.
pub type Calls = Arc<Mutex<Vec<(String, PhpArray)>>>;
pub type FindOneBy = Box<dyn Fn(&PhpArray) -> Result<Option<Object>, Thrown> + Send + Sync>;

/// What `findBy()` gets: the criteria, the order, the limit, the offset.
pub type FindByArguments = (PhpArray, Option<PhpArray>, Option<i64>, Option<i64>);

/// `createMock(ObjectRepository::class)`: `find()`, `findBy()` and
/// `findOneBy()` as configured (a call that is not configured fails the test); the calls
/// are recorded.
#[derive(Default)]
pub struct MockRepository {
    pub find: Option<Find>,
    pub find_one_by: Option<FindOneBy>,
    /// What `findBy()` returns.
    pub find_by: Option<Vec<Object>>,
    /// What `findBy()` throws.
    pub find_by_error: Option<Thrown>,
    pub find_calls: Mutex<Vec<Value>>,
    pub find_one_by_calls: Mutex<Vec<PhpArray>>,
    pub find_by_calls: Mutex<Vec<FindByArguments>>,
}

impl MockRepository {
    pub fn find_calls(&self) -> Vec<Value> {
        self.find_calls.lock().unwrap().clone()
    }

    pub fn find_one_by_calls(&self) -> Vec<PhpArray> {
        self.find_one_by_calls.lock().unwrap().clone()
    }

    pub fn find_by_calls(&self) -> Vec<FindByArguments> {
        self.find_by_calls.lock().unwrap().clone()
    }
}

impl ObjectRepository for MockRepository {
    fn find(&self, id: &Value) -> Result<Option<Object>, Thrown> {
        self.find_calls.lock().unwrap().push(id.clone());
        (self.find.as_ref().expect("find() is not expected"))(id)
    }

    fn find_all(&self) -> Result<Vec<Object>, Thrown> {
        panic!("findAll() is not expected")
    }

    fn find_by(
        &self,
        criteria: &PhpArray,
        order_by: Option<&PhpArray>,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<Vec<Object>, Thrown> {
        self.find_by_calls.lock().unwrap().push((
            criteria.clone(),
            order_by.cloned(),
            limit,
            offset,
        ));
        if let Some(error) = &self.find_by_error {
            return Err(error.clone());
        }
        Ok(self.find_by.clone().expect("findBy() is not expected"))
    }

    fn find_one_by(&self, criteria: &PhpArray) -> Result<Option<Object>, Thrown> {
        self.find_one_by_calls
            .lock()
            .unwrap()
            .push(criteria.clone());
        (self
            .find_one_by
            .as_ref()
            .expect("findOneBy() is not expected"))(criteria)
    }

    fn get_class_name(&self) -> String {
        "stdClass".to_owned()
    }
}

/// `createMock(ObjectManager::class)`: `getRepository()` gives
/// `repository` (or fails the test) and records the classes;
/// `getClassMetadata()` is never expected.
#[derive(Default)]
pub struct MockManager {
    pub repository: Option<Arc<MockRepository>>,
    pub get_repository_calls: Mutex<Vec<String>>,
}

impl MockManager {
    pub fn with_repository(repository: MockRepository) -> (Arc<Self>, Arc<MockRepository>) {
        let repository = Arc::new(repository);
        let manager = Arc::new(Self {
            repository: Some(Arc::clone(&repository)),
            ..Self::default()
        });
        (manager, repository)
    }

    pub fn get_repository_calls(&self) -> Vec<String> {
        self.get_repository_calls.lock().unwrap().clone()
    }
}

impl ObjectManager for MockManager {
    fn find(&self, _: &str, _: &Value) -> Result<Option<Object>, Thrown> {
        panic!("find() is not expected")
    }

    fn persist(&self, _: &Object) -> Result<(), Thrown> {
        panic!("persist() is not expected")
    }

    fn remove(&self, _: &Object) -> Result<(), Thrown> {
        panic!("remove() is not expected")
    }

    fn clear(&self) -> Result<(), Thrown> {
        panic!("clear() is not expected")
    }

    fn detach(&self, _: &Object) -> Result<(), Thrown> {
        panic!("detach() is not expected")
    }

    fn refresh(&self, _: &Object) -> Result<(), Thrown> {
        panic!("refresh() is not expected")
    }

    fn flush(&self) -> Result<(), Thrown> {
        panic!("flush() is not expected")
    }

    fn get_repository(&self, class: &str) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        self.get_repository_calls
            .lock()
            .unwrap()
            .push(class.to_owned());
        let repository = self
            .repository
            .as_ref()
            .expect("getRepository() is not expected");
        Ok(Arc::clone(repository) as Arc<dyn ObjectRepository>)
    }

    fn get_class_metadata(&self, _: &str) -> Result<Arc<dyn ClassMetadata>, Thrown> {
        panic!("getClassMetadata() is not expected")
    }

    fn get_metadata_factory(&self) -> Arc<dyn ClassMetadataFactory> {
        panic!("getMetadataFactory() is not expected")
    }

    fn initialize_object(&self, _: &Object) -> Result<(), Thrown> {
        panic!("initializeObject() is not expected")
    }

    fn is_uninitialized_object(&self, _: &Value) -> bool {
        false
    }

    fn contains(&self, _: &Object) -> bool {
        false
    }
}

/// `createRegistry($manager)`: `getManagerForClass()` and `getManager()`
/// give `$manager`; without one, `getManager()` throws an
/// `InvalidArgumentException`.
pub fn create_registry(manager: Option<Arc<MockManager>>) -> Arc<StubRegistry> {
    let manager = manager.map(|manager| manager as Arc<dyn ObjectManager>);
    Arc::new(StubRegistry {
        managers: manager
            .iter()
            .map(|manager| ("default".to_owned(), Arc::clone(manager)))
            .collect(),
        manager_for_class: manager,
        ..StubRegistry::default()
    })
}

/// `new MapEntity(...$arguments)`.
pub fn map_entity(arguments: &[(&str, Value)]) -> MapEntity {
    let mut named = PhpArray::new();
    for (name, value) in arguments {
        named.insert(*name, value.clone());
    }
    MapEntity::from_arguments(&named).unwrap()
}

pub fn std_class() -> Object {
    php2rs_compatibility_tools::value::value::new_object(StdClass::from_array(PhpArray::new()))
}

/// `createMock(ExpressionLanguage::class)`: `evaluate()` gives what
/// `result` gives, and the calls are recorded.
pub fn language(
    result: impl Fn() -> Result<Value, Thrown> + Send + Sync + 'static,
) -> (ExpressionEvaluator, Calls) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&calls);
    let evaluate: ExpressionEvaluator = Arc::new(move |expr, variables| {
        recorded
            .lock()
            .unwrap()
            .push((expr.to_owned(), variables.clone()));
        result()
    });
    (evaluate, calls)
}

/// `assertSame($expected, $actual)` on a list of resolved values.
pub fn same(expected: &[Value], actual: &[Value]) -> bool {
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(e, a)| e.identical(a))
}

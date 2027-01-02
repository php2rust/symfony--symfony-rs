//! PHPUnit's mocks and stubs of the Doctrine interfaces the tests use.
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::form::choice_list::{
    EntityLoaderInterface, IdReaderInterface,
};
use php2rust_doctrine_dbal::Exception;
use php2rust_doctrine_orm::exception::from_dbal;
use php2rust_doctrine_persistence::mapping::{ClassMetadata, ClassMetadataFactory};
use php2rust_doctrine_persistence::{ObjectManager, ObjectRepository};
use symfony_form::exception::Error;

/// `createMock(ObjectRepository::class)`: `findAll()` returns `all` and
/// counts its calls.
#[derive(Default)]
pub struct MockRepository {
    pub all: Mutex<Vec<Object>>,
    pub find_all_calls: AtomicUsize,
}

impl MockRepository {
    pub fn find_all_calls(&self) -> usize {
        self.find_all_calls.load(Ordering::SeqCst)
    }
}

impl ObjectRepository for MockRepository {
    fn find(&self, _: &Value) -> Result<Option<Object>, Thrown> {
        panic!("find() is not expected")
    }

    fn find_all(&self) -> Result<Vec<Object>, Thrown> {
        self.find_all_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.all.lock().unwrap().clone())
    }

    fn find_by(
        &self,
        _: &PhpArray,
        _: Option<&PhpArray>,
        _: Option<i64>,
        _: Option<i64>,
    ) -> Result<Vec<Object>, Thrown> {
        panic!("findBy() is not expected")
    }

    fn find_one_by(&self, _: &PhpArray) -> Result<Option<Object>, Thrown> {
        panic!("findOneBy() is not expected")
    }

    fn get_class_name(&self) -> String {
        "stdClass".to_owned()
    }
}

/// `createDriverException($sqlState)`: `new DriverException(new class('The
/// query failed.', $sqlState) extends AbstractException {}, null)`.
pub fn driver_exception(sql_state: &str) -> Thrown {
    let driver = Exception::driver(
        Exception::ABSTRACT_DRIVER_EXCEPTION,
        "The query failed.",
        Some(sql_state.to_owned()),
        0,
    );
    from_dbal(&Exception::driver_exception(
        Exception::DRIVER_EXCEPTION,
        driver,
        None,
    ))
}

/// `createStub(ObjectManager::class)`: `getRepository()` returns
/// `repository`, `getClassMetadata()` returns `metadata`.
pub struct StubObjectManager {
    pub repository: Arc<dyn ObjectRepository>,
    pub metadata: Arc<dyn ClassMetadata>,
}

impl ObjectManager for StubObjectManager {
    fn find(&self, _: &str, _: &Value) -> Result<Option<Object>, Thrown> {
        Ok(None)
    }

    fn persist(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn remove(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn clear(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn detach(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn refresh(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn flush(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn get_repository(&self, _: &str) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        Ok(Arc::clone(&self.repository))
    }

    fn get_class_metadata(&self, _: &str) -> Result<Arc<dyn ClassMetadata>, Thrown> {
        Ok(Arc::clone(&self.metadata))
    }

    fn get_metadata_factory(&self) -> Arc<dyn ClassMetadataFactory> {
        panic!("getMetadataFactory() is not expected")
    }

    fn initialize_object(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn is_uninitialized_object(&self, _: &Value) -> bool {
        false
    }

    fn contains(&self, _: &Object) -> bool {
        false
    }
}

/// `createMock(IdReader::class)`: `isSingleId()`, `getIdField()` and
/// `getIdValue()` (a map of objects to ids) as configured; counts the
/// `getIdValue()` calls.
#[derive(Default)]
pub struct MockIdReader {
    pub single_id: bool,
    pub id_field: String,
    pub id_values: Vec<(Value, String)>,
    pub get_id_value_calls: AtomicUsize,
    pub is_single_id_calls: AtomicUsize,
}

impl IdReaderInterface for MockIdReader {
    fn is_single_id(&self) -> bool {
        self.is_single_id_calls.fetch_add(1, Ordering::SeqCst);
        self.single_id
    }

    fn is_int_id(&self) -> bool {
        false
    }

    fn get_id_value(&self, object: Option<&Value>) -> Result<String, Error> {
        self.get_id_value_calls.fetch_add(1, Ordering::SeqCst);
        let object = object.cloned().unwrap_or_default();
        Ok(self
            .id_values
            .iter()
            .find(|(o, _)| o.identical(&object))
            .map_or_else(String::new, |(_, id)| id.clone()))
    }

    fn get_id_field(&self) -> String {
        self.id_field.clone()
    }
}

/// `createMock(EntityLoaderInterface::class)`: returns `entities`, and
/// records the `getEntitiesByIds()` calls.
#[derive(Default)]
pub struct MockEntityLoader {
    pub entities: PhpArray,
    pub get_entities_calls: AtomicUsize,
    pub by_ids: Mutex<Vec<(String, PhpArray)>>,
}

impl EntityLoaderInterface for MockEntityLoader {
    fn get_entities(&self) -> Result<PhpArray, Error> {
        self.get_entities_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.entities.clone())
    }

    fn get_entities_by_ids(&self, identifier: &str, values: &PhpArray) -> Result<PhpArray, Error> {
        self.by_ids
            .lock()
            .unwrap()
            .push((identifier.to_owned(), values.clone()));
        Ok(self.entities.clone())
    }
}

/// A `ManagerRegistry` mock: `getManager()` gives the first of
/// `managers`, `getManagers()` all of them, `getManagerForClass()` gives
/// `manager_for_class`; the calls are counted.
#[derive(Default)]
pub struct StubRegistry {
    pub managers: Vec<(String, Arc<dyn ObjectManager>)>,
    pub manager_for_class: Option<Arc<dyn ObjectManager>>,
    pub get_managers_calls: AtomicUsize,
    pub get_manager_calls: AtomicUsize,
    pub get_manager_for_class_calls: Mutex<Vec<String>>,
}

impl StubRegistry {
    pub fn get_managers_calls(&self) -> usize {
        self.get_managers_calls.load(Ordering::SeqCst)
    }
}

impl php2rust_doctrine_persistence::ConnectionRegistry for StubRegistry {
    fn get_default_connection_name(&self) -> String {
        "default".to_owned()
    }

    fn get_connection(
        &self,
        _name: Option<&str>,
    ) -> Result<php2rust_doctrine_persistence::Connection, Thrown> {
        Err(Thrown::new("LogicException", "no connections", 0))
    }

    fn get_connections(
        &self,
    ) -> Result<Vec<(String, php2rust_doctrine_persistence::Connection)>, Thrown> {
        Ok(Vec::new())
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

impl php2rust_doctrine_persistence::ManagerRegistry for StubRegistry {
    fn get_default_manager_name(&self) -> String {
        "default".to_owned()
    }

    fn get_manager(&self, _name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        self.get_manager_calls.fetch_add(1, Ordering::SeqCst);
        self.managers
            .first()
            .map(|(_, manager)| Arc::clone(manager))
            .ok_or_else(|| Thrown::new("InvalidArgumentException", "no manager", 0))
    }

    fn get_managers(&self) -> Result<Vec<(String, Arc<dyn ObjectManager>)>, Thrown> {
        self.get_managers_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.managers.clone())
    }

    fn reset_manager(&self, name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        self.get_manager(name)
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        self.managers
            .iter()
            .map(|(name, _)| (name.clone(), name.clone()))
            .collect()
    }

    fn get_repository(
        &self,
        persistent_object: &str,
        _persistent_manager_name: Option<&str>,
    ) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        self.get_manager(None)?.get_repository(persistent_object)
    }

    fn get_manager_for_class(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        self.get_manager_for_class_calls
            .lock()
            .unwrap()
            .push(class.to_owned());
        Ok(self.manager_for_class.clone())
    }
}

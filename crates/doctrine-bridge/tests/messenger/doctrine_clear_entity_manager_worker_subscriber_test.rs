//! Port of `DoctrineClearEntityManagerWorkerSubscriberTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineClearEntityManagerWorkerSubscriberTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Object, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::messenger::DoctrineClearEntityManagerWorkerSubscriber;
use php2rust_doctrine_persistence::mapping::{ClassMetadata, ClassMetadataFactory};
use php2rust_doctrine_persistence::{
    Connection, ConnectionRegistry, ManagerRegistry, ObjectManager, ObjectRepository,
};
use rstest::rstest;

/// `createMock(EntityManagerInterface::class)`: counts the `clear()`
/// calls.
#[derive(Default)]
struct ClearCountingManager {
    clear_calls: AtomicUsize,
}

impl ObjectManager for ClearCountingManager {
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
        self.clear_calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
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

    fn get_repository(&self, _: &str) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        panic!("getRepository() is not expected")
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
        panic!("isUninitializedObject() is not expected")
    }

    fn contains(&self, _: &Object) -> bool {
        panic!("contains() is not expected")
    }
}

/// `createStub(ManagerRegistry::class)`: `getManagers()` gives the two
/// managers.
struct StubRegistry {
    managers: Vec<Arc<ClearCountingManager>>,
}

impl ConnectionRegistry for StubRegistry {
    fn get_default_connection_name(&self) -> String {
        String::new()
    }

    fn get_connection(&self, _name: Option<&str>) -> Result<Connection, Thrown> {
        panic!("getConnection() is not expected")
    }

    fn get_connections(&self) -> Result<Vec<(String, Connection)>, Thrown> {
        Ok(Vec::new())
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

impl ManagerRegistry for StubRegistry {
    fn get_default_manager_name(&self) -> String {
        String::new()
    }

    fn get_manager(&self, _name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        panic!("getManager() is not expected")
    }

    fn get_managers(&self) -> Result<Vec<(String, Arc<dyn ObjectManager>)>, Thrown> {
        Ok(self
            .managers
            .iter()
            .enumerate()
            .map(|(i, m)| (i.to_string(), Arc::clone(m) as Arc<dyn ObjectManager>))
            .collect())
    }

    fn reset_manager(&self, _name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        panic!("resetManager() is not expected")
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn get_repository(
        &self,
        _persistent_object: &str,
        _persistent_manager_name: Option<&str>,
    ) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        panic!("getRepository() is not expected")
    }

    fn get_manager_for_class(
        &self,
        _class: &str,
    ) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        panic!("getManagerForClass() is not expected")
    }
}

#[rstest]
fn testMiddlewareClearEntityManager() {
    let entity_manager1 = Arc::new(ClearCountingManager::default());
    let entity_manager2 = Arc::new(ClearCountingManager::default());
    let registry = StubRegistry {
        managers: vec![Arc::clone(&entity_manager1), Arc::clone(&entity_manager2)],
    };

    let subscriber = DoctrineClearEntityManagerWorkerSubscriber::new(Arc::new(registry));
    subscriber.on_worker_message_handled().unwrap();

    assert_eq!(
        (
            entity_manager1.clear_calls.load(Ordering::SeqCst),
            entity_manager2.clear_calls.load(Ordering::SeqCst)
        ),
        (1, 1)
    );
}

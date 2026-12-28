//! Session/SessionFactoryTest.php at symfony/http-foundation v8.2.2. Names
//! and assertions are PHPUnit's. `assertSame()` of objects compares the
//! `Arc`s' addresses.
//!
//! Upstream: symfony/http-foundation Tests/Session/SessionFactoryTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_http_foundation::exception::Error;
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use php2rs_rustfony_http_foundation::session::attribute::attribute_bag::AttributeBag;
use php2rs_rustfony_http_foundation::session::session_bag_interface::{
    SessionBagInterface, same_bag,
};
use php2rs_rustfony_http_foundation::session::session_factory::{
    AttributeBagFactory, SessionFactory,
};
use php2rs_rustfony_http_foundation::session::session_factory_interface::SessionFactoryInterface;
use php2rs_rustfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use php2rs_rustfony_http_foundation::session::storage::session_storage_factory_interface::SessionStorageFactoryInterface;
use php2rs_rustfony_http_foundation::session::storage::session_storage_interface::SessionStorageInterface;

#[derive(Debug)]
struct StorageFactory;

impl SessionStorageFactoryInterface for StorageFactory {
    fn create_storage(
        &self,
        _request: Option<&RequestHandle>,
    ) -> Result<Arc<dyn SessionStorageInterface>, Error> {
        Ok(Arc::new(MockArraySessionStorage::default()))
    }
}

#[test]
fn testCreateSessionWithAttributeBagFactory() -> Result<(), Box<dyn std::error::Error>> {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::default()));
    let bags: Arc<Mutex<Vec<Arc<dyn SessionBagInterface>>>> = Arc::default();
    let made = Arc::clone(&bags);
    let factory: AttributeBagFactory = Arc::new(move || {
        let bag = Arc::new(AttributeBag::new("_sf2_attributes").with_options(true, false));
        made.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(bag.clone());
        Ok(bag)
    });
    let factory = SessionFactory::new(request_stack, Arc::new(StorageFactory), None, Some(factory));

    let session1 = factory.create_session()?;
    let session2 = factory.create_session()?;

    let bags = bags.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(2, bags.len());
    assert!(same_bag(&bags[0], &session1.get_bag("attributes")?));
    assert!(same_bag(&bags[1], &session2.get_bag("attributes")?));
    Ok(())
}

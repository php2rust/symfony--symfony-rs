//! Sessions for the value resolver tests: `new Session(new
//! MockArraySessionStorage())` and the `ExtendingSession` fixture, a PHP
//! subclass of `Session` (a `Session` inside, declared as a session
//! class).
//!
//! Upstream: symfony/http-kernel Tests/Fixtures/Controller/ExtendingSession.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::exception::Result;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::flash_bag_aware_session_interface::FlashBagAwareSessionInterface;
use symfony_http_foundation::session::session_bag_interface::SessionBagInterface;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::metadata_bag::MetadataBag;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_http_foundation::session_object::{
    FLASH_BAG_AWARE_SESSION_INTERFACE, SESSION, SESSION_INTERFACE, SessionObject,
    declare_session_class,
};

/// `Symfony\Component\HttpKernel\Tests\Fixtures\Controller\ExtendingSession`.
pub const EXTENDING_SESSION: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\ExtendingSession";

/// `new Session(new MockArraySessionStorage())`.
pub fn session() -> Session {
    Session::new(
        Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
        None,
        None,
        None,
    )
    .unwrap()
}

/// `new ExtendingSession(new MockArraySessionStorage())`.
#[derive(Debug)]
pub struct ExtendingSession(Session);

impl ExtendingSession {
    pub fn new() -> Self {
        declare_session_class(EXTENDING_SESSION);
        Self(session())
    }
}

impl SessionInterface for ExtendingSession {
    fn start(&self) -> Result<bool> {
        self.0.start()
    }

    fn get_id(&self) -> String {
        self.0.get_id()
    }

    fn set_id(&self, id: &str) -> Result<()> {
        self.0.set_id(id)
    }

    fn get_name(&self) -> String {
        self.0.get_name()
    }

    fn set_name(&self, name: &str) -> Result<()> {
        self.0.set_name(name)
    }

    fn invalidate(&self, lifetime: Option<i64>) -> Result<bool> {
        self.0.invalidate(lifetime)
    }

    fn migrate(&self, destroy: bool, lifetime: Option<i64>) -> Result<bool> {
        self.0.migrate(destroy, lifetime)
    }

    fn save(&self) -> Result<()> {
        self.0.save()
    }

    fn has(&self, name: &str) -> Result<bool> {
        self.0.has(name)
    }

    fn get(&self, name: &str, default: Value) -> Result<Value> {
        self.0.get(name, default)
    }

    fn set(&self, name: &str, value: Value) -> Result<()> {
        self.0.set(name, value)
    }

    fn all(&self) -> Result<PhpArray> {
        self.0.all()
    }

    fn replace(&self, attributes: &PhpArray) -> Result<()> {
        self.0.replace(attributes)
    }

    fn remove(&self, name: &str) -> Result<Value> {
        self.0.remove(name)
    }

    fn clear(&self) -> Result<()> {
        self.0.clear()
    }

    fn is_started(&self) -> bool {
        self.0.is_started()
    }

    fn register_bag(&self, bag: Arc<dyn SessionBagInterface>) -> Result<()> {
        self.0.register_bag(bag)
    }

    fn get_bag(&self, name: &str) -> Result<Arc<dyn SessionBagInterface>> {
        self.0.get_bag(name)
    }

    fn get_metadata_bag(&self) -> Arc<MetadataBag> {
        self.0.get_metadata_bag()
    }

    fn as_flash_bag_aware(&self) -> Option<&dyn FlashBagAwareSessionInterface> {
        self.0.as_flash_bag_aware()
    }

    fn as_session(&self) -> Option<&Session> {
        Some(&self.0)
    }

    fn session_usage_index(&self) -> Option<i64> {
        self.0.session_usage_index()
    }

    fn session_is_empty(&self) -> Option<bool> {
        self.0.session_is_empty()
    }

    fn php_classes(&self) -> Vec<&str> {
        vec![
            EXTENDING_SESSION,
            SESSION,
            FLASH_BAG_AWARE_SESSION_INTERFACE,
            SESSION_INTERFACE,
        ]
    }
}

/// `assertSame([$session], $resolved)`: the same session object.
pub fn is_same_session(resolved: &[Value], session: &Arc<dyn SessionInterface>) -> bool {
    matches!(resolved, [value] if SessionObject::session(value).is_some_and(|s| std::ptr::addr_eq(Arc::as_ptr(&s), Arc::as_ptr(session))))
}

//! Port of Symfony\Component\HttpFoundation\Session\SessionFactory.php: a
//! `Session` on a storage made for the main request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/SessionFactory.php

use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

use super::attribute::attribute_bag_interface::AttributeBagInterface;
use super::session_factory_interface::SessionFactoryInterface;
use super::session_interface::SessionInterface;
use super::storage::session_storage_factory_interface::SessionStorageFactoryInterface;
use super::{Session, UsageReporter};
use crate::exception::Result;
use crate::request::Request;
use crate::request_stack::{RequestHandle, RequestStack};

thread_local! {
    /// The main request, while its own `getSession()` makes the session.
    static ASKING: RefCell<Option<RequestHandle>> = const { RefCell::new(None) };
}

/// Runs what makes a session for `getSession()` of the main request, which
/// is borrowed meanwhile: the storage factory reads a copy of it, because
/// the request in the stack cannot be read before `getSession()` returns.
pub fn for_main_request<R>(request: &Request, make: impl FnOnce() -> R) -> R {
    struct Restore(Option<RequestHandle>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ASKING.set(self.0.take());
        }
    }
    let _restore = Restore(ASKING.replace(Some(RequestHandle::new(request.clone()))));
    make()
}

/// `$attributeBagFactory`: makes the attribute bag of each session.
pub type AttributeBagFactory =
    Arc<dyn Fn() -> Result<Arc<dyn AttributeBagInterface>> + Send + Sync>;

/// `new SessionFactory($requestStack, $storageFactory, $usageReporter,
/// $attributeBagFactory)`.
pub struct SessionFactory {
    request_stack: RequestStack,
    storage_factory: Arc<dyn SessionStorageFactoryInterface>,
    usage_reporter: Option<UsageReporter>,
    attribute_bag_factory: Option<AttributeBagFactory>,
}

impl fmt::Debug for SessionFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionFactory")
            .field("storage_factory", &self.storage_factory)
            .finish_non_exhaustive()
    }
}

impl SessionFactory {
    pub fn new(
        request_stack: RequestStack,
        storage_factory: Arc<dyn SessionStorageFactoryInterface>,
        usage_reporter: Option<UsageReporter>,
        attribute_bag_factory: Option<AttributeBagFactory>,
    ) -> Self {
        Self {
            request_stack,
            storage_factory,
            usage_reporter,
            attribute_bag_factory,
        }
    }
}

impl SessionFactoryInterface for SessionFactory {
    fn create_session(&self) -> Result<Arc<dyn SessionInterface>> {
        let request = ASKING
            .with_borrow(Clone::clone)
            .or_else(|| self.request_stack.get_main_request());
        let storage = self.storage_factory.create_storage(request.as_ref())?;
        Ok(Arc::new(Session::new(
            storage,
            self.attribute_bag_factory
                .as_ref()
                .map(|make| make())
                .transpose()?,
            None,
            self.usage_reporter.clone(),
        )?))
    }
}

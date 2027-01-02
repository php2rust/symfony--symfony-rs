//! Port of Symfony\Component\HttpFoundation\Session\Storage\PhpBridgeSessionStorageFactory.php:
//! a `PhpBridgeSessionStorage` per request, with `cookie_secure` on for a
//! secure request when the factory is `secure`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/PhpBridgeSessionStorageFactory.php

use std::sync::Arc;

use super::metadata_bag::MetadataBag;
use super::native_session_storage::SaveHandler;
use super::native_session_storage_factory::DefaultCookieSecure;
use super::php_bridge_session_storage;
use super::session_storage_factory_interface::SessionStorageFactoryInterface;
use super::session_storage_interface::SessionStorageInterface;
use crate::exception::Result;
use crate::request_stack::RequestHandle;

/// `new PhpBridgeSessionStorageFactory($handler, $metaBag, $secure)`.
#[derive(Debug, Default)]
pub struct PhpBridgeSessionStorageFactory {
    handler: Option<SaveHandler>,
    meta_bag: Option<Arc<MetadataBag>>,
    secure: bool,
    default_cookie_secure: DefaultCookieSecure,
}

impl PhpBridgeSessionStorageFactory {
    pub fn new(
        handler: Option<SaveHandler>,
        meta_bag: Option<Arc<MetadataBag>>,
        secure: bool,
    ) -> Self {
        Self {
            handler,
            meta_bag,
            secure,
            default_cookie_secure: DefaultCookieSecure::default(),
        }
    }
}

impl SessionStorageFactoryInterface for PhpBridgeSessionStorageFactory {
    fn create_storage(
        &self,
        request: Option<&RequestHandle>,
    ) -> Result<Arc<dyn SessionStorageInterface>> {
        let storage = php_bridge_session_storage::new(self.handler.clone(), self.meta_bag.clone())?;
        if self.secure
            && let Some(request) = request
        {
            storage.set_options(&self.default_cookie_secure.options(request)?);
        }
        Ok(Arc::new(storage))
    }
}

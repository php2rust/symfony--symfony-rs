//! Port of Symfony\Component\HttpFoundation\Session\Storage\NativeSessionStorageFactory.php:
//! a `NativeSessionStorage` per request, with `cookie_secure` on for a
//! secure request when the factory is `secure`, and back at its first
//! value for another request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/NativeSessionStorageFactory.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use super::metadata_bag::MetadataBag;
use super::native_session_storage::{NativeSessionStorage, SaveHandler};
use super::session_storage_factory_interface::SessionStorageFactoryInterface;
use super::session_storage_interface::SessionStorageInterface;
use crate::exception::Result;
use crate::php_session::ini_get;
use crate::request_stack::RequestHandle;

/// `new NativeSessionStorageFactory($options, $handler, $metaBag, $secure)`.
#[derive(Debug, Default)]
pub struct NativeSessionStorageFactory {
    options: PhpArray,
    handler: Option<SaveHandler>,
    meta_bag: Option<Arc<MetadataBag>>,
    secure: bool,
    default_cookie_secure: DefaultCookieSecure,
}

impl NativeSessionStorageFactory {
    pub fn new(
        options: PhpArray,
        handler: Option<SaveHandler>,
        meta_bag: Option<Arc<MetadataBag>>,
        secure: bool,
    ) -> Self {
        Self {
            options,
            handler,
            meta_bag,
            secure,
            default_cookie_secure: DefaultCookieSecure::default(),
        }
    }
}

/// The value `session.cookie_secure` had before the factory changed it
/// (`$this->defaultCookieSecure`).
#[derive(Debug, Default)]
pub(crate) struct DefaultCookieSecure(OnceLock<Value>);

impl DefaultCookieSecure {
    /// `['cookie_secure' => $request->isSecure() ?:
    /// $this->defaultCookieSecure]`. Long-running processes keep ini
    /// settings between requests: a request that is not secure gets the
    /// value the setting had before the factory changed it.
    pub(crate) fn options(&self, request: &RequestHandle) -> Result<PhpArray> {
        let default = self
            .0
            .get_or_init(|| ini_get("cookie_secure").map_or(Value::Bool(false), Value::String));
        let secure = request.with_mut(crate::request::Request::is_secure)?;
        let value = if secure {
            Value::Bool(true)
        } else {
            default.clone()
        };
        Ok(php_array!["cookie_secure" => value])
    }
}

impl SessionStorageFactoryInterface for NativeSessionStorageFactory {
    fn create_storage(
        &self,
        request: Option<&RequestHandle>,
    ) -> Result<Arc<dyn SessionStorageInterface>> {
        let storage =
            NativeSessionStorage::new(&self.options, self.handler.clone(), self.meta_bag.clone())?;
        if self.secure
            && let Some(request) = request
        {
            storage.set_options(&self.default_cookie_secure.options(request)?);
        }
        Ok(Arc::new(storage))
    }
}

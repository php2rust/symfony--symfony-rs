//! Port of Symfony\Component\Form\Flow\DataStorage\SessionDataStorage.php.
//!
//! Upstream wraps an object in a var-exporter `DeepCloner` before it puts
//! it in the session, and clones it again on `load()`. Here the session
//! holds a deep copy of the data (`DeepCloner::clone()` of it), and
//! `load()` gives a deep copy of what the session holds: the data in the
//! session and the data of the caller never share an object, as upstream.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/DataStorage/SessionDataStorage.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_http_foundation::request_stack::RequestStack;

use super::data_storage::DataStorageInterface;
use crate::exception::Error;

/// `SessionDataStorage::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\DataStorage\\SessionDataStorage";

/// `SessionDataStorage`: keeps the data of a flow in the session.
#[derive(Debug)]
pub struct SessionDataStorage {
    key: String,
    request_stack: RequestStack,
}

impl SessionDataStorage {
    /// `new SessionDataStorage($key, $requestStack)`.
    pub fn new(key: &str, request_stack: RequestStack) -> Self {
        Self {
            key: key.to_owned(),
            request_stack,
        }
    }

    /// `$this->requestStack->getSession()`.
    fn session(
        &self,
    ) -> Result<
        std::sync::Arc<dyn symfony_http_foundation::session::session_interface::SessionInterface>,
        Error,
    > {
        self.request_stack.get_session().map_err(|e| http_error(&e))
    }
}

/// A `symfony/http-foundation` exception as a form error.
fn http_error(error: &symfony_http_foundation::exception::Error) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
        error.code(),
    ))
}

/// `DeepCloner::deepClone($value)`.
fn deep_clone(value: &Value) -> Value {
    php2rs_compatibility_tools::value::deep_clone::deep_clone(value)
        .unwrap_or_else(|_| value.clone())
}

impl DataStorageInterface for SessionDataStorage {
    fn save(&self, data: &Value) -> Result<(), Error> {
        self.session()?
            .set(&self.key, deep_clone(data))
            .map_err(|e| http_error(&e))
    }

    fn load(&self, default: Value) -> Result<Value, Error> {
        let data = self
            .session()?
            .get(&self.key, Value::Null)
            .map_err(|e| http_error(&e))?;
        if matches!(data, Value::Null) {
            return Ok(default);
        }

        Ok(deep_clone(&data))
    }

    fn clear(&self) -> Result<(), Error> {
        self.session()?
            .remove(&self.key)
            .map(|_| ())
            .map_err(|e| http_error(&e))
    }

    fn classes(&self) -> &'static [&'static str] {
        &[CLASS]
    }
}

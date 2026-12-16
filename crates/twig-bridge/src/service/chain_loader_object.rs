//! A `Twig\Loader\ChainLoader` service: the loaders it chains, for the
//! commands that read them (`debug:twig` looks for its filesystem
//! loaders). An environment does not render with it: the
//! [`super::EnvironmentObject`] of this port builds its loader from a
//! [`super::FilesystemLoaderObject`].
//!
//! Upstream: none

use std::sync::{Mutex, PoisonError};

use php_value::{PhpArray, PhpObject, Thrown, Value};

/// `ChainLoader::class`.
pub const CLASS: &str = "Twig\\Loader\\ChainLoader";

/// A `ChainLoader` service.
#[derive(Debug)]
pub struct ChainLoaderObject {
    loaders: Mutex<Vec<Value>>,
}

impl ChainLoaderObject {
    /// `new ChainLoader($loaders)`.
    #[must_use]
    pub const fn new(loaders: Vec<Value>) -> Self {
        Self {
            loaders: Mutex::new(loaders),
        }
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<std::sync::Arc<Self>> {
        super::downcast(value)
    }

    /// `getLoaders()`.
    #[must_use]
    pub fn loaders(&self) -> Vec<Value> {
        self.loaders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `addLoader($loader)`.
    pub fn add_loader(&self, loader: Value) {
        self.loaders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(loader);
    }
}

impl PhpObject for ChainLoaderObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case("Twig\\Loader\\LoaderInterface")
    }

    fn methods(&self) -> Vec<String> {
        ["getLoaders", "addLoader"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getloaders" => Some(Ok(Value::Array(PhpArray::list(self.loaders())))),
            "addloader" => {
                self.add_loader(arguments.first().cloned().unwrap_or(Value::Null));
                Some(Ok(Value::Null))
            }
            _ => None,
        }
    }
}

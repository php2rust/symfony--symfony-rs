//! A `Twig\Loader\ChainLoader` service: the loaders it chains. An
//! environment renders with it as a [`twig::loader::ChainLoader`]
//! ([`super::loader_of`]).
//!
//! Upstream: none

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::loader;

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
        ["getLoaders", "addLoader"]
            .iter()
            .chain(&loader::METHODS)
            .map(|&name| name.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getloaders" => Some(Ok(Value::Array(PhpArray::list(self.loaders())))),
            "addloader" => {
                self.add_loader(arguments.first().cloned().unwrap_or(Value::Null));
                Some(Ok(Value::Null))
            }
            _ => {
                let chain = loader::chain(&self.loaders())
                    .and_then(|chain| loader::call(chain.as_ref(), name, arguments).transpose());
                Some(chain.transpose()?.map_err(|error| super::thrown(&error)))
            }
        }
    }
}

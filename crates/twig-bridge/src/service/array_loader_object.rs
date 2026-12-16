//! A `Twig\Loader\ArrayLoader` service: templates given by name, compiled
//! ahead of time (a `build.rs` compiles the array's templates; the
//! service takes the compiled set). The [`super::EnvironmentObject`]
//! renders with it on each thread as a [`CompiledArrayLoader`].
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};
use twig::loader::{CompiledArrayLoader, CompiledEntry};

/// `ArrayLoader::class`.
pub const CLASS: &str = "Twig\\Loader\\ArrayLoader";

/// An `ArrayLoader` service.
#[derive(Clone, Copy)]
pub struct ArrayLoaderObject {
    templates: &'static [CompiledEntry],
}

impl fmt::Debug for ArrayLoaderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(
                self.templates
                    .iter()
                    .map(|(name, ..)| String::from_utf8_lossy(name)),
            )
            .finish()
    }
}

impl ArrayLoaderObject {
    /// `new ArrayLoader($templates)`, with the templates compiled.
    #[must_use]
    pub const fn new(templates: &'static [CompiledEntry]) -> Self {
        Self { templates }
    }

    /// The service as a value.
    #[must_use]
    pub fn value(templates: &'static [CompiledEntry]) -> Value {
        Value::Object(Arc::new(Self::new(templates)))
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    /// The loader of an environment.
    #[must_use]
    pub const fn template_loader(&self) -> CompiledArrayLoader {
        CompiledArrayLoader {
            templates: self.templates,
        }
    }
}

impl PhpObject for ArrayLoaderObject {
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
}

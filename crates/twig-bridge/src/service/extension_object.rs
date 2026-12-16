//! A Twig extension as a container service.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment takes its extensions as Rc; the service is shared (Arc)"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};
use twig::extension::Extension;

/// What makes an extension on the thread that builds an environment.
type Make = dyn Fn() -> Result<Rc<dyn Extension>, twig::Error> + Send + Sync;

/// A Twig extension service (a `twig.extension` service of PHP): its
/// class, and how to make the extension. Each environment that a thread
/// builds gets its own extension, made from the same services.
pub struct ExtensionObject {
    class: String,
    /// The name the environment registers it under, when not its class
    /// (an `AttributeExtension` is registered under the class it reads).
    name: Option<String>,
    make: Box<Make>,
}

impl fmt::Debug for ExtensionObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtensionObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ExtensionObject {
    /// The service of class `class`, whose extensions `make` makes.
    pub fn new(
        class: impl Into<String>,
        make: impl Fn() -> Result<Rc<dyn Extension>, twig::Error> + Send + Sync + 'static,
    ) -> Self {
        Self {
            class: class.into(),
            name: None,
            make: Box::new(make),
        }
    }

    /// [`Self::value`] of an extension the environment registers under
    /// `name` rather than its class.
    pub fn named(
        class: impl Into<String>,
        name: impl Into<String>,
        make: impl Fn() -> Result<Rc<dyn Extension>, twig::Error> + Send + Sync + 'static,
    ) -> Value {
        let mut extension = Self::new(class, make);
        extension.name = Some(name.into());
        Value::Object(Arc::new(extension))
    }

    /// The name the environment registers the extension under
    /// (`ExtensionSet::getExtension()`'s key): its class, or the class an
    /// `AttributeExtension` reads.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.class)
    }

    /// The service as a value.
    pub fn value(
        class: impl Into<String>,
        make: impl Fn() -> Result<Rc<dyn Extension>, twig::Error> + Send + Sync + 'static,
    ) -> Value {
        Value::Object(Arc::new(Self::new(class, make)))
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    /// A new extension.
    ///
    /// # Errors
    ///
    /// What making it throws.
    pub fn extension(&self) -> Result<Rc<dyn Extension>, twig::Error> {
        (self.make)()
    }
}

impl PhpObject for ExtensionObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case("Twig\\Extension\\ExtensionInterface")
    }
}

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

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use twig::Environment;
use twig::extension::Extension;

use super::php_extension::{PhpExtension, is_extension};

/// What makes an extension on the thread that builds an environment.
type Make = dyn Fn() -> Result<Rc<dyn Extension>, twig::Error> + Send + Sync;

/// What `reset()` runs.
type Reset = dyn Fn() + Send + Sync;

/// A Twig extension service (a `twig.extension` service of PHP): its
/// class, and how to make the extension. Each environment that a thread
/// builds gets its own extension, made from the same services.
pub struct ExtensionObject {
    class: String,
    /// The name the environment registers it under, when not its class
    /// (an `AttributeExtension` is registered under the class it reads).
    name: Option<String>,
    make: Box<Make>,
    reset: Option<Box<Reset>>,
    configure: Option<fn(&Environment)>,
    /// The lazy object that stands for the service until it is used.
    lazy: Option<Lazy>,
    /// The object of an application's own extension class.
    object: Option<Value>,
}

/// A lazy object and what creates the service behind it.
struct Lazy {
    object: Value,
    initialize: fn(&Value) -> Result<Value, Thrown>,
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
            reset: None,
            configure: None,
            lazy: None,
            object: None,
        }
    }

    /// The extension a lazy object stands for: `initialize` creates the
    /// service when an environment needs the extension.
    pub(super) fn lazy(object: Value, initialize: fn(&Value) -> Result<Value, Thrown>) -> Self {
        let class = match &object {
            Value::Object(object) => object.class().to_owned(),
            other => other.debug_type(),
        };
        let mut extension = Self::new(class, || {
            Err(twig::Error::logic("A lazy extension makes nothing itself."))
        });
        extension.lazy = Some(Lazy { object, initialize });
        extension
    }

    /// The extension that `value` is, when its class is an application's
    /// own: each environment asks the object for its functions, filters,
    /// tests and globals.
    #[must_use]
    pub fn of_php_object(value: &Value) -> Option<Self> {
        if !is_extension(value) {
            return None;
        }
        let object = value.clone();
        let mut extension = Self::new(value.debug_type(), move || {
            Ok(Rc::new(PhpExtension::new(&object)?) as Rc<dyn Extension>)
        });
        extension.object = Some(value.clone());
        Some(extension)
    }

    /// The service itself: the one that a lazy object creates, now.
    ///
    /// # Errors
    ///
    /// What creating the service throws, and a `LogicException` when it is
    /// no extension of the container.
    pub(super) fn real(self: &Arc<Self>) -> Result<Arc<Self>, twig::Error> {
        let Some(lazy) = &self.lazy else {
            return Ok(Arc::clone(self));
        };
        let service = (lazy.initialize)(&lazy.object)
            .map_err(|e| twig::Error::exception(e.class, e.message.as_bytes().to_vec()))?;
        let own = || Self::of_php_object(&service).map(Arc::new);
        Self::of(&service).or_else(own).ok_or_else(|| {
            twig::Error::logic(format!(
                "The lazy extension \"{}\" has no Rust counterpart.",
                self.class
            ))
        })
    }

    /// The object that PHP code sees: the service, or its lazy object.
    pub(super) fn object(self: &Arc<Self>) -> Value {
        let object = self.lazy.as_ref().map(|lazy| &lazy.object);
        object
            .or(self.object.as_ref())
            .cloned()
            .unwrap_or_else(|| Value::Object(Arc::<Self>::clone(self)))
    }

    /// The service with the PHP method `reset()`, which `reset` runs.
    #[must_use]
    pub fn with_reset(mut self, reset: impl Fn() + Send + Sync + 'static) -> Self {
        self.reset = Some(Box::new(reset));
        self
    }

    /// The service with what its templates need of each environment it is
    /// added to: the PHP constants they read (`constant()`).
    #[must_use]
    pub fn with_configuration(mut self, configure: fn(&Environment)) -> Self {
        self.configure = Some(configure);
        self
    }

    /// Gives `environment` what [`Self::with_configuration`] set.
    pub(super) fn configure(&self, environment: &Environment) {
        if let Some(configure) = self.configure {
            configure(environment);
        }
    }

    /// The service as a value.
    #[must_use]
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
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
        extension.into_value()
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
        Self::new(class, make).into_value()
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

    fn methods(&self) -> Vec<String> {
        self.reset.iter().map(|_| "reset".to_owned()).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let reset = self.reset.as_ref()?;
        name.eq_ignore_ascii_case("reset").then(|| {
            reset();
            Ok(Value::Null)
        })
    }
}

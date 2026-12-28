//! Twig runtimes and runtime loaders as container services, and Twig's
//! `ContainerRuntimeLoader` over them.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its runtimes and runtime loaders (Rc); the services are shared (Arc)"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use twig::Environment;
use twig::extension::Extension;
use twig::runtime_loader::{Runtime, RuntimeLoaderInterface};

use super::ExtensionObject;

/// What makes a runtime.
type MakeRuntime = dyn Fn() -> Result<Runtime, twig::Error> + Send + Sync;

/// What makes a runtime loader.
type MakeLoader = dyn Fn() -> Rc<dyn RuntimeLoaderInterface> + Send + Sync;

/// `Twig\RuntimeLoader\ContainerRuntimeLoader`.
pub const CONTAINER_RUNTIME_LOADER: &str = "Twig\\RuntimeLoader\\ContainerRuntimeLoader";

/// A Twig runtime service (a `twig.runtime` service of PHP): its class,
/// and how to make the runtime of an environment that a thread builds.
pub struct RuntimeObject {
    class: String,
    make: Box<MakeRuntime>,
    /// The PHP object whose methods the service has, for the services
    /// that call the runtime outside templates.
    object: Option<Object>,
}

impl fmt::Debug for RuntimeObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl RuntimeObject {
    /// The service of class `class`, whose runtimes `make` makes.
    pub fn value(
        class: impl Into<String>,
        make: impl Fn() -> Result<Runtime, twig::Error> + Send + Sync + 'static,
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            make: Box::new(make),
            object: None,
        }))
    }

    /// [`Self::value`], with the methods of `object`: the service is
    /// also the PHP object other services call (a runtime that
    /// `ComponentRuntime` renders components with, for one).
    pub fn with_object(
        class: impl Into<String>,
        make: impl Fn() -> Result<Runtime, twig::Error> + Send + Sync + 'static,
        object: Object,
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            make: Box::new(make),
            object: Some(object),
        }))
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    /// A new runtime.
    ///
    /// # Errors
    ///
    /// What making it throws.
    pub fn runtime(&self) -> Result<Runtime, twig::Error> {
        (self.make)()
    }
}

impl PhpObject for RuntimeObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.object.as_ref().map_or_else(
            || {
                class
                    .trim_start_matches('\\')
                    .eq_ignore_ascii_case(&self.class)
            },
            |object| object.instance_of(class),
        )
    }

    fn methods(&self) -> Vec<String> {
        self.object
            .as_ref()
            .map_or_else(Vec::new, |object| object.methods())
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.object.as_ref()?.call_method(name, arguments)
    }
}

/// A runtime loader service (`addRuntimeLoader()`).
pub struct RuntimeLoaderObject {
    class: String,
    make: Box<MakeLoader>,
}

impl fmt::Debug for RuntimeLoaderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeLoaderObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl RuntimeLoaderObject {
    /// The service of class `class`, whose loaders `make` makes.
    pub fn value(
        class: impl Into<String>,
        make: impl Fn() -> Rc<dyn RuntimeLoaderInterface> + Send + Sync + 'static,
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            make: Box::new(make),
        }))
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    /// A new loader.
    #[must_use]
    pub fn loader(&self) -> Rc<dyn RuntimeLoaderInterface> {
        (self.make)()
    }
}

impl PhpObject for RuntimeLoaderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case("Twig\\RuntimeLoader\\RuntimeLoaderInterface")
    }
}

/// `ContainerRuntimeLoader`: the runtimes of a PSR-11 container (a
/// service locator). A [`RuntimeObject`] service gives its Rust runtime;
/// another service is itself the runtime, a PHP value, as in PHP
/// (`getRuntime()` returns it).
#[derive(Debug)]
pub struct ContainerRuntimeLoader {
    container: Value,
}

impl ContainerRuntimeLoader {
    /// `new ContainerRuntimeLoader($container)`.
    #[must_use]
    pub const fn new(container: Value) -> Self {
        Self { container }
    }

    /// The `ContainerRuntimeLoader` service over `container`.
    #[must_use]
    pub fn value(container: Value) -> Value {
        RuntimeLoaderObject::value(CONTAINER_RUNTIME_LOADER, move || {
            Rc::new(Self::new(container.clone()))
        })
    }

    fn call(&self, method: &str, class: &str) -> Result<Value, twig::Error> {
        let Value::Object(container) = &self.container else {
            return Err(twig::Error::logic(
                "The runtime container is not an object.",
            ));
        };
        container
            .call_method(method, &[Value::from(class)])
            .unwrap_or_else(|| {
                Err(php2rs_compatibility_tools::value::Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::{method}()", container.class()),
                    0,
                ))
            })
            .map_err(twig::Error::from)
    }
}

impl RuntimeLoaderInterface for ContainerRuntimeLoader {
    fn load(&self, class: &str) -> Result<Option<Runtime>, twig::Error> {
        if !self.call("has", class)?.is_truthy() {
            return Ok(None);
        }
        let service = self.call("get", class)?;
        if let Some(runtime) = RuntimeObject::of(&service) {
            return runtime.runtime().map(Some);
        }
        let runtime: Runtime = match ExtensionObject::of(&service) {
            Some(extension) => Rc::new(ExtensionRuntime {
                extension: extension.real()?.extension()?,
                service,
            }),
            None => Rc::new(service),
        };
        Ok(Some(runtime))
    }
}

/// The runtime that an extension service is, when the environment has it
/// by the attributes of its class (`LazyExtensionPass`): the service, and
/// the extension that it made for the environment.
pub(super) struct ExtensionRuntime {
    service: Value,
    extension: Rc<dyn Extension>,
}

/// The PHP object that a runtime is, if it is one.
pub(super) fn runtime_value(runtime: &Runtime) -> Option<Value> {
    runtime.downcast_ref::<Value>().cloned().or_else(|| {
        runtime
            .downcast_ref::<ExtensionRuntime>()
            .map(|runtime| runtime.service.clone())
    })
}

/// `$env->getExtension($class)` as its Rust type: an extension that
/// `LazyExtensionPass` made lazy is registered by its attributes, and its
/// object is a runtime that is created here.
///
/// # Errors
///
/// What creating the object throws, and a `LogicException` when the
/// environment's object is not this port's.
pub fn extension_of<T: 'static>(
    environment: &Environment,
    class: &str,
) -> Result<Rc<T>, twig::Error> {
    let object = environment.extension_object(class)?;
    let object = match object.downcast::<ExtensionRuntime>() {
        Ok(runtime) => Rc::clone(&runtime.extension) as Runtime,
        Err(object) => object,
    };
    object
        .downcast::<T>()
        .map_err(|_| twig::Error::logic(format!("The \"{class}\" extension is not this port's.")))
}

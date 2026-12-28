//! The asset mapper services as PHP objects: the values of a container
//! that `FrameworkBundle`'s constructors make and other services take.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `ImportMapRenderer::class`.
pub const IMPORT_MAP_RENDERER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapRenderer";

type Reset = Arc<dyn Fn() + Send + Sync>;

/// An asset mapper service of the class `class`: the Rust object that the
/// services which take it use.
pub struct ServiceObject<T: ?Sized> {
    class: String,
    interface: Option<&'static str>,
    service: Arc<T>,
    reset: Option<Reset>,
}

impl<T: ?Sized> fmt::Debug for ServiceObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<T: ?Sized + Send + Sync + 'static> ServiceObject<T> {
    /// `service` as a PHP value of `class`, which implements `interface`.
    pub fn value(
        class: impl Into<String>,
        interface: Option<&'static str>,
        service: Arc<T>,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            interface,
            service,
            reset: None,
        })
    }

    /// `service` as [`ServiceObject::value`] gives it, with a `reset()`
    /// method.
    pub fn resettable(
        class: impl Into<String>,
        interface: Option<&'static str>,
        service: Arc<T>,
        reset: impl Fn() + Send + Sync + 'static,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            interface,
            service,
            reset: Some(Arc::new(reset)),
        })
    }

    /// The service a PHP value holds, if it is one of this type.
    pub fn of(value: &Value) -> Option<Arc<T>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.service))
    }
}

impl<T: ?Sized + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || self
                .interface
                .is_some_and(|interface| class.eq_ignore_ascii_case(interface))
    }

    fn methods(&self) -> Vec<String> {
        self.reset.iter().map(|_| "reset".to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let reset = self.reset.as_ref()?;
        name.eq_ignore_ascii_case("reset").then(|| {
            reset();
            Ok(Value::Null)
        })
    }
}

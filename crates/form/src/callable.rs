//! A PHP `callable` that the form component stores and calls: a closure
//! object. It is a PHP value, so options arrays can hold it, and `===`
//! on two of them is object identity.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};

use crate::exception::Error;

/// The function behind a [`Callable`] made in Rust.
type CallableFn = dyn Fn(&[Value]) -> Result<Value, Error> + Send + Sync;

/// A `\Closure` whose body is Rust code that can throw, and the object
/// it is bound to (`$this`), if any.
struct FormClosure(Arc<CallableFn>, Option<Value>);

impl std::fmt::Debug for FormClosure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Closure")
    }
}

impl PhpObject for FormClosure {
    fn class(&self) -> &'static str {
        Closure::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The object and the method name of an `[$object, 'method']` array.
fn object_method(value: &Value) -> Option<(&Object, String)> {
    let pair = value.as_array().filter(|pair| pair.len() == 2)?;
    let object = pair.get(&Key::Int(0))?.as_object()?;
    match pair.get(&Key::Int(1))? {
        Value::String(method) => Some((object, method.to_string_lossy().into_owned())),
        _ => None,
    }
}

/// A PHP callable: a closure object, or an object and its method. Clones
/// are the same object.
#[derive(Clone, Debug)]
pub struct Callable(Value);

impl Callable {
    /// A closure that runs `f`.
    pub fn new(f: impl Fn(&[Value]) -> Result<Value, Error> + Send + Sync + 'static) -> Self {
        Self(Value::new_object(FormClosure(Arc::new(f), None)))
    }

    /// A closure bound to `this` that runs `f`, as `$this->method(...)`
    /// makes one: `ReflectionFunction::getClosureThis()` gives `this`.
    pub fn bound(
        this: Value,
        f: impl Fn(&[Value]) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        Self(Value::new_object(FormClosure(Arc::new(f), Some(this))))
    }

    /// `(new \ReflectionFunction($callable))->getClosureThis()`: the object
    /// a closure made with [`Callable::bound`] is bound to.
    pub fn closure_this(&self) -> Option<Value> {
        self.0.as_object()?.downcast_ref::<FormClosure>()?.1.clone()
    }

    /// The callable a value holds: a closure, an object with
    /// `__invoke()`, or an `[$object, 'method']` array. `None` for anything
    /// else (`is_callable()` is false; function names and
    /// `[class name, 'method']` arrays are not supported).
    pub fn from_value(value: &Value) -> Option<Self> {
        if let Some((object, method)) = object_method(value) {
            return object
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case(&method))
                .then(|| Self(value.clone()));
        }
        let object = value.as_object()?;
        let callable = object.downcast_ref::<FormClosure>().is_some()
            || object.downcast_ref::<Closure>().is_some()
            || object
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case("__invoke"));
        callable.then(|| Self(value.clone()))
    }

    /// The closure as a value.
    pub fn to_value(&self) -> Value {
        self.0.clone()
    }

    /// `$callable(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the callable throws.
    pub fn call(&self, arguments: &[Value]) -> Result<Value, Error> {
        if let Some((object, method)) = object_method(&self.0) {
            return match object.call_method(&method, arguments) {
                Some(result) => result.map_err(Error::php),
                None => Ok(Value::Null),
            };
        }
        let Some(object) = self.0.as_object() else {
            return Ok(Value::Null);
        };
        if let Some(closure) = object.downcast_ref::<FormClosure>() {
            return (closure.0)(arguments);
        }
        if let Some(closure) = object.downcast_ref::<Closure>() {
            return closure.call(arguments).map_err(Error::php);
        }
        match object.call_method("__invoke", arguments) {
            Some(result) => result.map_err(Error::php),
            None => Ok(Value::Null),
        }
    }

    /// Whether both are the same callable (`===`).
    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.0.identical(&other.0)
    }
}

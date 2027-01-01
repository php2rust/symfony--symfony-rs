//! The `\Closure` a compiled container gives for a service closure
//! (`fn () => $container->services['foo'] ?? $container->getFooService()`,
//! `PhpDumper`'s `ServiceClosureArgument`): a Rust function of PHP values
//! whose exceptions are kept, as errors, for the caller.
//!
//! A ported class that receives a service closure downcasts the value to
//! [`Closure`] and calls [`Closure::invoke`].
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use crate::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata};
use crate::exception::{Result, to_thrown};
use crate::object::downcast;

/// The method that runs a closure.
const INVOKE: &str = "__invoke";

type Function = dyn Fn(&[Value]) -> Result<Value> + Send + Sync;

/// A PHP `\Closure` that may throw. Copies of its value are the same
/// closure.
#[derive(Clone)]
pub struct Closure {
    function: Arc<Function>,
    /// The callable `Closure::fromCallable()` made it of.
    callable: Option<Value>,
    /// Its declared parameters, when they are known.
    parameters: Option<Arc<Vec<ParameterMetadata>>>,
}

impl fmt::Debug for Closure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Closure")
    }
}

impl Closure {
    /// `\Closure::class`.
    pub const CLASS: &'static str = "Closure";

    pub fn new(f: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static) -> Self {
        Self {
            function: Arc::new(f),
            callable: None,
            parameters: None,
        }
    }

    /// `Closure::fromCallable($callable)`, running `f`.
    pub fn from_callable(
        callable: Value,
        f: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        Self {
            function: Arc::new(f),
            callable: Some(callable),
            parameters: None,
        }
    }

    /// The callable `Closure::fromCallable()` made the closure of (an
    /// invokable object, `[$object, 'method']`), if it is known.
    pub fn callable(&self) -> Option<&Value> {
        self.callable.as_ref()
    }

    /// The same closure, declaring `parameters`.
    #[must_use]
    pub fn with_parameters(mut self, parameters: Vec<ParameterMetadata>) -> Self {
        self.parameters = Some(Arc::new(parameters));
        self
    }

    /// `(new \ReflectionFunction($closure))->getParameters()`, when they
    /// are known.
    pub fn parameters(&self) -> Option<&[ParameterMetadata]> {
        self.parameters.as_deref().map(Vec::as_slice)
    }

    /// The closure as a value.
    pub fn object(f: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static) -> Value {
        Value::new_object(Self::new(f))
    }

    /// `$closure(...$arguments)`.
    pub fn invoke(&self, arguments: &[Value]) -> Result<Value> {
        (self.function)(arguments)
    }

    /// The closure a value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<&Self> {
        downcast::<Self>(value)
    }
}

impl PhpObject for Closure {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![INVOKE.to_owned()]
    }

    /// `$closure->__invoke(...$arguments)`.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        name.eq_ignore_ascii_case(INVOKE)
            .then(|| self.invoke(arguments).map_err(to_thrown))
    }
}

/// Declares the internal class `Closure` (when the registry lacks it) and
/// its static method `fromCallable(callable $callback): Closure`, which
/// reflection finds on PHP's `Closure` (a container's
/// `Closure::fromCallable()` factory, which `CheckTypeDeclarationsPass`
/// checks). The class's other metadata is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry.class(Closure::CLASS).map_or_else(
        || {
            let mut class = ClassMetadata::class(Closure::CLASS);
            class.is_internal = true;
            class
        },
        |c| (*c).clone(),
    );
    if class.declared_method("fromCallable").is_some() {
        return;
    }
    registry.add_class(
        class.with_method(
            MethodMetadata::public("fromCallable")
                .with_static(true)
                .with_parameters(vec![ParameterMetadata::new("callback", Some("callable"))])
                .with_return_type(Closure::CLASS),
        ),
    );
}

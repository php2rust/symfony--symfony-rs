//! Port of Symfony\Component\Runtime\RuntimeInterface.php,
//! RunnerInterface.php and ResolverInterface.php, with the values a
//! runtime passes around: the application callable and its parameters
//! (what `\ReflectionFunction` gives of a PHP closure), the arguments it
//! resolves, and the application objects it runs.
//!
//! PHP's `callable` and `?object` are typed here: an [`AppCallable`]
//! carries its parameters and the file and line of its definition; an
//! [`Application`] is one of the kinds of object a runtime knows how to
//! run.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime RuntimeInterface.php RunnerInterface.php ResolverInterface.php

use std::any::Any;
use std::fmt;
use std::panic::Location;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Thrown, Value};
use symfony_console::input::input::Input;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;

use crate::http_kernel_runner::RunnableKernel;

/// What a runtime throws.
pub type Throwable = symfony_http_kernel::exception::Throwable;

/// `throw new $class($message)`.
pub fn throwable(class: &str, message: impl Into<Vec<u8>>) -> Throwable {
    Arc::new(Thrown::new(class, message.into(), 0))
}

/// `$e instanceof $class` for a throwable a runtime threw.
pub fn is_thrown(throwable: &Throwable, class: &str) -> bool {
    throwable
        .downcast_ref::<Thrown>()
        .is_some_and(|thrown| thrown.class.eq_ignore_ascii_case(class))
}

/// `RunnerInterface`: runs an application and returns its exit status.
pub trait RunnerInterface: Any {
    /// `run()`.
    fn run(&mut self) -> Result<i64, Throwable>;
}

/// `ResolverInterface`: the callable and its arguments.
pub trait ResolverInterface {
    /// `resolve()`: `[$callable, $arguments]`.
    fn resolve(&self) -> Result<(AppCallable, Vec<Argument>), Throwable>;
}

/// `RuntimeInterface`. `get_resolver()` takes the runtime by `Arc`: the
/// resolver computes the arguments later, with the runtime.
pub trait RuntimeInterface {
    /// `getResolver($callable)`: `$reflector` is the callable's own
    /// parameters.
    fn get_resolver(self: Arc<Self>, callable: AppCallable) -> Box<dyn ResolverInterface>;

    /// `getRunner($application)`.
    fn get_runner(
        &self,
        application: Option<Application>,
    ) -> Result<Box<dyn RunnerInterface>, Throwable>;
}

/// A parameter of the application callable, as `\ReflectionParameter`
/// gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    /// `$parameter->name`.
    pub name: String,
    /// The name of its `\ReflectionNamedType`, or `None` when untyped.
    pub r#type: Option<String>,
    /// `$parameter->isOptional()`.
    pub optional: bool,
}

impl Parameter {
    /// A required parameter of the type `class`.
    pub fn typed(name: &str, class: &str) -> Self {
        Self {
            name: name.to_owned(),
            r#type: Some(class.to_owned()),
            optional: false,
        }
    }

    /// A required untyped parameter.
    pub fn untyped(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            r#type: None,
            optional: false,
        }
    }

    /// The parameter with a default value.
    #[must_use]
    pub const fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
}

/// What the application callable returns.
pub enum Returned {
    /// An object a runner knows how to run.
    Application(Application),
    /// Any other value (`null` included).
    Value(Value),
}

impl fmt::Debug for Returned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Application(application) => {
                f.debug_tuple("Application").field(application).finish()
            }
            Self::Value(value) => f.debug_tuple("Value").field(value).finish(),
        }
    }
}

/// The body of an application callable.
pub type AppFn = dyn Fn(Vec<Argument>) -> Result<Returned, Throwable>;

/// A PHP callable given to `getResolver()`: its parameters, the place of
/// its definition (`getFileName()`, `getStartLine()`) and its body.
#[derive(Clone)]
pub struct AppCallable {
    pub parameters: Vec<Parameter>,
    pub file: String,
    pub line: u32,
    call: Arc<AppFn>,
}

impl fmt::Debug for AppCallable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppCallable")
            .field("parameters", &self.parameters)
            .field("file", &self.file)
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}

impl AppCallable {
    /// A callable defined where this is called.
    #[track_caller]
    pub fn new(
        parameters: Vec<Parameter>,
        call: impl Fn(Vec<Argument>) -> Result<Returned, Throwable> + 'static,
    ) -> Self {
        let location = Location::caller();
        Self {
            parameters,
            file: location.file().to_owned(),
            line: location.line(),
            call: Arc::new(call),
        }
    }

    /// The same parameters and place, with another body.
    #[must_use]
    pub fn with_call(
        &self,
        call: impl Fn(Vec<Argument>) -> Result<Returned, Throwable> + 'static,
    ) -> Self {
        Self {
            parameters: self.parameters.clone(),
            file: self.file.clone(),
            line: self.line,
            call: Arc::new(call),
        }
    }

    /// `$callable(...$arguments)`.
    pub fn call(&self, arguments: Vec<Argument>) -> Result<Returned, Throwable> {
        (self.call)(arguments)
    }
}

/// A resolved argument.
#[derive(Clone)]
pub enum Argument {
    /// `array $context`, `array $argv` or `array $request`.
    Array(PhpArray),
    /// `RuntimeInterface $runtime`: the runtime that resolved it.
    Runtime,
    /// `Request $request`.
    Request(RequestHandle),
    /// `InputInterface $input` or `RawInputInterface $input`.
    Input(Handle<Input>),
    /// Another object, as a runtime subclass gives it.
    Object(Arc<dyn Any + Send + Sync>),
}

impl fmt::Debug for Argument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Array(array) => f.debug_tuple("Array").field(array).finish(),
            Self::Runtime => f.write_str("Runtime"),
            Self::Request(_) => f.write_str("Request"),
            Self::Input(_) => f.write_str("Input"),
            Self::Object(_) => f.write_str("Object"),
        }
    }
}

impl PartialEq for Argument {
    /// `===`: the same array, or the same object.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Array(a), Self::Array(b)) => a == b,
            (Self::Runtime, Self::Runtime) => true,
            (Self::Request(a), Self::Request(b)) => a.same(b),
            (Self::Input(a), Self::Input(b)) => a.same(b),
            (Self::Object(a), Self::Object(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// The body of a runner closure (`\Closure` given to `getRunner()`).
pub type RunnerFn = dyn FnMut() -> Result<Value, Throwable>;

/// A `\Closure` application: what it returns is the exit status.
pub struct RunnerClosure {
    /// `getNumberOfRequiredParameters()`.
    pub required_parameters: usize,
    pub file: String,
    pub line: u32,
    call: Box<RunnerFn>,
}

impl RunnerClosure {
    /// A closure with no parameters, defined where this is called.
    #[track_caller]
    pub fn new(call: impl FnMut() -> Result<Value, Throwable> + 'static) -> Self {
        let location = Location::caller();
        Self {
            required_parameters: 0,
            file: location.file().to_owned(),
            line: location.line(),
            call: Box::new(call),
        }
    }

    /// With `count` required parameters (which a runner never passes).
    #[must_use]
    pub const fn with_required_parameters(mut self, count: usize) -> Self {
        self.required_parameters = count;
        self
    }

    /// `($this->closure)()`.
    pub fn call(&mut self) -> Result<Value, Throwable> {
        (self.call)()
    }
}

/// An application object, as `getRunner()` receives it.
pub enum Application {
    /// An `HttpKernelInterface`.
    Kernel(Arc<dyn RunnableKernel>),
    /// A `Response`.
    Response(ResponseHandle),
    /// A `RunnerInterface`.
    Runner(Box<dyn RunnerInterface>),
    /// A `\Closure`.
    Closure(RunnerClosure),
    /// Any other object, by class: a runtime registered for the class (or
    /// one of `types`, its parents and interfaces) runs it.
    Object {
        class: String,
        types: Vec<String>,
        object: Arc<dyn Any + Send + Sync>,
    },
}

impl fmt::Debug for Application {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kernel(_) => f.write_str("Kernel"),
            Self::Response(_) => f.write_str("Response"),
            Self::Runner(_) => f.write_str("Runner"),
            Self::Closure(_) => f.write_str("Closure"),
            Self::Object { class, .. } => f
                .debug_struct("Object")
                .field("class", class)
                .finish_non_exhaustive(),
        }
    }
}

/// `get_debug_type($value)`.
pub fn get_debug_type(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Int(_) => "int".to_owned(),
        Value::Float(_) => "float".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(object) => object.class().to_owned(),
        Value::Resource(_) => "resource".to_owned(),
    }
}

/// `filter_var($value, FILTER_VALIDATE_BOOL)`: `false` for what is not a
/// boolean text.
pub fn filter_bool(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(Value::Int(i)) => *i == 1,
        Some(Value::Float(f)) => (*f - 1.0).abs() < f64::EPSILON,
        Some(Value::String(s)) => {
            let text = String::from_utf8_lossy(s.as_bytes())
                .trim()
                .to_ascii_lowercase();
            matches!(text.as_str(), "1" | "true" | "on" | "yes")
        }
        _ => false,
    }
}

/// `filter_var($value, FILTER_VALIDATE_INT, FILTER_NULL_ON_FAILURE)`.
pub fn filter_int(value: &Value) -> Option<i64> {
    let text = match value {
        Value::Int(i) => return Some(*i),
        Value::Bool(true) => return Some(1),
        Value::Float(f) if f.fract() == 0.0 && f.is_finite() => format!("{f}"),
        Value::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        _ => return None,
    };
    let text = text.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\0']);
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty()
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || (digits.len() > 1 && digits.starts_with('0'))
    {
        return None;
    }
    text.parse().ok()
}

//! [`ThrowableInterface`]: a PHP `\Throwable` as messenger passes it on:
//! what a handler throws, what a middleware or a transport throws, and
//! messenger's own exceptions. `instanceof` is [`ThrowableInterface::is_a`].
//! [`php2rs_compatibility_tools::value::Thrown`] is one, with PHP's own exception classes as its
//! parents.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use symfony_error_handler::Throwable as FlattenThrowable;

/// A PHP `\Throwable`.
pub trait ThrowableInterface: Any + fmt::Debug + Send + Sync {
    /// `$e::class`.
    fn class(&self) -> String;

    /// `getMessage()`.
    fn message(&self) -> PhpString;

    /// `getCode()`: an int, or a string (`PDOException`).
    fn code(&self) -> Value {
        Value::Int(0)
    }

    /// `getPrevious()`.
    fn previous(&self) -> Option<Throwable> {
        None
    }

    /// `$e instanceof $class` (classes and interfaces; a leading `\` is
    /// ignored).
    fn is_a(&self, class: &str) -> bool {
        self.class() == class.trim_start_matches('\\')
    }

    /// The exception as `FlattenException::createFromThrowable()` reads it.
    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable;
}

/// A shared `\Throwable`.
pub type Throwable = Arc<dyn ThrowableInterface>;

/// The class of `throwable`, if it is a `T`.
pub fn downcast<T: ThrowableInterface>(throwable: &Throwable) -> Option<&T> {
    let any: &dyn Any = &**throwable;
    any.downcast_ref::<T>()
}

/// PHP's own exception classes and their parents, nearest first.
const BUILTIN_PARENTS: &[(&str, &[&str])] = &[
    ("Exception", &[]),
    ("Error", &[]),
    ("ErrorException", &["Exception"]),
    ("LogicException", &["Exception"]),
    ("RuntimeException", &["Exception"]),
    ("BadFunctionCallException", &["LogicException", "Exception"]),
    (
        "BadMethodCallException",
        &["BadFunctionCallException", "LogicException", "Exception"],
    ),
    ("DomainException", &["LogicException", "Exception"]),
    ("InvalidArgumentException", &["LogicException", "Exception"]),
    ("LengthException", &["LogicException", "Exception"]),
    ("OutOfRangeException", &["LogicException", "Exception"]),
    ("OutOfBoundsException", &["RuntimeException", "Exception"]),
    ("OverflowException", &["RuntimeException", "Exception"]),
    ("RangeException", &["RuntimeException", "Exception"]),
    ("UnderflowException", &["RuntimeException", "Exception"]),
    (
        "UnexpectedValueException",
        &["RuntimeException", "Exception"],
    ),
    ("TypeError", &["Error"]),
    ("ValueError", &["Error"]),
    ("ArithmeticError", &["Error"]),
    ("DivisionByZeroError", &["ArithmeticError", "Error"]),
];

/// `$class` is `$parent` or one of PHP's own exception classes under it
/// (every one is a `Throwable`).
pub fn builtin_is_a(class: &str, parent: &str) -> bool {
    let parent = parent.trim_start_matches('\\');
    class == parent
        || parent == "Throwable"
        || BUILTIN_PARENTS
            .iter()
            .any(|(name, parents)| *name == class && parents.contains(&parent))
}

impl ThrowableInterface for Thrown {
    fn class(&self) -> String {
        self.class.clone()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        FlattenThrowable::code(self)
    }

    fn previous(&self) -> Option<Throwable> {
        self.previous
            .as_ref()
            .map(|previous| Arc::new((**previous).clone()) as Throwable)
    }

    fn is_a(&self, class: &str) -> bool {
        builtin_is_a(&self.class, class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

/// `new $class($message)`: one of PHP's own exception classes.
pub fn thrown(class: &str, message: impl Into<PhpString>) -> Throwable {
    Arc::new(Thrown::new(class, message, 0))
}

/// A [`Throwable`] as a Rust error: what a listener returns to the event
/// dispatcher, which hands it back to the code that dispatched.
#[derive(Debug, Clone)]
pub struct ThrowableError(pub Throwable);

impl fmt::Display for ThrowableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.0.class(), self.0.message())
    }
}

impl std::error::Error for ThrowableError {}

/// The dispatcher's error as a [`Throwable`]: the listener's own when it
/// threw one, else an `Exception` with the error's text.
pub fn from_dispatcher_error(error: Box<dyn std::error::Error + Send + Sync>) -> Throwable {
    match error.downcast::<ThrowableError>() {
        Ok(error) => error.0,
        Err(error) => match error.downcast::<Thrown>() {
            Ok(thrown) => Arc::new(*thrown),
            Err(error) => thrown("Exception", error.to_string()),
        },
    }
}

/// A messenger exception as a PHP exception object, with its previous
/// ones.
pub fn to_thrown(error: &Throwable) -> Thrown {
    let mut thrown = Thrown::new(
        error.class(),
        error.message(),
        php2rs_compatibility_tools::value::numeric::int_cast(&error.code()),
    );
    thrown.previous = error
        .previous()
        .map(|previous| Box::new(to_thrown(&previous)));
    thrown
}

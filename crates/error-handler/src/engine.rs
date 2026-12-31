//! PHP's error functions as `ErrorHandler` and its tests drive them:
//! `set_error_handler()`, `restore_error_handler()`,
//! `set_exception_handler()`, `restore_exception_handler()`,
//! `get_error_handler()`, `error_reporting()`, the `@` operator,
//! `trigger_error()`, `error_get_last()`, `error_log()` and the ini
//! settings `log_errors` and `error_log`; and the class and function
//! tables the error enhancers and `DebugClassLoader` read
//! (`class_exists()`, `get_parent_class()`, `class_implements()`,
//! `get_class_methods()`, `get_defined_functions()`, `class_alias()`;
//! see `engine/classes.rs`) with the autoloader stack (`spl_autoload_register()`,
//! `spl_autoload_functions()`, Composer's `ClassLoader` and an include
//! handler that stands in for `include`; see `engine/autoload.rs`).
//!
//! Written from the PHP manual. Each thread has its own state, as a PHP
//! request has its own: tests running in parallel do not see each
//! other's handlers.
//!
//! The handler stack is PHP's: `set_error_handler()` pushes the current
//! handler and makes the new one current; `restore_error_handler()` pops
//! it back. While a user handler runs, there is no current handler (an
//! error it raises goes to PHP's standard handling); when it returns, the
//! handler it was called as becomes current again unless it set another.
//! A handler that answers `false` hands the error to PHP's standard
//! handling, which records it for `error_get_last()`. PHP's standard
//! handling also displays and logs the error (`display_errors`,
//! `log_errors`); that output is not written here.
//!
//! A callable is compared as PHP's `===` compares them: a function by its
//! name, `[$object, 'method']` by its object and method, a closure by
//! identity. A named PHP function given as a handler (`'var_dump'`,
//! `'count'`) is only compared; calling it does nothing and counts as
//! handled.
//!
//! Classes exist when they are declared ([`declare_class`]): in a
//! converted application they are compiled in (PLAN.md decision 17), so
//! `require_once` of a class file finds them declared already.
//!
//! Upstream: none

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::io::Write as _;
use std::panic::Location;
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{PhpString, Thrown};

mod autoload;
mod classes;

pub use autoload::{
    Autoloader, ClassFinder, ClassLoader, IncludeFn, exists, include, lookup, set_include_handler,
    spl_autoload_call, spl_autoload_functions, spl_autoload_register,
    spl_autoload_register_prepend, spl_autoload_unregister, spl_autoload_unregister_all,
};
pub use classes::{
    ClassEntry, ClassKind, ConstantEntry, MethodEntry, Modifiers, Origin, PropertyEntry,
    Visibility, class, class_alias, class_exists, class_implements, class_parents, class_uses,
    declare_class, get_class_methods, get_constant, get_constants, get_declared, get_method,
    get_methods, get_parent_class, get_properties, has_method, is_a, is_subclass_of, link_class,
};

/// `E_ERROR`.
pub const E_ERROR: i64 = 1;
/// `E_WARNING`.
pub const E_WARNING: i64 = 2;
/// `E_PARSE`.
pub const E_PARSE: i64 = 4;
/// `E_NOTICE`.
pub const E_NOTICE: i64 = 8;
/// `E_CORE_ERROR`.
pub const E_CORE_ERROR: i64 = 16;
/// `E_CORE_WARNING`.
pub const E_CORE_WARNING: i64 = 32;
/// `E_COMPILE_ERROR`.
pub const E_COMPILE_ERROR: i64 = 64;
/// `E_COMPILE_WARNING`.
pub const E_COMPILE_WARNING: i64 = 128;
/// `E_USER_ERROR`.
pub const E_USER_ERROR: i64 = 256;
/// `E_USER_WARNING`.
pub const E_USER_WARNING: i64 = 512;
/// `E_USER_NOTICE`.
pub const E_USER_NOTICE: i64 = 1024;
/// `E_STRICT`.
pub const E_STRICT: i64 = 2048;
/// `E_RECOVERABLE_ERROR`.
pub const E_RECOVERABLE_ERROR: i64 = 4096;
/// `E_DEPRECATED`.
pub const E_DEPRECATED: i64 = 8192;
/// `E_USER_DEPRECATED`.
pub const E_USER_DEPRECATED: i64 = 16384;
/// `E_ALL`: every level above but `E_STRICT`, which PHP 8.4 leaves out.
pub const E_ALL: i64 = 30719;

/// The levels the `@` operator keeps reporting (PHP 8): the fatal ones.
const SILENCE_KEEPS: i64 =
    E_ERROR | E_CORE_ERROR | E_COMPILE_ERROR | E_USER_ERROR | E_RECOVERABLE_ERROR | E_PARSE;

/// The levels a user error handler is never called for.
const NOT_HANDLED: i64 =
    E_ERROR | E_PARSE | E_CORE_ERROR | E_CORE_WARNING | E_COMPILE_ERROR | E_COMPILE_WARNING;

/// What `===` compares of a callable.
#[derive(Clone)]
enum Identity {
    /// `'var_dump'`.
    Function(&'static str),
    /// `[$object, 'method']`.
    Method(Arc<dyn Any + Send + Sync>, &'static str),
    /// A closure: itself.
    Closure,
}

/// A PHP callable of the signature `F`.
pub struct Callable<F: ?Sized> {
    identity: Identity,
    call: Arc<F>,
}

impl<F: ?Sized> Clone for Callable<F> {
    fn clone(&self) -> Self {
        Self {
            identity: self.identity.clone(),
            call: Arc::clone(&self.call),
        }
    }
}

impl<F: ?Sized> PartialEq for Callable<F> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.identity, &other.identity) {
            (Identity::Function(a), Identity::Function(b)) => a.eq_ignore_ascii_case(b),
            (Identity::Method(a, m), Identity::Method(b, n)) => {
                std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)) && m.eq_ignore_ascii_case(n)
            }
            (Identity::Closure, Identity::Closure) => Arc::ptr_eq(&self.call, &other.call),
            _ => false,
        }
    }
}

impl<F: ?Sized> fmt::Debug for Callable<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.identity {
            Identity::Function(name) => write!(f, "{name:?}"),
            Identity::Method(_, method) => write!(f, "[object, {method:?}]"),
            Identity::Closure => f.write_str("Closure"),
        }
    }
}

impl<F: ?Sized> Callable<F> {
    /// `[$object, $method]`, called as `call`.
    pub fn method<T: Any + Send + Sync>(
        object: &Arc<T>,
        method: &'static str,
        call: Arc<F>,
    ) -> Self {
        let object: Arc<dyn Any + Send + Sync> = Arc::clone(object) as Arc<dyn Any + Send + Sync>;
        Self {
            identity: Identity::Method(object, method),
            call,
        }
    }

    /// A closure.
    pub const fn closure(call: Arc<F>) -> Self {
        Self {
            identity: Identity::Closure,
            call,
        }
    }

    /// `$callable[0] instanceof T` for `[$object, $method]`: the object.
    pub fn object<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        match &self.identity {
            Identity::Method(object, _) => Arc::clone(object).downcast::<T>().ok(),
            _ => None,
        }
    }

    /// The method name of `[$object, $method]`.
    pub const fn method_name(&self) -> Option<&'static str> {
        match &self.identity {
            Identity::Method(_, method) => Some(method),
            _ => None,
        }
    }

    /// What is called.
    pub fn call(&self) -> &F {
        &self.call
    }
}

/// A [`Callable`] that does not keep its object or closure alive. PHP frees a
/// callable that holds its own holder; `Arc` does not.
pub struct WeakCallable<F: ?Sized> {
    identity: WeakIdentity,
    call: Weak<F>,
}

/// An [`Identity`] with a weak object.
enum WeakIdentity {
    Function(&'static str),
    Method(Weak<dyn Any + Send + Sync>, &'static str),
    Closure,
}

impl<F: ?Sized> Callable<F> {
    /// The callable, not kept alive.
    pub fn downgrade(&self) -> WeakCallable<F> {
        let identity = match &self.identity {
            Identity::Function(name) => WeakIdentity::Function(name),
            Identity::Method(object, method) => {
                WeakIdentity::Method(Arc::downgrade(object), method)
            }
            Identity::Closure => WeakIdentity::Closure,
        };
        WeakCallable {
            identity,
            call: Arc::downgrade(&self.call),
        }
    }
}

impl<F: ?Sized> WeakCallable<F> {
    /// The callable, when something else still holds it.
    pub fn upgrade(&self) -> Option<Callable<F>> {
        let identity = match &self.identity {
            WeakIdentity::Function(name) => Identity::Function(name),
            WeakIdentity::Method(object, method) => Identity::Method(object.upgrade()?, method),
            WeakIdentity::Closure => Identity::Closure,
        };
        let call = self.call.upgrade()?;
        Some(Callable { identity, call })
    }
}

/// An error handler: `function (int $type, string $message, string $file,
/// int $line): bool`. `Ok(false)` hands the error to PHP's standard
/// handling; `Err` is what it throws.
pub type ErrorFn = dyn Fn(i64, &[u8], &[u8], i64) -> Result<bool, Thrown> + Send + Sync;

/// An exception handler: `function (\Throwable $e): void`.
pub type ExceptionFn = dyn Fn(Thrown) -> Result<(), Thrown> + Send + Sync;

/// A callable given to `set_error_handler()`.
pub type ErrorCallable = Callable<ErrorFn>;

/// A callable given to `set_exception_handler()`.
pub type ExceptionCallable = Callable<ExceptionFn>;

impl ErrorCallable {
    /// A named PHP function (`'var_dump'`), only compared.
    pub fn function(name: &'static str) -> Self {
        Self {
            identity: Identity::Function(name),
            call: Arc::new(|_, _, _, _| Ok(true)),
        }
    }
}

impl ExceptionCallable {
    /// A named PHP function (`'var_dump'`), only compared.
    pub fn function(name: &'static str) -> Self {
        Self {
            identity: Identity::Function(name),
            call: Arc::new(|_| Ok(())),
        }
    }
}

/// `error_get_last()`'s array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastError {
    pub r#type: i64,
    pub message: PhpString,
    pub file: PhpString,
    pub line: i64,
}

struct Engine {
    error_handler: Option<(ErrorCallable, i64)>,
    error_handlers: Vec<Option<(ErrorCallable, i64)>>,
    exception_handler: Option<ExceptionCallable>,
    exception_handlers: Vec<Option<ExceptionCallable>>,
    error_reporting: i64,
    last_error: Option<LastError>,
    log_errors: bool,
    error_log: PhpString,
    classes: Vec<ClassEntry>,
    functions: Vec<String>,
    autoloaders: Vec<Autoloader>,
    /// `class_alias()`: alias to class.
    aliases: Vec<(String, String)>,
    /// The classes being autoloaded (lowercase).
    autoloading: Vec<String>,
    include_handler: Option<Arc<IncludeFn>>,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            error_handler: None,
            error_handlers: Vec::new(),
            exception_handler: None,
            exception_handlers: Vec::new(),
            error_reporting: E_ALL,
            last_error: None,
            log_errors: true,
            error_log: PhpString::default(),
            classes: builtin_classes(),
            functions: Vec::new(),
            autoloaders: Vec::new(),
            aliases: Vec::new(),
            autoloading: Vec::new(),
            include_handler: None,
        }
    }
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::default());
}

fn with<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    ENGINE.with(|e| f(&mut e.borrow_mut()))
}

/// The classes PHP declares that the error handler and its enhancers
/// read: the throwables, `stdClass`, `Iterator` and `SplObjectStorage` (PHP 8.4's
/// methods).
fn builtin_classes() -> Vec<ClassEntry> {
    let mut classes = vec![
        ClassEntry::class("Throwable").of_kind(ClassKind::Interface),
        ClassEntry::class("Stringable").of_kind(ClassKind::Interface),
        ClassEntry::class("stdClass"),
        ClassEntry::class("Traversable").of_kind(ClassKind::Interface),
    ];
    let mut iterator = ClassEntry::class("Iterator")
        .of_kind(ClassKind::Interface)
        .with_methods(&["current", "next", "key", "valid", "rewind"]);
    iterator.interfaces = vec!["Traversable".to_owned()];
    for method in &mut iterator.methods {
        method.modifiers.insert(Modifiers::ABSTRACT);
    }
    classes.push(iterator);
    for (name, parent) in [
        ("Exception", None),
        ("ErrorException", Some("Exception")),
        ("Error", None),
        ("CompileError", Some("Error")),
        ("ParseError", Some("CompileError")),
        ("TypeError", Some("Error")),
        ("ArgumentCountError", Some("TypeError")),
        ("ValueError", Some("Error")),
        ("ArithmeticError", Some("Error")),
        ("DivisionByZeroError", Some("ArithmeticError")),
        ("AssertionError", Some("Error")),
        ("UnhandledMatchError", Some("Error")),
        ("LogicException", Some("Exception")),
        ("BadFunctionCallException", Some("LogicException")),
        ("BadMethodCallException", Some("BadFunctionCallException")),
        ("DomainException", Some("LogicException")),
        ("InvalidArgumentException", Some("LogicException")),
        ("LengthException", Some("LogicException")),
        ("OutOfRangeException", Some("LogicException")),
        ("RuntimeException", Some("Exception")),
        ("OutOfBoundsException", Some("RuntimeException")),
        ("OverflowException", Some("RuntimeException")),
        ("RangeException", Some("RuntimeException")),
        ("UnderflowException", Some("RuntimeException")),
        ("UnexpectedValueException", Some("RuntimeException")),
    ] {
        let mut entry = ClassEntry::class(name);
        entry.parent = parent.map(str::to_owned);
        entry.interfaces = vec!["Throwable".to_owned(), "Stringable".to_owned()];
        classes.push(entry);
    }
    let mut storage = ClassEntry::class("SplObjectStorage").with_methods(&[
        "attach",
        "detach",
        "contains",
        "addAll",
        "removeAll",
        "removeAllExcept",
        "getInfo",
        "setInfo",
        "count",
        "rewind",
        "valid",
        "key",
        "current",
        "next",
        "seek",
        "unserialize",
        "serialize",
        "offsetExists",
        "offsetGet",
        "offsetSet",
        "offsetUnset",
        "getHash",
        "__serialize",
        "__unserialize",
        "__debugInfo",
    ]);
    storage.interfaces = [
        "Countable",
        "Iterator",
        "Traversable",
        "Serializable",
        "ArrayAccess",
        "SeekableIterator",
    ]
    .map(str::to_owned)
    .to_vec();
    classes.push(storage);
    for class in &mut classes {
        class.origin = Origin::Internal;
    }
    classes
}

/// `set_error_handler($handler, $levels)`: the previous handler.
pub fn set_error_handler(handler: Option<ErrorCallable>, levels: i64) -> Option<ErrorCallable> {
    with(|e| {
        let previous = e.error_handler.take();
        e.error_handlers.push(previous.clone());
        e.error_handler = handler.map(|h| (h, levels));
        previous.map(|(h, _)| h)
    })
}

/// `restore_error_handler()`.
pub fn restore_error_handler() {
    with(|e| {
        if let Some(previous) = e.error_handlers.pop() {
            e.error_handler = previous;
        }
    });
}

/// `get_error_handler()`.
pub fn get_error_handler() -> Option<ErrorCallable> {
    with(|e| e.error_handler.as_ref().map(|(h, _)| h.clone()))
}

/// `set_exception_handler($handler)`: the previous handler.
pub fn set_exception_handler(handler: Option<ExceptionCallable>) -> Option<ExceptionCallable> {
    with(|e| {
        let previous = e.exception_handler.take();
        e.exception_handlers.push(previous.clone());
        e.exception_handler = handler;
        previous
    })
}

/// `restore_exception_handler()`.
pub fn restore_exception_handler() {
    with(|e| {
        if let Some(previous) = e.exception_handlers.pop() {
            e.exception_handler = previous;
        }
    });
}

/// `error_reporting()`.
pub fn error_reporting() -> i64 {
    with(|e| e.error_reporting)
}

/// `error_reporting($level)`: the previous level.
pub fn set_error_reporting(level: i64) -> i64 {
    with(|e| std::mem::replace(&mut e.error_reporting, level))
}

/// `@expr`: `f` runs with only the fatal levels reported.
pub fn silence<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(i64);
    impl Drop for Restore {
        fn drop(&mut self) {
            let level = self.0;
            with(|e| e.error_reporting = level);
        }
    }
    let previous = with(|e| {
        let previous = e.error_reporting;
        e.error_reporting &= SILENCE_KEEPS;
        previous
    });
    let _restore = Restore(previous);
    f()
}

/// `error_get_last()`.
pub fn error_get_last() -> Option<LastError> {
    with(|e| e.last_error.clone())
}

/// `error_clear_last()`.
pub fn error_clear_last() {
    with(|e| e.last_error = None);
}

/// Puts the handler that was current back after a call, unless the
/// handler set another one.
struct RestoreHandler(Option<(ErrorCallable, i64)>);

impl Drop for RestoreHandler {
    fn drop(&mut self) {
        let handler = self.0.take();
        with(|e| {
            if e.error_handler.is_none() {
                e.error_handler = handler;
            }
        });
    }
}

/// PHP raising an error of level `type` at `file`:`line`: the current
/// handler is called when its levels include `type`; what it throws is
/// returned. Otherwise, or when it answers `false`, the error is recorded
/// for `error_get_last()`.
pub fn raise(r#type: i64, message: &[u8], file: &[u8], line: i64) -> Result<(), Thrown> {
    let handler = with(|e| match &e.error_handler {
        Some((_, levels)) if levels & r#type != 0 && r#type & NOT_HANDLED == 0 => {
            e.error_handler.take()
        }
        _ => None,
    });
    if let Some((handler, levels)) = handler {
        let call = Arc::clone(&handler.call);
        let restore = RestoreHandler(Some((handler, levels)));
        let answer = call(r#type, message, file, line);
        drop(restore);
        if answer? {
            return Ok(());
        }
    }
    with(|e| {
        e.last_error = Some(LastError {
            r#type,
            message: PhpString::from(message),
            file: PhpString::from(file),
            line,
        });
    });
    Ok(())
}

/// `trigger_error($message, $level)` at the caller's place.
#[track_caller]
pub fn trigger_error(message: &str, level: i64) -> Result<(), Thrown> {
    let at = Location::caller();
    raise(
        level,
        message.as_bytes(),
        at.file().as_bytes(),
        i64::from(at.line()),
    )
}

/// An `E_WARNING` PHP raises at the caller's place (`Undefined variable
/// $foo`, a function's warning).
#[track_caller]
pub fn warning(message: &str) -> Result<(), Thrown> {
    let at = Location::caller();
    raise(
        E_WARNING,
        message.as_bytes(),
        at.file().as_bytes(),
        i64::from(at.line()),
    )
}

/// `ini_get('log_errors')`.
pub fn log_errors() -> bool {
    with(|e| e.log_errors)
}

/// `ini_set('log_errors', $on)`: the previous value.
pub fn set_log_errors(on: bool) -> bool {
    with(|e| std::mem::replace(&mut e.log_errors, on))
}

/// `ini_get('error_log')`.
pub fn error_log_setting() -> PhpString {
    with(|e| e.error_log.clone())
}

/// `ini_set('error_log', $path)`: the previous value.
pub fn set_error_log_setting(path: &[u8]) -> PhpString {
    with(|e| std::mem::replace(&mut e.error_log, PhpString::from(path)))
}

/// `error_log($message, $type)`: type 0 appends a dated line to the
/// `error_log` file, or writes to standard error when it is empty; type 4
/// writes to the SAPI's log (standard error for the CLI).
pub fn error_log(message: &[u8], r#type: i64) -> bool {
    let path = error_log_setting();
    if r#type == 0 && !path.as_bytes().is_empty() {
        let Some(path) = php2rs_compatibility_tools::value::path::to_path(path.as_bytes()) else {
            return false;
        };
        let date =
            php2rs_compatibility_tools::date::DateTimeImmutable::now().format("d-M-Y H:i:s e");
        let mut line = format!("[{date}] ").into_bytes();
        line.extend_from_slice(message);
        line.push(b'\n');
        return std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut file| file.write_all(&line))
            .is_ok();
    }
    let mut line = message.to_vec();
    line.push(b'\n');
    std::io::stderr().write_all(&line).is_ok()
}

/// Declares a user function (`function foo() {}`).
pub fn define_function(name: &str) {
    with(|e| {
        let name = name.trim_start_matches('\\').to_ascii_lowercase();
        if !e.functions.contains(&name) {
            e.functions.push(name);
        }
    });
}

/// `get_defined_functions()['user']`: lowercase, as PHP gives them. The
/// internal functions are not listed.
pub fn get_defined_functions() -> Vec<String> {
    with(|e| e.functions.clone())
}

thread_local! {
    static PENDING_THROW: RefCell<Option<Thrown>> = const { RefCell::new(None) };
}

/// A PHP method whose Rust signature cannot return an error (a PSR-3
/// logger's `log()`) throws by leaving its throwable here; the code that
/// called it takes it right after the call ([`take_thrown`]), as PHP's
/// `try`/`catch` around the call would catch it.
pub fn throw_from_callback(thrown: Thrown) {
    PENDING_THROW.with(|p| *p.borrow_mut() = Some(thrown));
}

/// The throwable a callback left with [`throw_from_callback`].
pub fn take_thrown() -> Option<Thrown> {
    PENDING_THROW.with(|p| p.borrow_mut().take())
}

//! Port of Symfony\Component\ErrorHandler\ErrorHandler.php: PHP errors
//! filtered, logged and turned into `\ErrorException`s, uncaught
//! exceptions logged and passed to a handler (by default the renderer),
//! and fatal errors turned into `FatalError`s.
//!
//! It runs on PHP's error functions as [`crate::engine`] gives them.
//! Rust errors have no PHP stack (PLAN.md decision 23): the backtrace an
//! error is raised with is the handler's frame at the error's place and
//! the frame of that place, so a logged error's trace is that one frame.
//! `register()` does not register a shutdown function (a Rust program
//! has none); a program calls [`ErrorHandler::handle_fatal_error`] itself,
//! and no exit code is set at shutdown. A PSR-3 logger "throws" with
//! [`engine::throw_from_callback`]. `syslog` as `error_log` writes to
//! standard error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorHandler.php

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::{ContextValue, LogLevel, LoggerInterface};
use symfony_http_foundation::php::{OutputCall, with_output};

use crate::buffering_logger::BufferingLogger;
use crate::engine::{
    self, E_ALL, E_COMPILE_ERROR, E_COMPILE_WARNING, E_CORE_ERROR, E_CORE_WARNING, E_DEPRECATED,
    E_ERROR, E_NOTICE, E_PARSE, E_RECOVERABLE_ERROR, E_USER_DEPRECATED, E_USER_ERROR,
    E_USER_NOTICE, E_USER_WARNING, E_WARNING, ErrorCallable, ExceptionCallable,
};
use crate::error::{self, FATAL_ERROR, MAX_EXECUTION_TIME_ERROR, OUT_OF_MEMORY_ERROR};
use crate::error_enhancer::{
    ClassNotFoundErrorEnhancer, ErrorEnhancerInterface, UndefinedFunctionErrorEnhancer,
    UndefinedMethodErrorEnhancer,
};
use crate::error_renderer::ErrorRendererInterface as _;
use crate::error_renderer::cli_error_renderer::CliErrorRenderer;
use crate::error_renderer::html_error_renderer::{Debug, HtmlErrorRenderer};
use crate::exception::silenced_error_context::SilencedErrorContext;

/// `Symfony\Component\ErrorHandler\ErrorHandler`.
pub const CLASS: &str = "Symfony\\Component\\ErrorHandler\\ErrorHandler";

/// `$levels`: each error type's name.
const LEVELS: [(i64, &str); 14] = [
    (E_DEPRECATED, "Deprecated"),
    (E_USER_DEPRECATED, "User Deprecated"),
    (E_NOTICE, "Notice"),
    (E_USER_NOTICE, "User Notice"),
    (E_WARNING, "Warning"),
    (E_USER_WARNING, "User Warning"),
    (E_COMPILE_WARNING, "Compile Warning"),
    (E_CORE_WARNING, "Core Warning"),
    (E_USER_ERROR, "User Error"),
    (E_RECOVERABLE_ERROR, "Catchable Fatal Error"),
    (E_COMPILE_ERROR, "Compile Error"),
    (E_PARSE, "Parse Error"),
    (E_ERROR, "Error"),
    (E_CORE_ERROR, "Core Error"),
];

/// A PSR-3 logger, shared as PHP shares the object.
pub type Logger = Arc<dyn LoggerInterface>;

/// An entry of `$loggers`: `$type => [$logger, $logLevel]`.
#[derive(Clone)]
pub struct LoggerEntry {
    pub r#type: i64,
    pub logger: Option<Logger>,
    pub level: LogLevel,
}

impl std::fmt::Debug for LoggerEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoggerEntry")
            .field("type", &self.r#type)
            .field(
                "logger",
                &self.logger.as_ref().map(|l| Arc::as_ptr(l).cast::<()>()),
            )
            .field("level", &self.level)
            .finish()
    }
}

/// `===` on loggers: the same object, or both null.
impl PartialEq for LoggerEntry {
    fn eq(&self, other: &Self) -> bool {
        self.r#type == other.r#type
            && self.level == other.level
            && same_logger(self.logger.as_ref(), other.logger.as_ref())
    }
}

/// Whether two loggers are the same object.
pub fn same_logger(a: Option<&Logger>, b: Option<&Logger>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
        _ => false,
    }
}

/// What `setLoggers()` gets for a type: `$logger` alone, or `[$logger,
/// $logLevel]`; without a level the previous one is kept.
#[derive(Clone)]
pub struct LoggerSpec {
    pub logger: Option<Logger>,
    pub level: Option<LogLevel>,
}

/// The `$levels` of `setDefaultLogger()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Levels {
    /// A bit field of `E_*` constants (`null` is `E_ALL`).
    Mask(i64),
    /// `E_*` to `LogLevel::*`.
    Map(Vec<(i64, LogLevel)>),
}

/// `$this->exceptionHandler`.
#[derive(Clone, Debug, PartialEq)]
pub enum ExceptionHandler {
    /// `[$this, 'renderException']`.
    Render,
    /// Another callable.
    Callable(ExceptionCallable),
}

/// What a logged error carries as `exception`.
#[derive(Clone)]
enum Logged {
    Exception(Thrown),
    Silenced(Arc<SilencedErrorContext>),
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
struct State {
    loggers: Vec<LoggerEntry>,
    thrown_errors: i64,
    scoped_errors: i64,
    traced_errors: i64,
    screamed_errors: i64,
    logged_errors: i64,
    is_recursive: bool,
    is_root: bool,
    custom_exception_handler_called: bool,
    exception_handler: Option<ExceptionHandler>,
    bootstrapping_logger: Option<Arc<BufferingLogger>>,
}

/// `ErrorHandler`.
pub struct ErrorHandler {
    state: Mutex<State>,
    debug: bool,
}

/// `self::$silencedErrorCache`: `"$file:$line"` to each message's context.
type SilencedErrorCache = HashMap<Vec<u8>, Vec<(Vec<u8>, Arc<SilencedErrorContext>)>>;

thread_local! {
    static RESERVED_MEMORY: Cell<bool> = const { Cell::new(false) };
    static SILENCED_ERROR_CACHE: RefCell<SilencedErrorCache> = RefCell::new(HashMap::new());
    static SILENCED_ERROR_COUNT: Cell<i64> = const { Cell::new(0) };
    static EXIT_CODE: Cell<i64> = const { Cell::new(0) };
}

/// `self::$exitCode`.
pub fn exit_code() -> i64 {
    EXIT_CODE.with(Cell::get)
}

/// `self::$exitCode = $code` (as the tests' `tearDown()` does).
pub fn set_exit_code(code: i64) {
    EXIT_CODE.with(|c| c.set(code));
}

fn level_name(r#type: i64) -> &'static str {
    LEVELS
        .iter()
        .find(|(t, _)| *t == r#type)
        .map_or("", |(_, name)| name)
}

fn is_cli(sapi: &PhpString) -> bool {
    matches!(sapi.as_bytes(), b"cli" | b"phpdbg" | b"embed")
}

impl ErrorHandler {
    /// `new ErrorHandler($bootstrappingLogger, $debug)`.
    pub fn new(bootstrapping_logger: Option<Arc<BufferingLogger>>, debug: bool) -> Arc<Self> {
        error::register_classes();
        let loggers = LEVELS
            .iter()
            .map(|&(r#type, _)| LoggerEntry {
                r#type,
                logger: None,
                level: if r#type & (E_DEPRECATED | E_USER_DEPRECATED) != 0 {
                    LogLevel::Info
                } else if r#type
                    & (E_NOTICE
                        | E_USER_NOTICE
                        | E_WARNING
                        | E_USER_WARNING
                        | E_COMPILE_WARNING
                        | E_CORE_WARNING)
                    != 0
                {
                    LogLevel::Error
                } else {
                    LogLevel::Critical
                },
            })
            .collect();
        let handler = Arc::new(Self {
            state: Mutex::new(State {
                loggers,
                thrown_errors: 0x1fff,
                scoped_errors: 0x1fff,
                traced_errors: 0x77fb,
                screamed_errors: 0x55,
                logged_errors: 0,
                is_recursive: false,
                is_root: false,
                custom_exception_handler_called: false,
                exception_handler: None,
                bootstrapping_logger: None,
            }),
            debug,
        });
        if let Some(logger) = bootstrapping_logger {
            handler.state().bootstrapping_logger = Some(Arc::clone(&logger));
            // a bootstrapping logger is never an unknown type
            let logger: Logger = logger;
            let _ = handler.set_default_logger(&logger, Levels::Mask(E_ALL), false);
        }
        handler
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `[$this, 'handleError']`.
    pub fn handle_error_callable(self: &Arc<Self>) -> ErrorCallable {
        let me = Arc::clone(self);
        ErrorCallable::method(
            self,
            "handleError",
            Arc::new(move |r#type, message: &[u8], file: &[u8], line| {
                me.handle_error(r#type, message, file, line)
            }),
        )
    }

    /// `[$this, 'handleException']`.
    pub fn handle_exception_callable(self: &Arc<Self>) -> ExceptionCallable {
        let me = Arc::clone(self);
        ExceptionCallable::method(
            self,
            "handleException",
            Arc::new(move |exception| me.handle_exception(exception)),
        )
    }

    /// `ErrorHandler::register($handler, $replace)`.
    pub fn register(handler: Option<Arc<Self>>, replace: bool) -> Arc<Self> {
        RESERVED_MEMORY.with(|r| r.set(true));

        let handler_is_new = handler.is_none();
        let mut handler = handler.unwrap_or_else(|| Self::new(None, false));
        let mut replace = replace;

        let prev = engine::get_error_handler();
        if prev.is_none() {
            let levels = {
                let state = handler.state();
                state.thrown_errors | state.logged_errors
            };
            engine::set_error_handler(Some(handler.handle_error_callable()), levels);
            handler.state().is_root = true;
        } else {
            engine::set_error_handler(Some(handler.handle_error_callable()), E_ALL);
        }

        let prev_handler = prev.as_ref().and_then(ErrorCallable::object::<Self>);
        if handler_is_new && let Some(prev_handler) = &prev_handler {
            handler = Arc::clone(prev_handler);
            replace = false;
        }
        let handler_is_registered = if !replace && prev.is_some() {
            engine::restore_error_handler();
            prev_handler
                .as_ref()
                .is_some_and(|p| Arc::ptr_eq(p, &handler))
        } else {
            true
        };

        let prev = engine::set_exception_handler(Some(handler.handle_exception_callable()));
        if let Some(prev_handler) = prev.as_ref().and_then(ExceptionCallable::object::<Self>) {
            engine::restore_exception_handler();
            if !handler_is_registered {
                handler = prev_handler;
            } else if !Arc::ptr_eq(&handler, &prev_handler) && replace {
                engine::set_exception_handler(Some(handler.handle_exception_callable()));
                let p = prev_handler.set_exception_handler(None);
                handler.set_exception_handler(p.clone());
                prev_handler.set_exception_handler(p);
            }
        } else {
            if !handler_is_registered && prev.is_none() {
                // another error handler is in charge and there is no
                // exception handler to decorate
                engine::restore_exception_handler();
            }
            handler.set_exception_handler(Some(
                prev.map_or(ExceptionHandler::Render, ExceptionHandler::Callable),
            ));
        }

        let thrown = handler.state().thrown_errors;
        handler.throw_at(E_ALL & thrown, true);

        handler
    }

    /// `ErrorHandler::call($function, ...$arguments)`: any PHP error the
    /// function raises becomes an `\ErrorException`.
    pub fn call<T>(function: impl FnOnce() -> Result<T, Thrown>) -> Result<T, Thrown> {
        struct Restore;
        impl Drop for Restore {
            fn drop(&mut self) {
                engine::restore_error_handler();
            }
        }
        engine::set_error_handler(
            Some(ErrorCallable::closure(Arc::new(
                |r#type, message: &[u8], file: &[u8], line| {
                    Err(error::error_exception(message, 0, r#type, file, line))
                },
            ))),
            E_ALL,
        );
        let _restore = Restore;
        function()
    }

    /// `setDefaultLogger($logger, $levels, $replace)`.
    pub fn set_default_logger(
        self: &Arc<Self>,
        logger: &Logger,
        levels: Levels,
        replace: bool,
    ) -> Result<(), Thrown> {
        let loggers = {
            let state = self.state();
            let bootstrapping: Option<Logger> = state
                .bootstrapping_logger
                .as_ref()
                .map(|l| Arc::clone(l) as Logger);
            let replaceable = |entry: &LoggerEntry| {
                entry.logger.is_none()
                    || replace
                    || (bootstrapping.is_some()
                        && same_logger(entry.logger.as_ref(), bootstrapping.as_ref()))
            };
            let mut loggers = Vec::new();
            match levels {
                Levels::Map(map) => {
                    for (r#type, level) in map {
                        let current = state.loggers.iter().find(|e| e.r#type == r#type);
                        if current.is_none_or(replaceable) {
                            loggers.push((
                                r#type,
                                LoggerSpec {
                                    logger: Some(Arc::clone(logger)),
                                    level: Some(level),
                                },
                            ));
                        }
                    }
                }
                Levels::Mask(mask) => {
                    for entry in &state.loggers {
                        if entry.r#type & mask != 0 && replaceable(entry) {
                            loggers.push((
                                entry.r#type,
                                LoggerSpec {
                                    logger: Some(Arc::clone(logger)),
                                    level: Some(entry.level),
                                },
                            ));
                        }
                    }
                }
            }
            loggers
        };
        self.set_loggers(loggers).map(|_| ())
    }

    /// `setLoggers($loggers)`: the previous loggers.
    pub fn set_loggers(
        self: &Arc<Self>,
        loggers: Vec<(i64, LoggerSpec)>,
    ) -> Result<Vec<LoggerEntry>, Thrown> {
        let (prev, prev_logged, flush, bootstrapping) = {
            let mut state = self.state();
            let prev_logged = state.logged_errors;
            let prev = state.loggers.clone();
            let mut flush = Vec::new();
            let bootstrapping: Option<Logger> = state
                .bootstrapping_logger
                .as_ref()
                .map(|l| Arc::clone(l) as Logger);
            for (r#type, spec) in loggers {
                let Some(previous) = prev.iter().find(|e| e.r#type == r#type) else {
                    #[expect(
                        clippy::uninlined_format_args,
                        reason = "a raw identifier cannot be inlined"
                    )]
                    return Err(Thrown::new(
                        "InvalidArgumentException",
                        format!("Unknown error type: {}", r#type),
                        0,
                    ));
                };
                if spec.logger.is_none() {
                    state.logged_errors &= !r#type;
                } else {
                    state.logged_errors |= r#type;
                }
                if let Some(entry) = state.loggers.iter_mut().find(|e| e.r#type == r#type) {
                    entry.logger.clone_from(&spec.logger);
                    entry.level = spec.level.unwrap_or(previous.level);
                }
                if bootstrapping.is_some()
                    && same_logger(previous.logger.as_ref(), bootstrapping.as_ref())
                {
                    flush.push(r#type);
                }
            }
            (prev, prev_logged, flush, state.bootstrapping_logger.clone())
        };
        let thrown = self.state().thrown_errors;
        self.re_register(prev_logged | thrown);

        if !flush.is_empty()
            && let Some(bootstrapping) = bootstrapping
        {
            for (level, message, context) in bootstrapping.clean_logs() {
                let r#type = context.iter().find(|(k, _)| k == "exception").map_or(
                    E_ERROR,
                    |(_, v)| match v {
                        ContextValue::Exception(e) => {
                            if let Some(thrown) = e.downcast_ref::<Thrown>() {
                                error::get_severity(thrown)
                            } else if let Some(silenced) = e.downcast_ref::<SilencedErrorContext>()
                            {
                                silenced.get_severity()
                            } else {
                                E_ERROR
                            }
                        }
                        _ => E_ERROR,
                    },
                );
                if flush.contains(&r#type) {
                    let entry = self
                        .state()
                        .loggers
                        .iter()
                        .find(|e| e.r#type == r#type)
                        .cloned();
                    if let Some(LoggerEntry {
                        logger: Some(logger),
                        level,
                        ..
                    }) = entry
                    {
                        logger.log(level, &message, context);
                    }
                } else {
                    bootstrapping.log(level, &message, context);
                }
            }
        }

        Ok(prev)
    }

    /// `setExceptionHandler($handler)`: the previous handler.
    pub fn set_exception_handler(
        &self,
        handler: Option<ExceptionHandler>,
    ) -> Option<ExceptionHandler> {
        std::mem::replace(&mut self.state().exception_handler, handler)
    }

    /// `throwAt($levels, $replace)`.
    pub fn throw_at(self: &Arc<Self>, levels: i64, replace: bool) -> i64 {
        let (prev, logged) = {
            let mut state = self.state();
            let prev = state.thrown_errors;
            state.thrown_errors =
                (levels | E_RECOVERABLE_ERROR | E_USER_ERROR) & !E_USER_DEPRECATED & !E_DEPRECATED;
            if !replace {
                state.thrown_errors |= prev;
            }
            (prev, state.logged_errors)
        };
        self.re_register(prev | logged);
        prev
    }

    /// `scopeAt($levels, $replace)`.
    pub fn scope_at(&self, levels: i64, replace: bool) -> i64 {
        let mut state = self.state();
        let prev = state.scoped_errors;
        state.scoped_errors = if replace { levels } else { levels | prev };
        prev
    }

    /// `traceAt($levels, $replace)`.
    pub fn trace_at(&self, levels: i64, replace: bool) -> i64 {
        let mut state = self.state();
        let prev = state.traced_errors;
        state.traced_errors = if replace { levels } else { levels | prev };
        prev
    }

    /// `screamAt($levels, $replace)`.
    pub fn scream_at(&self, levels: i64, replace: bool) -> i64 {
        let mut state = self.state();
        let prev = state.screamed_errors;
        state.screamed_errors = if replace { levels } else { levels | prev };
        prev
    }

    /// `reRegister($prev)`.
    fn re_register(self: &Arc<Self>, prev: i64) {
        let (levels, is_root) = {
            let state = self.state();
            (state.thrown_errors | state.logged_errors, state.is_root)
        };
        if prev == levels {
            return;
        }
        let current = engine::get_error_handler().and_then(|h| h.object::<Self>());
        if current.is_some_and(|h| Arc::ptr_eq(&h, self)) {
            engine::restore_error_handler();
            if is_root {
                engine::set_error_handler(Some(self.handle_error_callable()), levels);
            } else {
                engine::set_error_handler(Some(self.handle_error_callable()), E_ALL);
            }
        }
    }

    /// `handleError($type, $message, $file, $line)`: whether the error was
    /// handled; `Err` is the `\ErrorException` thrown.
    #[expect(clippy::too_many_lines, reason = "one upstream method, kept whole")]
    pub fn handle_error(
        &self,
        r#type: i64,
        message: &[u8],
        file: &[u8],
        line: i64,
    ) -> Result<bool, Thrown> {
        let mut r#type = r#type;
        if r#type == E_WARNING
            && message.first() == Some(&b'"')
            && contains(message, b"\" targeting switch is equivalent to \"break")
        {
            r#type = E_DEPRECATED;
        }

        // the current error reporting level, to manage silenced errors
        let mut level = engine::error_reporting();
        let silenced = level & r#type == 0;
        // strong errors are not authorized to be silenced
        level |= E_RECOVERABLE_ERROR | E_USER_ERROR | E_DEPRECATED | E_USER_DEPRECATED;
        let (log, throw, traced, scoped, logger) = {
            let state = self.state();
            let log = state.logged_errors & r#type;
            let mut throw = state.thrown_errors & r#type & level;
            r#type &= level | state.screamed_errors;
            // never throw on warnings triggered by assert()
            if r#type == E_WARNING && message.starts_with(b"assert(): ") {
                throw = 0;
            }
            if r#type == 0 || (log == 0 && throw == 0) {
                return Ok(false);
            }
            let logger = state.loggers.iter().find(|e| e.r#type == r#type).cloned();
            (log, throw, state.traced_errors, state.scoped_errors, logger)
        };

        let mut message = message.to_vec();
        let mut log_message = [level_name(r#type).as_bytes(), b": ", &message].concat();
        let to_log = if throw == 0 && r#type & level == 0 {
            let mut id = file.to_vec();
            id.push(b':');
            id.extend_from_slice(line.to_string().as_bytes());
            let cached = SILENCED_ERROR_CACHE.with(|c| {
                c.borrow().get(&id).map(|by_message| {
                    by_message
                        .iter()
                        .find(|(m, _)| *m == message)
                        .map(|(_, context)| Arc::clone(context))
                })
            });
            let (mut light_trace, context) = match cached {
                None => {
                    let light_trace = if traced & r#type != 0 {
                        let (mut f, mut l) = (file.to_vec(), line);
                        clean_trace(
                            &backtrace(file, line),
                            r#type,
                            &mut f,
                            &mut l,
                            false,
                            scoped,
                        )
                    } else {
                        Vec::new()
                    };
                    let trace = if light_trace.len() > 1 {
                        light_trace[..1].to_vec()
                    } else {
                        light_trace.clone()
                    };
                    let context = SilencedErrorContext::new(r#type, file, line)
                        .with_trace(PhpArray::list(trace.into_iter().map(Value::Array)));
                    (Some(light_trace), Some(Arc::new(context)))
                }
                Some(Some(context)) => {
                    context.set_count(context.count() + 1);
                    (None, Some(context))
                }
                Some(None) => (Some(Vec::new()), None),
            };
            let count = SILENCED_ERROR_COUNT.with(|c| {
                c.set(c.get() + 1);
                c.get()
            });
            if count > 100 {
                SILENCED_ERROR_CACHE.with(|c| c.borrow_mut().clear());
                light_trace = Some(Vec::new());
                SILENCED_ERROR_COUNT.with(|c| c.set(1));
            }
            if let Some(context) = &context {
                SILENCED_ERROR_CACHE.with(|c| {
                    let mut cache = c.borrow_mut();
                    let by_message = cache.entry(id).or_default();
                    if let Some(entry) = by_message.iter_mut().find(|(m, _)| *m == message) {
                        entry.1 = Arc::clone(context);
                    } else {
                        by_message.push((message.clone(), Arc::clone(context)));
                    }
                });
            }
            if light_trace.is_none() {
                return Ok(true);
            }
            context.map(Logged::Silenced)
        } else {
            if contains(&message, b"@anonymous\0") {
                message = parse_anonymous_class(&message);
                log_message = [level_name(r#type).as_bytes(), b": ", &message].concat();
            }
            let mut exception = error::error_exception(&log_message, 0, r#type, file, line);
            let trace = if throw != 0 || traced & r#type != 0 {
                let (mut f, mut l) = (file.to_vec(), line);
                let trace = clean_trace(
                    &backtrace(file, line),
                    r#type,
                    &mut f,
                    &mut l,
                    throw != 0,
                    scoped,
                );
                exception = exception
                    .with_property("file", Value::String(PhpString::from(f.as_slice())))
                    .with_property("line", Value::Int(l));
                trace
            } else {
                Vec::new()
            };
            exception = exception.with_property(
                "trace",
                Value::Array(PhpArray::list(trace.into_iter().map(Value::Array))),
            );
            Some(Logged::Exception(exception))
        };

        if throw != 0 {
            if let Some(Logged::Exception(exception)) = to_log {
                return Err(exception);
            }
            return Ok(false);
        }

        let mut log = log;
        {
            let mut state = self.state();
            if state.is_recursive {
                log = 0;
            } else {
                state.is_recursive = true;
            }
        }
        if log != 0 {
            let level = if r#type & level != 0 {
                logger.as_ref().map_or(LogLevel::Debug, |e| e.level)
            } else {
                LogLevel::Debug
            };
            let context = to_log.map(context_of).into_iter().collect();
            if let Some(LoggerEntry {
                logger: Some(logger),
                ..
            }) = &logger
            {
                logger.log(level, &without_placeholder(&log_message), context);
            }
            self.state().is_recursive = false;
            if let Some(thrown) = engine::take_thrown() {
                return Err(thrown);
            }
        }

        Ok(!silenced && r#type != 0 && log != 0)
    }

    /// `handleException($exception)`: logs it, then passes it to the
    /// exception handler; `Err` gives it back to PHP's native handler.
    #[expect(clippy::too_many_lines, reason = "one upstream method, kept whole")]
    pub fn handle_exception(self: &Arc<Self>, exception: Thrown) -> Result<(), Thrown> {
        let mut handler_exception: Option<Thrown> = None;
        let mut logger_failed = false;

        let r#type = if error::instance_of(&exception, FATAL_ERROR) {
            match error::get_error(&exception).get(&Key::from("type")) {
                Some(Value::Int(t)) => *t,
                _ => 0,
            }
        } else {
            set_exit_code(255);
            error::get_severity(&exception)
        };

        let (logged_errors, entry, is_render, custom_called) = {
            let state = self.state();
            (
                state.logged_errors,
                state.loggers.iter().find(|e| e.r#type == r#type).cloned(),
                state.exception_handler == Some(ExceptionHandler::Render),
                state.custom_exception_handler_called,
            )
        };

        if logged_errors & r#type != 0 {
            let mut message = exception.message.as_bytes().to_vec();
            if contains(&message, b"@anonymous\0") {
                message = parse_anonymous_class(&message);
            }
            let prefix: &[u8] = if error::instance_of(&exception, FATAL_ERROR) {
                b"Fatal "
            } else if error::is_error(&exception) {
                b"Uncaught Error: "
            } else if error::instance_of(&exception, "ErrorException") {
                b"Uncaught "
            } else {
                b"Uncaught Exception: "
            };
            let message = [prefix, &message].concat();
            if let Some(LoggerEntry {
                logger: Some(logger),
                level,
                ..
            }) = entry
            {
                logger.log(
                    level,
                    &without_placeholder(&message),
                    vec![(
                        "exception".to_owned(),
                        ContextValue::Exception(Arc::new(exception.clone())),
                    )],
                );
                if let Some(thrown) = engine::take_thrown() {
                    handler_exception = Some(thrown);
                    logger_failed = true;
                }
            }
        } else if is_render
            && !custom_called
            && entry.as_ref().is_none_or(|e| e.logger.is_none())
            && !error::instance_of(&exception, FATAL_ERROR)
            && engine::error_reporting() & E_ERROR != 0
            && engine::log_errors()
        {
            // renderException() replaces PHP's native handler, so log the
            // exception as PHP does
            let error_log = engine::error_log_setting();
            let sapi = with_output(|o| o.sapi.clone());
            if !error_log.as_bytes().is_empty() || !is_cli(&sapi) {
                let mut message = b"PHP Fatal error:  Uncaught ".to_vec();
                message.extend(parse_anonymous_class(&error::to_string(&exception)));
                message.extend_from_slice(b"\n  thrown in ");
                message.extend_from_slice(error::file(&exception).as_bytes());
                message.extend_from_slice(b" on line ");
                message.extend_from_slice(error::line(&exception).to_string().as_bytes());
                let to_file = !error_log.as_bytes().is_empty() && error_log.as_bytes() != b"syslog";
                engine::error_log(&message, if to_file { 0 } else { 4 });
            }
        }

        let exception = Self::enhance_error(exception);

        let exception_handler = {
            let mut state = self.state();
            let exception_handler = state.exception_handler.replace(ExceptionHandler::Render);
            if exception_handler.is_none() || exception_handler == Some(ExceptionHandler::Render) {
                state.exception_handler = None;
            } else {
                // renderException() is now the fallback of a custom
                // handler, which is in charge of logging
                state.custom_exception_handler_called = true;
            }
            exception_handler
        };

        match exception_handler {
            Some(handler) => {
                let result = match handler {
                    ExceptionHandler::Render => self.render_exception(&exception),
                    ExceptionHandler::Callable(callable) => (callable.call())(exception.clone()),
                };
                match result {
                    Ok(()) => return Ok(()),
                    Err(thrown) => handler_exception = Some(thrown),
                }
            }
            None => {
                if handler_exception.is_none() {
                    handler_exception = Some(exception.clone());
                }
            }
        }
        let handler_exception = handler_exception.unwrap_or_else(|| exception.clone());

        if exception == handler_exception && self.state().exception_handler.is_none() {
            // disable the fatal error handler, and give the exception back
            // to the native handler
            RESERVED_MEMORY.with(|r| r.set(false));
            return Err(exception);
        }

        let logged_errors = {
            let mut state = self.state();
            let logged_errors = state.logged_errors;
            if exception == handler_exception || logger_failed {
                // the logger for that type is what threw, so calling it
                // again would recurse forever
                state.logged_errors &= !r#type;
            }
            logged_errors
        };
        let result = self.handle_exception(handler_exception);
        self.state().logged_errors = logged_errors;
        result
    }

    /// `ErrorHandler::handleFatalError($error)`: what the shutdown function
    /// does with `error_get_last()` (or `error`).
    pub fn handle_fatal_error(error: Option<PhpArray>) -> Result<(), Thrown> {
        if !RESERVED_MEMORY.with(Cell::get) {
            return Ok(());
        }
        RESERVED_MEMORY.with(|r| r.set(false));

        let mut handler: Option<ExceptionCallable> = None;
        let mut handlers: Vec<ExceptionCallable> = Vec::new();
        let mut previous_handler: Option<ExceptionCallable> = None;
        let mut same_handler_limit = 10;

        while handler
            .as_ref()
            .and_then(ExceptionCallable::object::<Self>)
            .is_none()
        {
            handler = engine::set_exception_handler(Some(ExceptionCallable::function("is_int")));
            engine::restore_exception_handler();
            let Some(current) = handler.clone() else {
                break;
            };
            engine::restore_exception_handler();
            if Some(&current) == previous_handler.as_ref() {
                same_handler_limit -= 1;
                if same_handler_limit == 0 {
                    handler = None;
                    break;
                }
            } else {
                handlers.insert(0, current.clone());
                previous_handler = Some(current);
            }
        }
        for h in &handlers {
            engine::set_exception_handler(Some(h.clone()));
        }
        let Some(handler) = handler else {
            return Ok(());
        };
        let Some(error_handler) = handler.object::<Self>() else {
            return Ok(());
        };
        if let Some(h) = handlers.last()
            && *h != handler
        {
            error_handler.set_exception_handler(Some(ExceptionHandler::Callable(h.clone())));
        }

        let error = error.or_else(|| {
            engine::error_get_last().map(|last| {
                let mut error = PhpArray::new();
                error.insert("type", Value::Int(last.r#type));
                error.insert("message", Value::String(last.message));
                error.insert("file", Value::String(last.file));
                error.insert("line", Value::Int(last.line));
                error
            })
        });

        let mut fatal_error = None;
        if let Some(mut error) = error {
            let r#type = match error.get(&Key::from("type")) {
                Some(Value::Int(t)) => *t & (E_PARSE | E_ERROR | E_CORE_ERROR | E_COMPILE_ERROR),
                _ => 0,
            };
            error.insert("type", Value::Int(r#type));
            if r#type != 0 {
                // let's not throw anymore but keep logging
                error_handler.throw_at(0, true);
                // "trace" is set by PHP >= 8.5 when fatal_error_backtraces
                // is enabled
                let trace = match error.get(&Key::from("trace")) {
                    Some(Value::Array(trace)) => Some(trace.clone()),
                    _ => None,
                };
                let error_message = match error.get(&Key::from("message")) {
                    Some(Value::String(m)) => m.as_bytes().to_vec(),
                    _ => Vec::new(),
                };
                let message = [level_name(r#type).as_bytes(), b": ", &error_message].concat();
                fatal_error = Some(
                    if error_message.starts_with(b"Allowed memory")
                        || error_message.starts_with(b"Out of memory")
                    {
                        error::fatal_error(OUT_OF_MEMORY_ERROR, &message, 0, error, false, trace)
                    } else if error_message.starts_with(b"Maximum execution time of") {
                        error::fatal_error(
                            MAX_EXECUTION_TIME_ERROR,
                            &message,
                            0,
                            error,
                            false,
                            trace,
                        )
                    } else {
                        error::fatal_error(FATAL_ERROR, &message, 0, error, true, trace)
                    },
                );
            }
        }

        if let Some(fatal_error) = fatal_error {
            set_exit_code(255);
            match error_handler.handle_exception(fatal_error) {
                Err(thrown) if !error::instance_of(&thrown, FATAL_ERROR) => return Err(thrown),
                // ignore this re-throw
                _ => {}
            }
        }
        Ok(())
    }

    /// `renderException($exception)`: the error page, as the CLI or HTML
    /// renderer gives it, with its status and headers when they can still
    /// be sent.
    pub fn render_exception(&self, exception: &Thrown) -> Result<(), Thrown> {
        let sapi = with_output(|o| o.sapi.clone());
        let flattened = if is_cli(&sapi) {
            CliErrorRenderer.render(exception)
        } else {
            HtmlErrorRenderer::new(Debug::Bool(self.debug)).render(exception)
        }
        .map_err(|e| Thrown::new("RuntimeException", e.to_string(), 0))?;

        let headers_sent = with_output(|o| o.headers_sent);
        if !headers_sent
            && !error::instance_of(exception, OUT_OF_MEMORY_ERROR)
            && !error::instance_of(exception, MAX_EXECUTION_TIME_ERROR)
        {
            let status = flattened.get_status_code();
            with_output(|o| {
                for (name, values) in flattened.get_headers().iter() {
                    // (array) $values
                    let values = match values {
                        Value::Array(values) => values.values().collect(),
                        Value::Null => Vec::new(),
                        value => vec![value],
                    };
                    for value in values {
                        let mut line = name.bytes().into_owned();
                        line.extend_from_slice(b": ");
                        line.extend_from_slice(
                            php_value::ops::to_string(value)
                                .unwrap_or_default()
                                .as_bytes(),
                        );
                        o.calls.push(OutputCall::Header {
                            line: PhpString::from(line.as_slice()),
                            replace: false,
                            response_code: status,
                        });
                    }
                }
            });
        }

        with_output(|o| o.calls.push(OutputCall::Echo(flattened.get_as_string())));
        Ok(())
    }

    /// `enhanceError($exception)`.
    pub fn enhance_error(exception: Thrown) -> Thrown {
        if error::instance_of(&exception, OUT_OF_MEMORY_ERROR)
            || error::instance_of(&exception, MAX_EXECUTION_TIME_ERROR)
        {
            return exception;
        }
        for enhancer in Self::get_error_enhancers() {
            if let Some(enhanced) = enhancer.enhance(&exception) {
                return enhanced;
            }
        }
        exception
    }

    /// `getErrorEnhancers()`.
    fn get_error_enhancers() -> [Box<dyn ErrorEnhancerInterface>; 3] {
        [
            Box::new(UndefinedFunctionErrorEnhancer),
            Box::new(UndefinedMethodErrorEnhancer),
            Box::new(ClassNotFoundErrorEnhancer),
        ]
    }
}

/// A logged error as its context's `exception`.
fn context_of(logged: Logged) -> (String, ContextValue) {
    let value = match logged {
        Logged::Exception(exception) => ContextValue::Exception(Arc::new(exception)),
        Logged::Silenced(context) => ContextValue::Exception(context),
    };
    ("exception".to_owned(), value)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The backtrace `debug_backtrace()` gives inside `handleError()` for an
/// error raised at `file`:`line`: the handler's frame at that place, then
/// that place (Rust errors have no further stack).
fn backtrace(file: &[u8], line: i64) -> Vec<PhpArray> {
    let mut handler = PhpArray::new();
    handler.insert("file", Value::String(PhpString::from(file)));
    handler.insert("line", Value::Int(line));
    handler.insert("function", Value::from("handleError"));
    handler.insert("class", Value::from(CLASS));
    handler.insert("type", Value::from("->"));
    let mut place = PhpArray::new();
    place.insert("file", Value::String(PhpString::from(file)));
    place.insert("line", Value::Int(line));
    vec![handler, place]
}

/// `cleanTrace($backtrace, $type, $file, $line, $throw)`: the frames
/// after the error's place, without `trigger_deprecation()`'s and the
/// debug class loader's, and without arguments unless thrown or scoped.
fn clean_trace(
    backtrace: &[PhpArray],
    r#type: i64,
    file: &mut Vec<u8>,
    line: &mut i64,
    throw: bool,
    scoped_errors: i64,
) -> Vec<PhpArray> {
    let str_of = |frame: &PhpArray, key: &str| match frame.get(&Key::from(key)) {
        Some(Value::String(s)) => Some(s.as_bytes().to_vec()),
        _ => None,
    };
    let int_of = |frame: &PhpArray, key: &str| match frame.get(&Key::from(key)) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    };
    let mut light_trace = backtrace.to_vec();
    for (i, frame) in backtrace.iter().enumerate() {
        if int_of(frame, "line") == Some(*line)
            && str_of(frame, "file").as_deref() == Some(file.as_slice())
        {
            light_trace = backtrace[i + 1..].to_vec();
            break;
        }
    }
    if r#type == E_USER_DEPRECATED {
        for i in 0..light_trace.len() {
            let frame = &light_trace[i];
            let (Some(f), Some(l), Some(function)) = (
                str_of(frame, "file"),
                int_of(frame, "line"),
                str_of(frame, "function"),
            ) else {
                continue;
            };
            if str_of(frame, "class").is_none() && function == b"trigger_deprecation" {
                *file = f;
                *line = l;
                light_trace = light_trace[i + 1..].to_vec();
                break;
            }
        }
    }
    let debug_class_loader = "Symfony\\Component\\ErrorHandler\\DebugClassLoader";
    let mut i = light_trace.len().saturating_sub(2);
    while i > 0 {
        if str_of(&light_trace[i], "class").as_deref() == Some(debug_class_loader.as_bytes()) {
            i -= 1;
            light_trace.drain(i..i + 2);
        }
        i = i.saturating_sub(1);
    }
    if !(throw || scoped_errors & r#type != 0) {
        for frame in &mut light_trace {
            frame.remove(&Key::from("args"));
            frame.remove(&Key::from("object"));
        }
    }
    light_trace
}

/// `parseAnonymousClass($message)`: an anonymous class's name becomes its
/// parent's (or first interface's) followed by `@anonymous`.
fn parse_anonymous_class(message: &[u8]) -> Vec<u8> {
    let Ok(pattern) = php_pcre::Pcre::new(
        br"/[a-zA-Z_\x7f-\xff][\\a-zA-Z0-9_\x7f-\xff]*+@anonymous\x00.*?\.php(?:0x?|:[0-9]++\$)?[0-9a-fA-F]++/",
    ) else {
        return message.to_vec();
    };
    pattern
        .replace_callback(message, |groups| {
            let name = groups.first().copied().flatten().unwrap_or_default();
            let class = String::from_utf8_lossy(name);
            if engine::class(&class).is_none() {
                return name.to_vec();
            }
            let base = engine::get_parent_class(&class)
                .or_else(|| engine::class_implements(&class).into_iter().next())
                .unwrap_or_else(|| "class".to_owned());
            format!("{base}@anonymous").into_bytes()
        })
        .unwrap_or_else(|_| message.to_vec())
}

/// `str_replace('{exception}', '{ exception }', $message)`: a
/// `{exception}` in the message of the error must not expand to the
/// context of the log record.
fn without_placeholder(message: &[u8]) -> String {
    String::from_utf8_lossy(message).replace("{exception}", "{ exception }")
}

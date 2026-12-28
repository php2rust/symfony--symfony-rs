//! Port of Symfony\Component\HttpKernel\Debug\ErrorHandlerConfigurator.php:
//! configures an `ErrorHandler`'s loggers, screamed, scoped and thrown
//! errors; the loggers of a previous configurator (a previous container)
//! are released first.
//!
//! The handler is anything that implements [`ConfigurableErrorHandler`]
//! (`ErrorHandler`, or a test's mock). Upstream's static `WeakMap` of
//! installed loggers is a map keyed by the handler, whose entries go when
//! the handler is dropped.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Debug/ErrorHandlerConfigurator.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::Thrown;
use symfony_error_handler::engine::{E_ALL, E_DEPRECATED, E_USER_DEPRECATED};
use symfony_error_handler::error_handler::{
    ErrorHandler, Levels, Logger, LoggerEntry, LoggerSpec, same_logger,
};

/// The methods of `ErrorHandler` the configurator calls.
pub trait ConfigurableErrorHandler {
    /// `setDefaultLogger($logger, $levels, false)`.
    ///
    /// # Errors
    ///
    /// What `setLoggers()` throws.
    fn set_default_logger(&self, logger: &Logger, levels: Levels) -> Result<(), Thrown>;

    /// `setLoggers($loggers)`: the previous loggers.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` of an unknown error type.
    fn set_loggers(&self, loggers: Vec<(i64, LoggerSpec)>) -> Result<Vec<LoggerEntry>, Thrown>;

    /// `screamAt($levels)`.
    fn scream_at(&self, levels: i64);

    /// `scopeAt($levels, $replace)`.
    fn scope_at(&self, levels: i64, replace: bool);

    /// `throwAt($levels, true)`.
    fn throw_at(&self, levels: i64);

    /// The handler as the key of upstream's `WeakMap`; `None` keeps no
    /// installed loggers.
    fn weak_key(&self) -> Option<Weak<dyn Any + Send + Sync>>;
}

#[expect(
    clippy::use_self,
    reason = "the handler as `Arc<dyn Any>`, not as `Self`"
)]
impl ConfigurableErrorHandler for Arc<ErrorHandler> {
    fn set_default_logger(&self, logger: &Logger, levels: Levels) -> Result<(), Thrown> {
        ErrorHandler::set_default_logger(self, logger, levels, false)
    }

    fn set_loggers(&self, loggers: Vec<(i64, LoggerSpec)>) -> Result<Vec<LoggerEntry>, Thrown> {
        ErrorHandler::set_loggers(self, loggers)
    }

    fn scream_at(&self, levels: i64) {
        ErrorHandler::scream_at(self, levels, false);
    }

    fn scope_at(&self, levels: i64, replace: bool) {
        ErrorHandler::scope_at(self, levels, replace);
    }

    fn throw_at(&self, levels: i64) {
        ErrorHandler::throw_at(self, levels, true);
    }

    fn weak_key(&self) -> Option<Weak<dyn Any + Send + Sync>> {
        let handler: Arc<dyn Any + Send + Sync> = Arc::<ErrorHandler>::clone(self);
        Some(Arc::downgrade(&handler))
    }
}

/// `self::$installedLoggers`: each handler's installed loggers by type.
type InstalledLoggers = Vec<(Weak<dyn Any + Send + Sync>, Vec<(i64, Logger)>)>;

static INSTALLED_LOGGERS: Mutex<InstalledLoggers> = Mutex::new(Vec::new());

fn installed_loggers() -> std::sync::MutexGuard<'static, InstalledLoggers> {
    let mut installed = INSTALLED_LOGGERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    installed.retain(|(handler, _)| handler.strong_count() > 0);
    installed
}

/// `ErrorHandlerConfigurator`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct ErrorHandlerConfigurator {
    state: Mutex<State>,
    throw_at: Option<i64>,
    scream: bool,
    scope: bool,
}

struct State {
    logger: Option<Logger>,
    deprecation_logger: Option<Logger>,
    levels: Option<Levels>,
}

impl std::fmt::Debug for ErrorHandlerConfigurator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrorHandlerConfigurator")
            .field("throw_at", &self.throw_at)
            .field("scream", &self.scream)
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

impl ErrorHandlerConfigurator {
    /// `new ErrorHandlerConfigurator($logger, $levels, $throwAt, $scream,
    /// $scope, $deprecationLogger)`: `levels` `None` is `E_ALL`;
    /// `throw_at` `None` keeps the handler's thrown errors.
    #[must_use]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's constructor arguments"
    )]
    pub fn new(
        logger: Option<Logger>,
        levels: Option<Levels>,
        throw_at: Option<i64>,
        scream: bool,
        scope: bool,
        deprecation_logger: Option<Logger>,
    ) -> Self {
        Self {
            state: Mutex::new(State {
                logger,
                deprecation_logger,
                levels: Some(levels.unwrap_or(Levels::Mask(E_ALL))),
            }),
            throw_at,
            scream,
            scope,
        }
    }

    /// `new ErrorHandlerConfigurator($logger)`: the defaults (`E_ALL`,
    /// thrown at `E_ALL`, scream and scope on).
    #[must_use]
    pub fn with_logger(logger: Option<Logger>) -> Self {
        Self::new(logger, None, Some(E_ALL), true, true, None)
    }

    /// `configure($handler)`.
    ///
    /// # Errors
    ///
    /// What the handler's `setLoggers()` throws.
    pub fn configure(&self, handler: &dyn ConfigurableErrorHandler) -> Result<(), Thrown> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.logger.is_some() || state.deprecation_logger.is_some() {
            let levels = state.levels.clone().unwrap_or(Levels::Mask(E_ALL));
            Self::set_default_loggers(&state, &levels, handler)?;
            let levels = match &levels {
                Levels::Map(map) => map.iter().fold(0, |levels, (r#type, _)| levels | r#type),
                Levels::Mask(mask) => *mask,
            };

            if self.scream {
                handler.scream_at(levels);
            }
            if self.scope {
                handler.scope_at(levels & !E_USER_DEPRECATED & !E_DEPRECATED, false);
            } else {
                handler.scope_at(0, true);
            }
            state.logger = None;
            state.deprecation_logger = None;
            state.levels = None;
        }
        if let Some(throw_at) = self.throw_at {
            handler.throw_at(throw_at);
        }
        Ok(())
    }

    fn set_default_loggers(
        state: &State,
        levels: &Levels,
        handler: &dyn ConfigurableErrorHandler,
    ) -> Result<(), Thrown> {
        // Release the loggers that the configurator of a previous container installed
        let key = handler.weak_key();
        let previous: Vec<(i64, Logger)> = key
            .as_ref()
            .and_then(|key| {
                installed_loggers()
                    .iter()
                    .find(|(handler, _)| handler.ptr_eq(key))
                    .map(|(_, loggers)| loggers.clone())
            })
            .unwrap_or_default();
        let mut released = Vec::new();
        for entry in handler.set_loggers(Vec::new())? {
            let installed = previous
                .iter()
                .find(|(t, _)| *t == entry.r#type)
                .map(|(_, l)| l);
            if entry.logger.is_some() && same_logger(entry.logger.as_ref(), installed) {
                released.push((
                    entry.r#type,
                    LoggerSpec {
                        logger: None,
                        level: None,
                    },
                ));
            }
        }
        if !released.is_empty() {
            handler.set_loggers(released)?;
        }

        let deprecated = |t: i64| t == E_DEPRECATED || t == E_USER_DEPRECATED;
        let (deprecated_only, without_deprecated) = match levels {
            Levels::Map(map) => (
                Levels::Map(
                    map.iter()
                        .filter(|(t, _)| deprecated(*t))
                        .copied()
                        .collect(),
                ),
                Levels::Map(
                    map.iter()
                        .filter(|(t, _)| !deprecated(*t))
                        .copied()
                        .collect(),
                ),
            ),
            Levels::Mask(mask) => (
                Levels::Mask(mask & (E_DEPRECATED | E_USER_DEPRECATED)),
                Levels::Mask(mask & !E_DEPRECATED & !E_USER_DEPRECATED),
            ),
        };
        let truthy = |levels: &Levels| match levels {
            Levels::Map(map) => !map.is_empty(),
            Levels::Mask(mask) => *mask != 0,
        };

        let default_logger_levels = if let Some(deprecation_logger) = &state.deprecation_logger
            && truthy(&deprecated_only)
        {
            handler.set_default_logger(deprecation_logger, deprecated_only)?;
            without_deprecated
        } else {
            levels.clone()
        };

        if let Some(logger) = &state.logger
            && truthy(&default_logger_levels)
        {
            handler.set_default_logger(logger, default_logger_levels)?;
        }

        let mut installed = Vec::new();
        for entry in handler.set_loggers(Vec::new())? {
            if let Some(logger) = &entry.logger
                && (same_logger(Some(logger), state.logger.as_ref())
                    || same_logger(Some(logger), state.deprecation_logger.as_ref()))
            {
                installed.push((entry.r#type, Arc::clone(logger)));
            }
        }
        if let Some(key) = key {
            let mut map = installed_loggers();
            map.retain(|(handler, _)| !handler.ptr_eq(&key));
            map.push((key, installed));
        }
        Ok(())
    }
}

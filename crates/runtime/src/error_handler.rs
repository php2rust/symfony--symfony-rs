//! Port of Symfony\Component\Runtime\Internal\BasicErrorHandler.php and
//! SymfonyErrorHandler.php: the error handlers a runtime registers.
//!
//! PHP's error functions are `symfony-error-handler`'s
//! [`engine`](symfony_error_handler::engine). The ini settings they write
//! (`display_errors`, `zend.assertions`, `assert.*`) have no counterpart:
//! a converted application has no PHP assertions and writes no errors to
//! its output.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime Internal/BasicErrorHandler.php Internal/SymfonyErrorHandler.php

use std::sync::Arc;

use symfony_error_handler::debug_class_loader::DebugClassLoader;
use symfony_error_handler::engine::{
    self, E_ALL, E_COMPILE_ERROR, E_CORE_ERROR, E_DEPRECATED, E_ERROR, E_PARSE,
    E_RECOVERABLE_ERROR, E_USER_DEPRECATED, E_USER_ERROR, ErrorCallable,
};
use symfony_error_handler::{BufferingLogger, ErrorHandler, error};

/// `BasicErrorHandler`: deprecations are ignored, errors that
/// `error_reporting()` includes are thrown as `\ErrorException`.
#[derive(Debug, Default, Clone, Copy)]
pub struct BasicErrorHandler;

impl BasicErrorHandler {
    /// `BasicErrorHandler::register($debug)`.
    pub fn register(_debug: bool) {
        engine::set_error_reporting(E_ALL & !E_DEPRECATED & !E_USER_DEPRECATED);
        let handler = Arc::new(Self);
        engine::set_error_handler(
            Some(ErrorCallable::method(
                &handler,
                "__invoke",
                Arc::new(|r#type, message: &[u8], file: &[u8], line| {
                    Self::invoke(r#type, message, file, line)
                }),
            )),
            E_ALL,
        );
    }

    /// `__invoke($type, $message, $file, $line)`.
    pub fn invoke(
        r#type: i64,
        message: &[u8],
        file: &[u8],
        line: i64,
    ) -> Result<bool, php2rs_compatibility_tools::value::Thrown> {
        if (E_DEPRECATED | E_USER_DEPRECATED) & r#type != 0 {
            return Ok(true);
        }
        let fatal =
            E_ERROR | E_RECOVERABLE_ERROR | E_PARSE | E_CORE_ERROR | E_COMPILE_ERROR | E_USER_ERROR;
        if (engine::error_reporting() | fatal) & r#type != 0 {
            return Err(error::error_exception(message, 0, r#type, file, line));
        }
        Ok(false)
    }
}

/// `SymfonyErrorHandler`: `ErrorHandler` with a `BufferingLogger`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SymfonyErrorHandler;

impl SymfonyErrorHandler {
    /// `SymfonyErrorHandler::register($debug)`.
    pub fn register(debug: bool) {
        engine::set_error_reporting(E_ALL & !E_DEPRECATED & !E_USER_DEPRECATED);
        if debug {
            DebugClassLoader::enable(None);
        }
        ErrorHandler::register(
            Some(ErrorHandler::new(
                Some(Arc::new(BufferingLogger::new())),
                debug,
            )),
            true,
        );
    }
}

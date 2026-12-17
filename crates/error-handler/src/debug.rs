//! Port of Symfony\Component\ErrorHandler\Debug.php: registers all the
//! debug tools.
//!
//! The ini settings `Debug::enable()` writes (`display_errors`,
//! `zend.assertions`, `assert.*`) have no counterpart: a converted
//! application has no PHP assertions and writes no errors to its output.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler Debug.php

use std::sync::Arc;

use crate::buffering_logger::BufferingLogger;
use crate::debug_class_loader::DebugClassLoader;
use crate::engine::{self, E_ALL, E_DEPRECATED, E_USER_DEPRECATED};
use crate::error_handler::ErrorHandler;

/// `Debug`.
#[derive(Debug, Default, Clone, Copy)]
pub struct Debug;

impl Debug {
    /// `Debug::enable()`.
    pub fn enable() -> Arc<ErrorHandler> {
        engine::set_error_reporting(E_ALL & !E_DEPRECATED & !E_USER_DEPRECATED);
        DebugClassLoader::enable(None);
        ErrorHandler::register(
            Some(ErrorHandler::new(
                Some(Arc::new(BufferingLogger::new())),
                true,
            )),
            true,
        )
    }
}

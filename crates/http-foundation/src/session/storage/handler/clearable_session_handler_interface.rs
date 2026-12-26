//! Port of Symfony\Component\HttpFoundation\Session\Storage\Handler\ClearableSessionHandlerInterface.php:
//! a handler that can remove all its sessions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/ClearableSessionHandlerInterface.php

use std::sync::Arc;

use super::{HandlerResult, SessionHandlerInterface};
use crate::exception::{Class, Error};

/// `ClearableSessionHandlerInterface`.
pub trait ClearableSessionHandlerInterface {
    /// `clear()`: removes all sessions from the storage.
    fn clear(&self) -> HandlerResult<()>;
}

/// `clear()` of the handler that another handler wraps, or the
/// `\LogicException` for one that is not clearable.
pub(super) fn clear_inner(handler: &dyn SessionHandlerInterface) -> HandlerResult<()> {
    match handler.as_clearable() {
        Some(clearable) => clearable.clear(),
        None => Err(Arc::new(Error::new(
            Class::PhpLogic,
            format!(
                "The session handler \"{}\" does not support clearing all sessions.",
                handler.class()
            ),
        ))),
    }
}

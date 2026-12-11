//! Port of Symfony\Component\Messenger\Middleware\StackMiddleware.php: the
//! stack the bus gives to each middleware, and the middleware at its end.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/StackMiddleware.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use super::{Middleware, MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::Result;

type MiddlewareIterator = Box<dyn Iterator<Item = Middleware> + Send>;

/// `MiddlewareStack`: the middleware taken from the iterator so far,
/// shared by the clones of a stack.
#[derive(Default)]
struct MiddlewareStack {
    iterator: Option<MiddlewareIterator>,
    stack: Vec<Middleware>,
}

impl MiddlewareStack {
    fn next(&mut self, offset: usize) -> Option<Middleware> {
        if let Some(middleware) = self.stack.get(offset) {
            return Some(Arc::clone(middleware));
        }
        let iterator = self.iterator.as_mut()?;
        let Some(next) = iterator.next() else {
            self.iterator = None;
            return None;
        };
        self.stack.push(Arc::clone(&next));
        Some(next)
    }
}

/// `StackMiddleware`.
pub struct StackMiddleware {
    stack: Arc<Mutex<MiddlewareStack>>,
    offset: Mutex<usize>,
}

impl fmt::Debug for StackMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StackMiddleware").finish_non_exhaustive()
    }
}

impl Default for StackMiddleware {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Clone for StackMiddleware {
    fn clone(&self) -> Self {
        Self {
            stack: Arc::clone(&self.stack),
            offset: Mutex::new(*self.offset.lock().unwrap_or_else(PoisonError::into_inner)),
        }
    }
}

impl StackMiddleware {
    /// `new StackMiddleware($middlewareIterator)` for an iterator whose
    /// current middleware the caller already took: `next()` moves on
    /// first, as PHP's `\Iterator` does.
    pub fn new(iterator: Option<Box<dyn Iterator<Item = Middleware> + Send>>) -> Self {
        Self {
            stack: Arc::new(Mutex::new(MiddlewareStack {
                iterator,
                stack: Vec::new(),
            })),
            offset: Mutex::new(0),
        }
    }

    /// `new StackMiddleware($middleware)`: a stack of one middleware.
    pub fn of(middleware: Middleware) -> Self {
        Self {
            stack: Arc::new(Mutex::new(MiddlewareStack {
                iterator: None,
                stack: vec![middleware],
            })),
            offset: Mutex::new(0),
        }
    }

    /// `new StackMiddleware([...])` for an array. PHP wraps it in a
    /// generator that has not started, and the first `next()` both starts
    /// it and moves on: the first middleware is never returned (checked
    /// with PHP 8.4.27).
    pub fn from_list(middleware: Vec<Middleware>) -> Self {
        Self::new(Some(Box::new(middleware.into_iter().skip(1))))
    }
}

impl StackInterface for StackMiddleware {
    fn next(&self) -> Middleware {
        let mut offset = self.offset.lock().unwrap_or_else(PoisonError::into_inner);
        let next = self
            .stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .next(*offset);
        if let Some(next) = next {
            *offset += 1;
            return next;
        }
        // `return $this`: a copy at this offset (taking the lock again).
        drop(offset);
        Arc::new(self.clone())
    }

    fn fork(&self) -> Box<dyn StackInterface> {
        Box::new(self.clone())
    }
}

impl MiddlewareInterface for StackMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\StackMiddleware".to_owned()
    }

    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        Ok(envelope)
    }
}

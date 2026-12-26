//! The middleware of `Symfony\Component\Messenger\Middleware`: each
//! handles an envelope and calls the next one through the stack.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/MiddlewareInterface.php Middleware/StackInterface.php

use std::sync::Arc;

use crate::Envelope;
use crate::exception::Result;

mod add_default_stamps_middleware;
mod chain_middleware;
mod decode_failed_message_middleware;
#[cfg(feature = "lock")]
mod deduplicate_middleware;
mod dispatch_after_current_bus_middleware;
mod dispatch_on_failure_middleware;
mod flow_context_middleware;
mod handle_message_middleware;
mod inbox_middleware;
mod logging_middleware;
mod reject_redelivered_message_middleware;
#[cfg(feature = "routing")]
mod router_context_middleware;
mod send_message_middleware;
mod simple;
mod stack_middleware;
mod traceable_middleware;
#[cfg(feature = "validator")]
mod validation_middleware;

pub use add_default_stamps_middleware::AddDefaultStampsMiddleware;
pub use chain_middleware::ChainMiddleware;
pub use decode_failed_message_middleware::DecodeFailedMessageMiddleware;
pub(crate) use decode_failed_message_middleware::decoding_failure;
#[cfg(feature = "lock")]
pub use deduplicate_middleware::DeduplicateMiddleware;
pub use dispatch_after_current_bus_middleware::DispatchAfterCurrentBusMiddleware;
pub use dispatch_on_failure_middleware::DispatchOnFailureMiddleware;
pub(crate) use flow_context_middleware::random_id;
pub use flow_context_middleware::{FlowContextMiddleware, GenerateId};
pub use handle_message_middleware::HandleMessageMiddleware;
pub use inbox_middleware::InboxMiddleware;
pub use logging_middleware::{LoggingMiddleware, MemoryResolver};
pub use reject_redelivered_message_middleware::RejectRedeliveredMessageMiddleware;
#[cfg(feature = "routing")]
pub use router_context_middleware::RouterContextMiddleware;
pub use send_message_middleware::SendMessageMiddleware;
pub use simple::{
    Activated, ActivationMiddleware, AddBusNameStampMiddleware, FailedMessageProcessingMiddleware,
};
pub use stack_middleware::StackMiddleware;
pub use traceable_middleware::{StopwatchInterface, TraceableMiddleware, TraceableStack};
#[cfg(feature = "validator")]
pub use validation_middleware::ValidationMiddleware;

/// `MiddlewareInterface`.
pub trait MiddlewareInterface: Send + Sync {
    /// `handle($envelope, $stack)`.
    ///
    /// # Errors
    ///
    /// What the middleware or the next ones throw.
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope>;

    /// `get_debug_type($middleware)`: the class, or an anonymous class
    /// for a middleware that names none.
    fn debug_type(&self) -> String {
        ANONYMOUS_MIDDLEWARE.to_owned()
    }
}

/// `get_debug_type()` of an anonymous `MiddlewareInterface` class.
pub const ANONYMOUS_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\MiddlewareInterface@anonymous";

/// A shared middleware.
pub type Middleware = Arc<dyn MiddlewareInterface>;

/// `StackInterface`.
pub trait StackInterface: Send + Sync {
    /// `next()`: the next middleware, or one that returns the envelope
    /// when there is none.
    fn next(&self) -> Middleware;

    /// `clone $stack`: a stack at the same position that moves on its
    /// own.
    fn fork(&self) -> Box<dyn StackInterface>;
}

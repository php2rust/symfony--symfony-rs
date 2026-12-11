//! The exceptions of `Symfony\Component\Messenger\Exception`.
//!
//! Every error of this crate is a [`Throwable`]: what a handler throws
//! goes through the bus unchanged, as in PHP. Messenger's own classes are
//! [`MessengerException`] (one struct, its class an
//! [`ExceptionClass`]) and the two that wrap other exceptions,
//! [`HandlerFailedException`] and [`DelayedMessageHandlingException`].
//!
//! Upstream: none

mod messenger_exception;
mod throwable;
mod wrapped;

pub use messenger_exception::{ExceptionClass, MessengerException};
pub use throwable::{
    Throwable, ThrowableError, ThrowableInterface, builtin_is_a, downcast, from_dispatcher_error,
    thrown,
};
pub use wrapped::{
    DelayedMessageHandlingException, HandlerFailedException, WrappedExceptions, WrappedList,
    envelope_of, wrapped_exceptions,
};

/// `Result<T, \Throwable>`.
pub type Result<T> = std::result::Result<T, Throwable>;

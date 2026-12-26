//! Message handlers: how the bus finds and calls them.
//!
//! Upstream: none

pub mod acknowledger;
pub mod batch_handler;
pub mod handler_descriptor;
pub mod handlers_locator;
pub mod redispatch_message_handler;

pub use acknowledger::{AckDeferFlushFn, AckFn, Acknowledger, acknowledger_of};
pub use batch_handler::{BatchHandler, BatchHandlerInterface, BatchProcess, Job, ShouldFlush};
pub use handler_descriptor::{HandlerDescriptor, HandlerFn, StampParameter};
pub use handlers_locator::{HandlersLocator, HandlersLocatorInterface, MessageClass};

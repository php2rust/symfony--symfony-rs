//! The middleware of the bridge (symfony/amazon-sqs-messenger's
//! `Middleware` namespace).
//!
//! Upstream: none

pub mod add_fifo_stamp_middleware;

pub use add_fifo_stamp_middleware::AddFifoStampMiddleware;

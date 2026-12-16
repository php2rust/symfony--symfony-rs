//! The streams of the SMTP transports (`Transport\Smtp\Stream`).
//!
//! Upstream: none

pub mod abstract_stream;
pub mod process_stream;
pub mod socket_stream;
pub mod tls;

pub use abstract_stream::{AbstractStream, Stream, StreamIo, replace};
pub use process_stream::ProcessStream;
pub use socket_stream::SocketStream;

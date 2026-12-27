//! Port of symfony/threads-notifier: the Threads chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod threads_options;
pub mod threads_transport;
pub mod threads_transport_factory;

pub use threads_options::ThreadsOptions;
pub use threads_transport::ThreadsTransport;
pub use threads_transport_factory::ThreadsTransportFactory;

//! Port of symfony/matrix-notifier: the `Matrix` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod matrix_options;
pub mod matrix_transport;
pub mod matrix_transport_factory;

pub use matrix_options::MatrixOptions;
pub use matrix_transport::MatrixTransport;
pub use matrix_transport_factory::MatrixTransportFactory;

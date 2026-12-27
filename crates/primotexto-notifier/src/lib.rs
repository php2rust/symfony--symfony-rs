//! Port of symfony/primotexto-notifier: the Primotexto SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod primotexto_error_code;
pub mod primotexto_options;
pub mod primotexto_transport;
pub mod primotexto_transport_factory;

pub use primotexto_error_code::PrimotextoErrorCode;
pub use primotexto_options::PrimotextoOptions;
pub use primotexto_transport::PrimotextoTransport;
pub use primotexto_transport_factory::PrimotextoTransportFactory;

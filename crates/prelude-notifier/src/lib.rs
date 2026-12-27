//! Port of symfony/prelude-notifier: the Prelude SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod prelude_options;
pub mod prelude_transport;
pub mod prelude_transport_factory;

pub use prelude_options::PreludeOptions;
pub use prelude_transport::PreludeTransport;
pub use prelude_transport_factory::PreludeTransportFactory;

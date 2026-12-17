//! Port of symfony/isendpro-notifier: the `iSendPro` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod isendpro_transport;
pub mod isendpro_transport_factory;

pub use isendpro_transport::IsendproTransport;
pub use isendpro_transport_factory::IsendproTransportFactory;

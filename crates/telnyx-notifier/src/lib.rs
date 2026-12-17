//! Port of symfony/telnyx-notifier: the `Telnyx` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod telnyx_transport;
pub mod telnyx_transport_factory;

pub use telnyx_transport::TelnyxTransport;
pub use telnyx_transport_factory::TelnyxTransportFactory;

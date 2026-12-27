//! Port of symfony/twilio-notifier: the `Twilio` SMS transport and webhook.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod twilio_options;
pub mod twilio_transport;
pub mod twilio_transport_factory;
pub mod webhook;

pub use twilio_options::TwilioOptions;
pub use twilio_transport::TwilioTransport;
pub use twilio_transport_factory::TwilioTransportFactory;

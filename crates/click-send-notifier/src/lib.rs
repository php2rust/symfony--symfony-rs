//! Port of symfony/click-send-notifier: the `ClickSend` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod click_send_options;
pub mod click_send_transport;
pub mod click_send_transport_factory;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;

pub use click_send_options::ClickSendOptions;
pub use click_send_transport::ClickSendTransport;
pub use click_send_transport_factory::ClickSendTransportFactory;

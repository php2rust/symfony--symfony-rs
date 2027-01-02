//! The Mailgun transports and their factory.
//!
//! Upstream: none

mod mailgun_api_transport;
mod mailgun_headers_trait;
mod mailgun_http_transport;
mod mailgun_smtp_transport;
mod mailgun_transport_factory;

pub use mailgun_api_transport::MailgunApiTransport;
pub use mailgun_headers_trait::{add_mailgun_headers, add_tracking_headers};
pub use mailgun_http_transport::MailgunHttpTransport;
pub use mailgun_smtp_transport::MailgunSmtpTransport;
pub use mailgun_transport_factory::MailgunTransportFactory;

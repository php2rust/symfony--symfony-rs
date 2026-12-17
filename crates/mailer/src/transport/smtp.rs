//! The SMTP transports (`Transport\Smtp`).
//!
//! Upstream: none

pub mod auth;
pub mod esmtp_transport;
pub mod esmtp_transport_factory;
pub mod smtp_transport;
pub mod stream;

pub use esmtp_transport::{EsmtpClient, EsmtpTransport, SharedAuthenticator};
pub use esmtp_transport_factory::EsmtpTransportFactory;
pub use smtp_transport::{CommandHook, MessageIdParser, SmtpTransport};

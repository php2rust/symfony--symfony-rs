//! `Symfony\Component\Mailer\Bridge\Amazon\Transport`.
//!
//! Upstream: none

pub mod ses_api_async_aws_transport;
pub mod ses_http_async_aws_transport;
pub mod ses_smtp_transport;
pub mod ses_transport_factory;

pub use ses_api_async_aws_transport::SesApiAsyncAwsTransport;
pub use ses_http_async_aws_transport::SesHttpAsyncAwsTransport;
pub use ses_smtp_transport::SesSmtpTransport;
pub use ses_transport_factory::SesTransportFactory;

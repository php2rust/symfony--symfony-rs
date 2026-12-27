//! Port of symfony/amazon-sns-notifier: the Amazon SNS transport of
//! symfony/notifier, on the Rust port of async-aws/sns.
//!
//! Upstream: none

pub mod amazon_sns_options;
pub mod amazon_sns_transport;
pub mod amazon_sns_transport_factory;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;

pub use amazon_sns_options::AmazonSnsOptions;
pub use amazon_sns_transport::{AmazonSnsTransport, SnsApi};
pub use amazon_sns_transport_factory::AmazonSnsTransportFactory;

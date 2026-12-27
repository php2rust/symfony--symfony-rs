//! Port of symfony/slack-notifier: the `Slack` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod block;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod slack_options;
pub mod slack_sent_message;
pub mod slack_transport;
pub mod slack_transport_factory;
pub mod update_message_slack_options;

pub use slack_options::SlackOptions;
pub use slack_sent_message::SlackSentMessage;
pub use slack_transport::SlackTransport;
pub use slack_transport_factory::SlackTransportFactory;
pub use update_message_slack_options::UpdateMessageSlackOptions;

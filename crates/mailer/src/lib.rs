//! Port of the symfony/mailer component: envelopes, sent messages, the
//! mailer events, the transports (null, round-robin, failover, routing by
//! `X-Transport`), DSNs and the `Mailer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "console")]
pub mod command;
#[cfg(feature = "data-collector")]
pub mod data_collector;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod envelope;
pub mod event;
pub mod event_listener;
pub mod exception;
pub mod header;
pub mod mailer;
#[cfg(feature = "messenger")]
pub mod messenger;
#[cfg(feature = "dependency-injection")]
pub mod objects;
pub mod remote_template;
pub mod remote_template_email;
pub mod sent_message;
pub mod shared;
pub mod test;
pub mod transport;
pub mod transport_factory;

pub use envelope::Envelope;
pub use exception::{Error, Result};
pub use mailer::{Mailer, MailerInterface};
pub use remote_template::RemoteTemplate;
pub use remote_template_email::{RemoteTemplateEmail, RemoteTemplateEmailExt};
pub use sent_message::SentMessage;
pub use shared::{EnvelopeRef, SharedMessage};
pub use transport_factory::Transport;

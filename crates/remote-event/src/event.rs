//! The `RemoteEvent` subclasses of mailer and SMS providers.
//!
//! Upstream: none

pub mod mailer;
pub mod sms;

pub use mailer::{AbstractMailerEvent, MailerDeliveryEvent, MailerEngagementEvent};
pub use sms::SmsEvent;

//! Port of the symfony/notifier component: notifications sent through
//! channels (chat, SMS, e-mail, browser, push, desktop) to transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod bus;
pub mod channel;
pub mod chatter;
#[cfg(feature = "data-collector")]
pub mod data_collector;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod event;
pub mod event_listener;
pub mod exception;
pub mod flash_message;
pub mod message;
#[cfg(feature = "messenger")]
pub mod messenger;
pub mod notification;
pub mod notifier;
pub mod recipient;
pub mod test;
pub mod transport;
pub mod transport_factory;

pub use chatter::{Chatter, Texter};
pub use exception::{Error, Result};
pub use notification::{Notification, SharedNotification};
pub use notifier::{Notifier, NotifierInterface};
pub use transport_factory::Transport;

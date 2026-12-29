//! Port of jolicode/jolinotif 3.4.2: a notification on the desktop, shown by
//! a program of the operating system.
//!
//! These parts are not here:
//!
//! - `LibNotifyDriver`, which calls the C library libnotify. The program
//!   `notify-send` is a part of the same project;
//! - the programs that the PHP package contains (`snoretoast-x86.exe` and
//!   `notifu.exe`). A `snoretoast` that is installed is used. `notifu` is for
//!   Windows 7, where Rust programs do not run;
//! - icons in a PHAR file.
//!
//! `JoliNotif` source copyright (c) 2015 Loïck Piera; distributed under MIT.
//!
//! Upstream: none

mod cli_driver;
mod default_notifier;
mod notification;
mod system;

pub use cli_driver::{CliDriver, Program};
pub use default_notifier::{DefaultDrivers, DefaultNotifier};
pub use notification::Notification;
pub use system::OperatingSystem;

/// `interface NotifierInterface`.
pub trait NotifierInterface: Send + Sync {
    /// `send($notification)`: whether the notification was sent.
    ///
    /// # Errors
    ///
    /// `InvalidNotificationException`, and the exceptions of the process.
    fn send(&self, notification: &Notification) -> Result<bool, Error>;
}

/// `DriverInterface::PRIORITY_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Priority(pub i64);

impl Priority {
    /// `DriverInterface::PRIORITY_LOW`.
    pub const LOW: Self = Self(0);
    /// `DriverInterface::PRIORITY_MEDIUM`.
    pub const MEDIUM: Self = Self(50);
    /// `DriverInterface::PRIORITY_HIGH`.
    pub const HIGH: Self = Self(100);
}

/// `interface DriverInterface`: one way to show a notification.
pub trait DriverInterface: std::fmt::Debug + Send + Sync {
    /// The class, which the notifier writes to the log.
    fn class(&self) -> &str;

    /// `isSupported()`.
    fn is_supported(&self) -> bool;

    /// `getPriority()`.
    fn get_priority(&self) -> Priority;

    /// `send($notification)`.
    ///
    /// # Errors
    ///
    /// `InvalidNotificationException`, and the exceptions of the process.
    fn send(&self, notification: &Notification) -> Result<bool, Error>;
}

/// What a notifier throws.
#[derive(Debug, Clone)]
pub enum Error {
    /// `InvalidNotificationException`.
    InvalidNotification(String),
    /// An exception of symfony/process.
    Process(symfony_process::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidNotification(message) => f.write_str(message),
            Self::Process(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidNotification(_) => None,
            Self::Process(error) => Some(error),
        }
    }
}

impl From<symfony_process::Error> for Error {
    fn from(error: symfony_process::Error) -> Self {
        Self::Process(error)
    }
}

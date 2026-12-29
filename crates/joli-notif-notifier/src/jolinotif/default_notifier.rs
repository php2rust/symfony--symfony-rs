//! Port of Joli\JoliNotif\DefaultNotifier.
//!
//! Upstream: none

use std::sync::{Arc, OnceLock};

use psr_log::{LoggerInterface, NullLogger};

use super::{
    CliDriver, DriverInterface, Error, Notification, NotifierInterface, OperatingSystem, Program,
};

/// A driver that the notifier can share.
type SharedDriver = Arc<dyn DriverInterface>;

/// `class DefaultNotifier`: sends with the supported driver of the highest
/// priority.
pub struct DefaultNotifier {
    logger: Arc<dyn LoggerInterface>,
    additional_drivers: Vec<SharedDriver>,
    default_drivers: DefaultDrivers,
    driver: OnceLock<Option<SharedDriver>>,
}

/// `$useOnlyAdditionalDrivers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultDrivers {
    /// `false`: used when no additional driver is supported.
    Use,
    /// `true`.
    Ignore,
}

impl std::fmt::Debug for DefaultNotifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DefaultNotifier")
            .field("additional_drivers", &self.additional_drivers)
            .field("default_drivers", &self.default_drivers)
            .field("driver", &self.driver)
            .finish_non_exhaustive()
    }
}

impl Default for DefaultNotifier {
    fn default() -> Self {
        Self::new(None, Vec::new(), DefaultDrivers::Use)
    }
}

impl DefaultNotifier {
    /// `new DefaultNotifier($logger, $additionalDrivers,
    /// $useOnlyAdditionalDrivers)`.
    #[must_use]
    pub fn new(
        logger: Option<Arc<dyn LoggerInterface>>,
        additional_drivers: Vec<SharedDriver>,
        default_drivers: DefaultDrivers,
    ) -> Self {
        Self {
            logger: logger.unwrap_or_else(|| Arc::new(NullLogger)),
            additional_drivers,
            default_drivers,
            driver: OnceLock::new(),
        }
    }

    /// `getDriver()`: the driver, looked for one time.
    pub fn get_driver(&self) -> Option<&SharedDriver> {
        self.driver
            .get_or_init(|| {
                if !self.additional_drivers.is_empty() {
                    let driver = self.find_best_driver(&self.additional_drivers);
                    if driver.is_some() || self.default_drivers == DefaultDrivers::Ignore {
                        return driver;
                    }
                }
                self.find_best_driver(&self.get_default_drivers())
            })
            .as_ref()
    }

    /// The first of the supported drivers with the highest priority.
    fn find_best_driver(&self, drivers: &[SharedDriver]) -> Option<SharedDriver> {
        let mut best: Option<&SharedDriver> = None;
        for driver in drivers {
            if driver.is_supported()
                && best.is_none_or(|best| best.get_priority() < driver.get_priority())
            {
                best = Some(driver);
            }
        }
        let message = best.map_or_else(
            || "Could not find any suitable driver.".to_owned(),
            |best| format!("Selected {} as best driver.", best.class()),
        );
        self.logger.debug(&message, Vec::new());
        best.cloned()
    }

    fn get_default_drivers(&self) -> Vec<SharedDriver> {
        let system = OperatingSystem::current();
        let programs: &[Program] = match system {
            OperatingSystem::MacOs | OperatingSystem::Unix => &[
                Program::GrowlNotify,
                Program::TerminalNotifier,
                Program::AppleScript,
                Program::KDialog,
                Program::NotifySend,
            ],
            OperatingSystem::Windows | OperatingSystem::WindowsSubsystemForLinux => {
                &[Program::PowerShell, Program::SnoreToast]
            }
        };
        programs
            .iter()
            .map(|program| -> SharedDriver {
                Arc::new(CliDriver::new(*program, system, Arc::clone(&self.logger)))
            })
            .collect()
    }
}

impl NotifierInterface for DefaultNotifier {
    fn send(&self, notification: &Notification) -> Result<bool, Error> {
        self.get_driver().map_or_else(
            || {
                self.logger.warning(
                    "No driver available to display a notification on your system.",
                    Vec::new(),
                );
                Ok(false)
            },
            |driver| driver.send(notification),
        )
    }
}

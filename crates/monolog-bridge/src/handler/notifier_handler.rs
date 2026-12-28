//! Port of Symfony\Bridge\Monolog\Handler\NotifierHandler.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Handler/NotifierHandler.php

use std::sync::Arc;

use monolog::handler::{AbstractHandler, HandlerInterface};
use monolog::{Level, LevelSpec, LogRecord};
use php2rs_compatibility_tools::value::{Key, Thrown, Value};
use symfony_notifier::notification::{Notification, NotificationException};
use symfony_notifier::notifier::{ADMIN_RECIPIENTS_PROVIDER_INTERFACE, NotifierInterface};
use symfony_notifier::recipient::SharedRecipient;

/// `Symfony\Bridge\Monolog\Handler\NotifierHandler`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Handler\\NotifierHandler";

/// `NotifierHandler`: the highest record of a batch as a notification to
/// the notifier's admin recipients.
pub struct NotifierHandler {
    base: AbstractHandler,
    notifier: Arc<dyn NotifierInterface>,
}

impl std::fmt::Debug for NotifierHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotifierHandler")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl NotifierHandler {
    /// `new NotifierHandler($notifier, $level, $bubble)`.
    ///
    /// # Errors
    ///
    /// `Psr\Log\InvalidArgumentException` for an unknown level.
    pub fn new(
        notifier: Arc<dyn NotifierInterface>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            notifier,
        })
    }

    /// `new NotifierHandler($notifier)`.
    pub fn with_notifier(notifier: Arc<dyn NotifierInterface>) -> Self {
        Self {
            base: AbstractHandler::with_level(Level::Error, true),
            notifier,
        }
    }

    fn notify(&self, records: &[LogRecord]) -> Result<(), Thrown> {
        let Some(record) = Self::get_highest_record(records) else {
            return Ok(());
        };
        let notification = match record.context.get(&Key::from("exception")) {
            Some(Value::Object(exception)) if exception.instance_of("Throwable") => {
                let message = exception
                    .call_method("getMessage", &[])
                    .transpose()?
                    .and_then(|message| message.to_php_string())
                    .map_or_default(|message| {
                        String::from_utf8_lossy(message.as_bytes()).into_owned()
                    });
                Notification::from_throwable(
                    NotificationException {
                        class: exception.class().to_owned(),
                        message,
                    },
                    &[],
                )
            }
            _ => Notification::new(&record.message, &[]),
        };
        notification.importance_from_log_level_name(record.level.get_name());

        self.notifier
            .send(&Arc::new(notification), &self.get_admin_recipients())
            .map_err(|e| Thrown::new(e.class_name(), e.message(), 0))
    }

    /// `getAdminRecipients()`.
    fn get_admin_recipients(&self) -> Vec<SharedRecipient> {
        if let Some(provider) = self.notifier.as_admin_recipients_provider() {
            return provider.get_admin_recipients();
        }
        let Some(recipients) = self.notifier.get_admin_recipients() else {
            return Vec::new();
        };
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/notifier",
            b"8.2",
            format!(
                "Declaring \"getAdminRecipients()\" on \"{}\" without implementing \"{ADMIN_RECIPIENTS_PROVIDER_INTERFACE}\" is deprecated.",
                self.notifier.class_name()
            )
            .as_bytes(),
        );
        recipients
    }

    /// `getHighestRecord($records)`: the first record of the highest level.
    fn get_highest_record(records: &[LogRecord]) -> Option<&LogRecord> {
        let mut highest_record: Option<&LogRecord> = None;
        for record in records {
            if highest_record.is_none_or(|highest| highest.level.is_lower_than(record.level)) {
                highest_record = Some(record);
            }
        }
        highest_record
    }
}

impl HandlerInterface for NotifierHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if !self.is_handling(&record) {
            return Ok(false);
        }

        self.notify(std::slice::from_ref(&record))?;

        Ok(!self.base.get_bubble())
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let records: Vec<LogRecord> = records
            .into_iter()
            .filter(|record| self.is_handling(record))
            .collect();
        if !records.is_empty() {
            self.notify(&records)?;
        }
        Ok(())
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }
}

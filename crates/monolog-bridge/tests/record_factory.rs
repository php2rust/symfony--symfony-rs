//! Port of Symfony\Bridge\Monolog\Tests\RecordFactory.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/RecordFactory.php

use monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord};
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::PhpArray;

/// `RecordFactory::create()`'s arguments, with its defaults.
pub struct RecordFactory {
    /// `$level`: `'warning'`.
    pub level: Level,
    /// `$message`: `'test'`.
    pub message: String,
    /// `$channel`: `'test'`.
    pub channel: String,
    /// `$context`: empty.
    pub context: PhpArray,
    /// `$datetime`: `new \DateTimeImmutable()`.
    pub datetime: Option<&'static str>,
    /// `$extra`: empty.
    pub extra: PhpArray,
}

impl Default for RecordFactory {
    fn default() -> Self {
        Self {
            level: Level::Warning,
            message: "test".to_owned(),
            channel: "test".to_owned(),
            context: PhpArray::new(),
            datetime: None,
            extra: PhpArray::new(),
        }
    }
}

impl RecordFactory {
    /// `RecordFactory::create(...)`.
    pub fn create(self) -> LogRecord {
        let date = match self.datetime {
            Some(text) => DateTimeImmutable::new(text, None).unwrap(),
            None => DateTimeImmutable::now(),
        };
        LogRecord::new(
            JsonSerializableDateTimeImmutable::from_date(true, date),
            self.channel,
            self.level,
            self.message,
            self.context,
        )
        .with_extra(self.extra)
    }
}

/// `RecordFactory::create()`.
pub fn create() -> LogRecord {
    RecordFactory::default().create()
}

/// `RecordFactory::create($level)`.
pub fn create_level(level: Level) -> LogRecord {
    RecordFactory {
        level,
        ..RecordFactory::default()
    }
    .create()
}

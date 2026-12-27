//! `UseRecord`: replays the HTTP exchanges of a test from a HAR file,
//! failing on a miss.
//!
//! PHP reads the attribute from the test class; here the caller gives it
//! to [`RecorderSubscriber::notify`](crate::extension::RecorderSubscriber::notify).
//!
//! Upstream: symfony/phpunit-bridge Attribute/UseRecord.php

/// `#[UseRecord]`.
///
/// The value of the `SYMFONY_HTTP_RECORDER` env var changes what it does:
/// "record" rewrites the files of the tests that run, "missing" replays
/// them and records only what they do not contain yet, "passthrough" makes
/// real requests without touching the files.
///
/// Relative paths start from the directory of the test, or from the
/// subscriber's directory when it is set:
///
/// - `None`: `ClassName/methodName.har`, or
///   `ClassName/methodName@dataSetName.har` with a data provider;
///   `Namespace/ClassName/methodName.har` in the subscriber's directory
/// - `my_record.har`: relative to the directory of the test, or to the
///   subscriber's directory
/// - `/path/to/my.har`: absolute
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UseRecord {
    pub record: Option<Vec<u8>>,
}

impl UseRecord {
    /// `new UseRecord($record)`.
    pub fn new(record: impl Into<Vec<u8>>) -> Self {
        Self {
            record: Some(record.into()),
        }
    }
}

//! `RecorderSubscriber`: starts the recording session of each test that
//! has `#[UseRecord]`.
//!
//! PHPUnit sends upstream's subscriber an event before each test and takes
//! its warnings. Here the caller, a test or its set-up function, calls
//! [`notify`](RecorderSubscriber::notify) with the test and its attributes
//! and [`report_misses`](RecorderSubscriber::report_misses) at its end, and
//! gives the function that takes the warnings.
//!
//! Upstream: symfony/phpunit-bridge Extension/RecorderSubscriber.php

use symfony_http_client::recorder::RecorderMode;

use crate::attribute::UseRecord;
use crate::http_recorder::HttpRecorder;

/// `PHPUnit\Event\Code\TestMethod`, as far as the subscriber reads it.
#[derive(Debug, Clone, Default)]
pub struct TestMethod {
    /// `className()`.
    pub class_name: String,
    /// `methodName()`.
    pub method_name: String,
    /// `file()`.
    pub file: Vec<u8>,
    /// `testData()->dataFromDataProvider()->dataSetName()`.
    pub data_set_name: Option<Vec<u8>>,
}

impl TestMethod {
    /// `id()`.
    fn id(&self) -> Vec<u8> {
        let mut id = format!("{}::{}", self.class_name, self.method_name).into_bytes();
        if let Some(name) = &self.data_set_name {
            id.push(b'#');
            id.extend_from_slice(name);
        }
        id
    }
}

/// Takes the warnings that PHPUnit shows.
type Emitter = Box<dyn Fn(&[u8])>;

/// `RecorderSubscriber`.
pub struct RecorderSubscriber {
    directory: Option<Vec<u8>>,
    mode: RecorderMode,
    current_test: Option<Vec<u8>>,
    warn: Emitter,
}

impl RecorderSubscriber {
    /// `new RecorderSubscriber($reader, $directory, $recorder)`: the
    /// directory recordings are resolved against, instead of the directory
    /// of each test, and the value of the `SYMFONY_HTTP_RECORDER` env var
    /// (empty when it is not set). `warn` takes the warnings that PHPUnit
    /// shows.
    pub fn new(directory: Option<Vec<u8>>, recorder: &str, warn: impl Fn(&[u8]) + 'static) -> Self {
        let mode = if recorder.is_empty() {
            Some(RecorderMode::Replay)
        } else {
            RecorderMode::try_from_value(recorder)
        };
        if mode.is_none() {
            // an invalid value must not reach the network
            let expected = RecorderMode::CASES.map(RecorderMode::value).join("\", \"");
            warn(
                format!("Invalid value \"{recorder}\" for the SYMFONY_HTTP_RECORDER env var, expected one of \"{expected}\": HTTP calls are replayed.")
                    .as_bytes(),
            );
        }

        Self {
            directory,
            mode: mode.unwrap_or(RecorderMode::Replay),
            current_test: None,
            warn: Box::new(warn),
        }
    }

    /// `RecorderSubscriber::isAbsolutePath($path)`.
    pub fn is_absolute_path(path: &[u8]) -> bool {
        match path {
            [b'/' | b'\\', ..] => true,
            [drive, b':', b'\\' | b'/', ..] => drive.is_ascii_alphabetic(),
            _ => false,
        }
    }

    /// `RecorderSubscriber::resolveRecordPath($record, $testDir,
    /// $className, $methodName, $dataSetName, $directory)`.
    pub fn resolve_record_path(
        record: Option<&[u8]>,
        test_dir: &[u8],
        class_name: &str,
        method_name: &str,
        data_set_name: Option<&[u8]>,
        directory: Option<&[u8]>,
    ) -> Vec<u8> {
        let base = directory.unwrap_or(test_dir);

        if let Some(record) = record.filter(|record| !record.is_empty()) {
            return if Self::is_absolute_path(record) {
                record.to_vec()
            } else {
                [base, b"/", record].concat()
            };
        }

        let mut method_name = method_name.as_bytes().to_vec();
        if let Some(name) = data_set_name {
            method_name.push(b'@');
            replace_unsafe_characters(name, &mut method_name);
        }

        // a shared directory mirrors the namespace of the test, so that test
        // classes of the same name do not collide
        let class_name = if directory.is_some() {
            class_name.replace('\\', "/")
        } else {
            class_name
                .rsplit('\\')
                .next()
                .unwrap_or_default()
                .to_owned()
        };

        [
            base,
            b"/",
            class_name.as_bytes(),
            b"/",
            &method_name,
            b".har",
        ]
        .concat()
    }

    /// `notify($event)`: the test starts. `attributes` are the
    /// `#[UseRecord]` attributes of its class, then the ones of its method.
    pub fn notify(&mut self, test: &TestMethod, attributes: &[UseRecord]) {
        self.report_misses();
        HttpRecorder::reset();

        // the method-level attribute, when present, takes precedence over the
        // class-level one
        let Some(attribute) = attributes.last() else {
            return;
        };

        self.current_test = Some(test.id());
        HttpRecorder::configure(
            self.mode,
            Self::resolve_record_path(
                attribute.record.as_deref(),
                &php2rs_compatibility_tools::value::path::dirname(&test.file),
                &test.class_name,
                &test.method_name,
                test.data_set_name.as_deref(),
                self.directory.as_deref(),
            ),
        );
    }

    /// `reportMisses()`: reports the requests of the last test that had no
    /// recorded response, even when the tested code caught the exception.
    pub fn report_misses(&mut self) {
        let misses = HttpRecorder::get_misses();
        let test = self.current_test.take().unwrap_or_default();
        if misses.is_empty() {
            return;
        }

        let them: &[u8] = if misses.len() == 1 { b"it" } else { b"them" };
        (self.warn)(
            &[
                b"No recorded response for ",
                misses.join(b", ".as_slice()).as_slice(),
                b" in \"",
                &test,
                b"\": run the test with SYMFONY_HTTP_RECORDER=missing to record ",
                them,
                b".",
            ]
            .concat(),
        );
    }
}

/// `preg_replace('/[^\w.-]++/', '_', $name)`, onto `to`.
fn replace_unsafe_characters(name: &[u8], to: &mut Vec<u8>) {
    let mut replaced = false;
    for &byte in name {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-') {
            to.push(byte);
            replaced = false;
        } else if !replaced {
            to.push(b'_');
            replaced = true;
        }
    }
}

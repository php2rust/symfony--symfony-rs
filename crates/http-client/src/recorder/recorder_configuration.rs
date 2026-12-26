//! Port of Symfony\Component\HttpClient\Recorder\RecorderConfiguration.php.
//!
//! Upstream: symfony/http-client Recorder/RecorderConfiguration.php

use std::sync::{Mutex, PoisonError};

use crate::recorder::{RecorderConfigurationInterface, RecorderMode};

/// `RecorderConfiguration`: a recording session on one HAR file, for the
/// whole lifetime of the instance. Its default is the passthrough mode.
#[derive(Debug, Default)]
pub struct RecorderConfiguration {
    mode: RecorderMode,
    har_file_path: Vec<u8>,
    consumed_entries: Mutex<Vec<usize>>,
}

impl RecorderConfiguration {
    /// `new RecorderConfiguration($mode, $harFilePath)`.
    pub fn new(mode: RecorderMode, har_file_path: impl Into<Vec<u8>>) -> Self {
        Self {
            mode,
            har_file_path: har_file_path.into(),
            consumed_entries: Mutex::default(),
        }
    }
}

impl RecorderConfigurationInterface for RecorderConfiguration {
    fn get_mode(&self) -> RecorderMode {
        self.mode
    }

    fn get_har_file_path(&self) -> Vec<u8> {
        self.har_file_path.clone()
    }

    fn get_consumed_entries(&self) -> Vec<usize> {
        self.consumed_entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn consume_entry(&self, index: usize) {
        self.consumed_entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(index);
    }

    fn report_miss(&self, _method: &str, _url: &[u8]) {}
}

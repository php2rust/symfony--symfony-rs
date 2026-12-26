//! Port of
//! Symfony\Component\HttpClient\Recorder\RecorderConfigurationInterface.php.
//!
//! Upstream: symfony/http-client Recorder/RecorderConfigurationInterface.php

use crate::recorder::RecorderMode;

/// `RecorderConfigurationInterface`: tells a `RecorderHttpClient` what to
/// do and holds the state of the current recording session.
///
/// It is read on every request, so implementations may change their answers
/// over time (e.g. between two tests). The state belongs to the
/// configuration rather than to the client, so that it survives the client
/// being recreated, like when a kernel reboots between two requests.
pub trait RecorderConfigurationInterface: Send + Sync {
    /// `getMode()`.
    fn get_mode(&self) -> RecorderMode;

    /// `getHarFilePath()`: the absolute path of the HAR file to replay from
    /// or record into.
    fn get_har_file_path(&self) -> Vec<u8>;

    /// `getConsumedEntries()`: indexes of the HAR entries replayed or
    /// recorded during the session, so that repeated requests are served in
    /// order.
    fn get_consumed_entries(&self) -> Vec<usize>;

    /// `consumeEntry($index)`.
    fn consume_entry(&self, index: usize);

    /// `reportMiss($method, $url)`: called when the HAR file has no
    /// response for a request, so that the miss can be reported even when
    /// the calling code catches the exception.
    fn report_miss(&self, method: &str, url: &[u8]);
}

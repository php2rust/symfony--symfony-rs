//! Port of
//! Symfony\Component\HttpClient\Recorder\Redactor\RedactorInterface.php.
//!
//! Upstream: symfony/http-client Recorder/Redactor/RedactorInterface.php

use php2rs_compatibility_tools::value::PhpArray;

/// `RedactorInterface`: strips sensitive data before it is written to (or
/// matched against) a recorded HAR file.
///
/// The same transformation is applied both when recording and when
/// replaying, so a deterministic redaction never breaks request matching.
pub trait RedactorInterface: Send + Sync {
    /// `redactUrl($url)`.
    fn redact_url(&self, url: &[u8]) -> Vec<u8>;

    /// `redactHeaders($headers)`: lists of values by name. Implementations
    /// may also rewrite header values that embed URLs (e.g. `Location`).
    fn redact_headers(&self, headers: &PhpArray) -> PhpArray;

    /// `redactBody($body)`: PHP's `null` body stays `null`, so it is not
    /// given here.
    fn redact_body(&self, body: &[u8]) -> Vec<u8>;
}

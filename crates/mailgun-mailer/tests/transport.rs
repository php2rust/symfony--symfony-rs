//! Tests of the Mailgun transports.
//!
//! Upstream: none

mod mailgun_api_transport_test;
mod mailgun_http_transport_test;
mod mailgun_smtp_transport_test;
mod mailgun_transport_factory_test;

use symfony_mailer::test::api::{at, strings_of};

/// Whether a request header line contains `needle` (upstream reads
/// `$options['headers'][2]`, where the `Authorization` line is with an
/// iterable body; the body here is a string, which adds a
/// `Content-Length` line).
pub fn has_header(options: &php2rs_compatibility_tools::value::PhpArray, needle: &str) -> bool {
    strings_of(at(options, "headers"))
        .iter()
        .any(|line| line.to_lowercase().contains(&needle.to_lowercase()))
}

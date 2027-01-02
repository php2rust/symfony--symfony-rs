//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Transport\MailgunHeadersTrait.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailgun-mailer Transport/MailgunHeadersTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::transport::api_support::string;
use symfony_mime::Result;
use symfony_mime::header::{Header, Headers};

/// What `addMailgunHeaders()` does with one header of the walked copy.
enum Change {
    Tag(String, Vec<u8>),
    Metadata(String, String, Vec<u8>),
}

/// `addTrackingHeaders($headers)` (protected; public here for upstream's
/// `ReflectionMethod` tests): an explicit `X-Mailgun-Track-*` header wins over
/// the generic one.
///
/// # Errors
///
/// When a header cannot be added.
pub fn add_tracking_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
    TrackingHeader::replace_with_native(
        headers,
        ("X-Mailgun-Track-Opens", ["yes", "no"]),
        ("X-Mailgun-Track-Clicks", ["yes", "no"]),
    )
}

/// `addMailgunHeaders($message)` of `trait MailgunHeadersTrait` (private;
/// public here for upstream's `ReflectionMethod` tests): the tags become
/// `X-Mailgun-Tag` headers and the metadata one `X-Mailgun-Variables`
/// JSON header. The trait's `send()` calls it on a clone of a `Message`.
///
/// # Errors
///
/// When a header cannot be added.
pub fn add_mailgun_headers(headers: &mut Headers) -> Result<()> {
    // the generator of all() walks a copy of the headers
    let changes: Vec<Change> = headers
        .all()
        .filter_map(|(name, header)| {
            let value = match header {
                Header::Unstructured(h) => h.get_value().to_vec(),
                _ => Vec::new(),
            };
            if TagHeader::is(header) {
                Some(Change::Tag(name.to_owned(), value))
            } else {
                MetadataHeader::get_key(header)
                    .map(|key| Change::Metadata(name.to_owned(), key.to_owned(), value))
            }
        })
        .collect();

    let mut metadata = PhpArray::new();
    for change in changes {
        match change {
            Change::Tag(name, value) => {
                headers.add_text_header("X-Mailgun-Tag", value)?;
                headers.remove(&name);
            }
            Change::Metadata(name, key, value) => {
                metadata.insert(key.as_str(), string(value));
                headers.remove(&name);
            }
        }
    }

    if !metadata.is_empty() {
        // json_encode($metadata): an array of strings always encodes
        let encoded = json::encode(&Value::Array(metadata), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        headers.add_text_header("X-Mailgun-Variables", encoded)?;
    }

    Ok(())
}

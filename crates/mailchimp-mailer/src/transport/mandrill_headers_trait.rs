//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Transport\MandrillHeadersTrait.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailchimp-mailer Transport/MandrillHeadersTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::transport::api_support::string;
use symfony_mime::Result;
use symfony_mime::header::{Header, Headers};

/// What `addMandrillHeaders()` does with one header of the walked copy.
enum Change {
    Tag(String, Vec<u8>),
    Metadata(String, String, Vec<u8>),
}

/// `addTrackingHeaders($headers)` of the trait (protected; public here for
/// upstream's `ReflectionMethod` tests): the tracking header becomes an
/// `X-MC-Track` header.
///
/// # Errors
///
/// When a header cannot be added.
pub fn add_tracking_headers(headers: &mut Headers) -> Result<()> {
    if let Some(tracking) = TrackingHeader::from_headers(headers) {
        // an explicit X-MC-Track header wins over the generic one, and a header with
        // both flags null asks for the account defaults, which need no header at all
        let aspects = [
            ("opens", tracking.get_opens()),
            ("clicks", tracking.get_clicks()),
        ];
        if aspects.iter().any(|(_, flag)| flag.is_some()) && !headers.has("X-MC-Track") {
            let enabled_aspects: Vec<&str> = aspects
                .iter()
                .filter(|(_, flag)| *flag == Some(true))
                .map(|(aspect, _)| *aspect)
                .collect();

            // X-MC-Track only lists the aspects to enable; Mandrill disables tracking for any
            // other value, so "none" is used deliberately when no aspect is explicitly enabled.
            let value = if enabled_aspects.is_empty() {
                "none".to_owned()
            } else {
                enabled_aspects.join(",")
            };
            headers.add_text_header("X-MC-Track", value)?;
        }
        headers.remove(TrackingHeader::NAME);
    }

    Ok(())
}

/// `addMandrillHeaders($message)` of `trait MandrillHeadersTrait`
/// (private; public here for upstream's `ReflectionMethod` tests): the
/// tags become one `X-MC-Tags` header and the metadata one
/// `X-MC-Metadata` JSON header. The trait's `send()` calls it on a clone
/// of a `Message`.
///
/// # Errors
///
/// When a header cannot be added.
pub fn add_mandrill_headers(headers: &mut Headers) -> Result<()> {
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
    let mut tags = Vec::new();
    for change in changes {
        match change {
            Change::Tag(name, value) => {
                tags.push(value);
                headers.remove(&name);
            }
            Change::Metadata(name, key, value) => {
                metadata.insert(key.as_str(), string(value));
                headers.remove(&name);
            }
        }
    }

    if !tags.is_empty() {
        headers.add_text_header("X-MC-Tags", tags.join(&b","[..]))?;
    }

    if !metadata.is_empty() {
        // json_encode($metadata): an array of strings always encodes
        let encoded = json::encode(&Value::Array(metadata), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        headers.add_text_header("X-MC-Metadata", encoded)?;
    }

    Ok(())
}

//! Port of Symfony\Component\Mime\Crypto\DkimSigner.
//!
//! The key is loaded and the header hash signed as OpenSSL does
//! (`openssl_pkey_get_private()`, `openssl_sign()` with SHA-256), with the
//! `rsa` and `sha2` crates ([`super::pkcs7`]); the canonicalization and
//! the body hash are upstream's own code.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/DkimSigner.php

use php2rs_compatibility_tools::value::base64;
use rsa::PrivateKey as RsaPrivateKey;
use sha2::{Digest, Sha256};

use super::{DkimOptions, MessageRef, pkcs7};
use crate::address::trim;
use crate::exception::{Class, Error, Result};
use crate::header::{Header, UnstructuredHeader};
use crate::message::Message;
use crate::part::Part;

/// `DkimSigner`: adds a `DKIM-Signature` header (RFC 6376).
pub struct DkimSigner {
    key: RsaPrivateKey,
    domain_name: String,
    selector: String,
    default_options: DkimOptions,
}

impl std::fmt::Debug for DkimSigner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DkimSigner")
            .field("domain_name", &self.domain_name)
            .field("selector", &self.selector)
            .field("default_options", &self.default_options)
            .finish_non_exhaustive()
    }
}

fn hash_error(error: &str) -> Error {
    Error::new(Class::Runtime, format!("Unable to sign DKIM hash: {error}"))
}

impl DkimSigner {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Crypto\\DkimSigner";
    pub const CANON_SIMPLE: &'static str = "simple";
    pub const CANON_RELAXED: &'static str = "relaxed";
    pub const ALGO_SHA256: &'static str = "rsa-sha256";
    /// RFC 8463.
    pub const ALGO_ED25519: &'static str = "ed25519-sha256";

    /// `new DkimSigner($pk, $domainName, $selector, $defaultOptions,
    /// $passphrase)`: `$pk` is the private key in PEM format, or the path
    /// of a file holding it, prefixed with `file://`.
    pub fn new(
        pk: &str,
        domain_name: &str,
        selector: &str,
        default_options: &DkimOptions,
        passphrase: &str,
    ) -> Result<Self> {
        let pem = match pk.strip_prefix("file://") {
            Some(path) => std::fs::read(path).ok(),
            None => Some(pk.as_bytes().to_vec()),
        };
        let key = match pem {
            Some(pem) => pkcs7::private_key_from_pem(&pem, passphrase.as_bytes()),
            // fopen() fails before OpenSSL queues an error.
            None => Err(String::new()),
        }
        .map_err(|error| {
            Error::new(
                Class::InvalidArgument,
                format!("Unable to load DKIM private key: {error}"),
            )
        })?;
        let defaults = DkimOptions {
            algorithm: Some(Self::ALGO_SHA256.to_owned()),
            signature_expiration_delay: Some(0),
            body_max_length: Some(i64::MAX),
            body_show_length: Some(false),
            header_canon: Some(Self::CANON_RELAXED.to_owned()),
            body_canon: Some(Self::CANON_RELAXED.to_owned()),
            headers_to_ignore: Some(Vec::new()),
        };
        Ok(Self {
            key,
            domain_name: domain_name.to_owned(),
            selector: selector.to_owned(),
            default_options: default_options.or(&defaults),
        })
    }

    /// `sign($message, $options)`: a new `Message` with the prepared
    /// headers, a `DKIM-Signature` header and the same body.
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    pub fn sign<'a>(
        &self,
        message: impl Into<MessageRef<'a>>,
        options: &DkimOptions,
    ) -> Result<Message> {
        let message = message.into();
        let options = options.or(&self.default_options);
        let algorithm = options.algorithm.unwrap_or_default();
        let header_canon = options.header_canon.unwrap_or_default();
        let body_canon = options.body_canon.unwrap_or_default();
        if algorithm != Self::ALGO_SHA256 && algorithm != Self::ALGO_ED25519 {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("Invalid DKIM signing algorithm \"{algorithm}\"."),
            ));
        }
        let mut headers_to_ignore = vec![
            "return-path".to_owned(),
            "x-transport".to_owned(),
            "x-track".to_owned(),
        ];
        headers_to_ignore.extend(
            options
                .headers_to_ignore
                .unwrap_or_default()
                .iter()
                .map(|name| name.to_ascii_lowercase()),
        );
        headers_to_ignore.retain(|name| name != "from");

        let mut signed_header_names = Vec::new();
        let mut header_canon_data = Vec::new();
        let mut headers = message.get_prepared_headers()?;
        let Some(body) = message.get_body()? else {
            return Err(Error::new(
                Class::PhpError,
                "Call to a member function getPreparedHeaders() on null",
            ));
        };
        for headers_to_sign in [&headers, &body.get_prepared_headers()?] {
            for (_, header) in headers_to_sign.all() {
                if headers_to_ignore.contains(&header.get_name().to_ascii_lowercase()) {
                    continue;
                }
                if !header.get_body_as_string()?.is_empty() {
                    header_canon_data
                        .extend(canonicalize_header(&header.to_string()?, &header_canon));
                    signed_header_names.push(header.get_name().to_owned());
                }
            }
        }

        // one more time than they occur, so that adding one breaks the signature (RFC 6376, section 8.15)
        for name in [
            "Content-Type",
            "Content-Transfer-Encoding",
            "From",
            "Subject",
            "To",
            "Cc",
            "Reply-To",
        ] {
            if !headers_to_ignore.contains(&name.to_ascii_lowercase()) {
                signed_header_names.push(name.to_owned());
            }
        }

        let (body_hash, body_length) = hash_body(
            &body,
            &body_canon,
            options.body_max_length.unwrap_or(i64::MAX),
        )?;

        let t = crate::php::clock_time();
        let mut params: Vec<(&str, String)> = vec![
            ("v", "1".to_owned()),
            ("q", "dns/txt".to_owned()),
            ("a", algorithm.clone()),
            ("bh", base64::encode(&body_hash)),
            ("d", self.domain_name.clone()),
            ("h", signed_header_names.join(": ")),
            ("i", format!("@{}", self.domain_name)),
            ("s", self.selector.clone()),
            ("t", t.to_string()),
            ("c", format!("{header_canon}/{body_canon}")),
        ];
        if options.body_show_length.unwrap_or(false) {
            params.push(("l", body_length.to_string()));
        }
        let delay = options.signature_expiration_delay.unwrap_or(0);
        if delay != 0 {
            params.push(("x", t.wrapping_add(delay).to_string()));
        }

        let mut value = Vec::new();
        for (k, v) in &params {
            value.extend_from_slice(format!("{k}={v}; ").as_bytes());
        }
        let value = trim(&value).to_vec();

        let mut header = UnstructuredHeader::new("DKIM-Signature", &value)?;
        let mut string = header.to_string()?;
        string.extend_from_slice(b"\r\n b=");
        let canon = canonicalize_header(&string, &header_canon);
        header_canon_data.extend_from_slice(rtrim(&canon));

        if algorithm != Self::ALGO_SHA256 {
            return Err(Error::new(
                Class::SplRuntime,
                format!(
                    "The \"{}\" DKIM signing algorithm is not supported yet.",
                    Self::ALGO_ED25519
                ),
            ));
        }
        let signature =
            pkcs7::sign_sha256(&self.key, &header_canon_data).map_err(|e| hash_error(&e))?;

        let mut full = value;
        full.extend_from_slice(b" b=");
        full.extend_from_slice(trim(&chunk_split(
            base64::encode(&signature).as_bytes(),
            73,
            b" ",
        )));
        header.set_value(full);
        headers.add(Header::from(header))?;

        Ok(Message::new(Some(headers), Some(body)))
    }
}

/// `rtrim()`.
fn rtrim(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|b| !b" \t\n\r\0\x0b".contains(b))
        .map_or(0, |i| i + 1);
    &bytes[..end]
}

/// `chunk_split($body, $length, $end)`: `$end` after every `$length`
/// bytes, and after the last chunk.
fn chunk_split(body: &[u8], length: usize, end: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + body.len() / length * end.len() + end.len());
    for chunk in body.chunks(length) {
        out.extend_from_slice(chunk);
        out.extend_from_slice(end);
    }
    out
}

/// `canonicalizeHeader()`.
fn canonicalize_header(header: &[u8], header_canon: &str) -> Vec<u8> {
    if header_canon != DkimSigner::CANON_RELAXED {
        let mut out = header.to_vec();
        out.extend_from_slice(b"\r\n");
        return out;
    }
    let colon = header.iter().position(|&b| b == b':');
    let (name, rest) = match colon {
        Some(i) => (&header[..i], &header[i + 1..]),
        // explode() gives one element: $exploded[1] is null, which
        // str_replace() reads as ''.
        None => (header, &[][..]),
    };
    let mut out = trim(name).to_ascii_lowercase();
    out.push(b':');

    // str_replace("\r\n", '', ...)
    let mut value = Vec::with_capacity(rest.len());
    let mut i = 0;
    while i < rest.len() {
        if rest[i] == b'\r' && rest.get(i + 1) == Some(&b'\n') {
            i += 2;
        } else {
            value.push(rest[i]);
            i += 1;
        }
    }
    // preg_replace("/[ \t]+/", ' ', ...).
    let mut collapsed = Vec::with_capacity(value.len());
    let mut i = 0;
    while i < value.len() {
        let run = value[i..]
            .iter()
            .take_while(|b| **b == b' ' || **b == b'\t')
            .count();
        if run == 0 {
            collapsed.push(value[i]);
            i += 1;
        } else {
            collapsed.push(b' ');
            i += run;
        }
    }
    out.extend_from_slice(trim(&collapsed));
    out.extend_from_slice(b"\r\n");
    out
}

/// `hashBody()`: the SHA-256 of the canonical body and its length.
fn hash_body(body: &Part, body_canon: &str, max_length: i64) -> Result<(Vec<u8>, i64)> {
    let mut hasher = Sha256::new();
    let relaxed = body_canon == DkimSigner::CANON_RELAXED;
    let mut current_line_empty = true;
    let mut empty_counter = 0usize;
    let mut is_space_sequence = false;
    let mut length: i64 = 0;
    for chunk in body.body_to_iterable()? {
        let mut canon = Vec::with_capacity(chunk.len());
        for &c in &chunk {
            match c {
                b'\r' => {}
                b'\n' => {
                    // previous char is always \r
                    if relaxed {
                        is_space_sequence = false;
                    }
                    if current_line_empty {
                        empty_counter += 1;
                    } else {
                        current_line_empty = true;
                        canon.extend_from_slice(b"\r\n");
                    }
                }
                b' ' | b'\t' if relaxed => is_space_sequence = true,
                _ => {
                    if empty_counter > 0 {
                        canon.extend_from_slice(&b"\r\n".repeat(empty_counter));
                        empty_counter = 0;
                    }
                    if is_space_sequence {
                        canon.push(b' ');
                        is_space_sequence = false;
                    }
                    current_line_empty = false;
                    canon.push(c);
                }
            }
        }
        let canon_length = i64::try_from(canon.len()).unwrap_or(i64::MAX);
        if length.saturating_add(canon_length) >= max_length {
            // substr($canon, 0, $maxLength - $length)
            let keep =
                usize::try_from(max_length.saturating_sub(length).max(0)).unwrap_or(usize::MAX);
            canon.truncate(keep);
            length += i64::try_from(canon.len()).unwrap_or(i64::MAX);
            hasher.update(&canon);
            // nothing after the length limit is part of the hash
            return Ok((hasher.finalize().to_vec(), length));
        }
        length += canon_length;
        hasher.update(&canon);
    }
    // Add trailing Line return if last line is non empty, and for an empty body with the simple canonicalization
    if !current_line_empty || (!relaxed && length == 0) {
        let keep = max_length.saturating_sub(length).clamp(0, 2);
        hasher.update(&b"\r\n"[..usize::try_from(keep).unwrap_or(0)]);
        length += keep;
    }
    Ok((hasher.finalize().to_vec(), length))
}

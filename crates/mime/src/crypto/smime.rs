//! Port of Symfony\Component\Mime\Crypto\SMime: what the S/MIME signer
//! and encrypter share.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/SMime.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;
use symfony_finder::fs;

use crate::address::trim;
use crate::exception::{Class, Error, Result};
use crate::part::SMimePart;

/// `getParametersFromHeader()`'s pattern.
static PARAMETER: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br#"/(?P<name>[a-z-0-9]+)=(?P<value>"[^"]+"|(?:[^\s;]+|$))(?:\s+;)?/i"#).ok()
});

/// `normalizeFilePath()`: `file://` and the real path of an existing file.
pub(crate) fn normalize_file_path(path: &str) -> Result<String> {
    let missing = || Error::new(Class::Runtime, format!("File does not exist: \"{path}\"."));
    if !fs::file_exists(path.as_bytes()) {
        return Err(missing());
    }
    let real = fs::realpath(path.as_bytes()).ok_or_else(missing)?;
    let real = String::from_utf8_lossy(&real).replace('\\', "/");
    Ok(format!("file://{real}"))
}

/// The path of a `file://` name, as ext-openssl opens it.
pub(crate) fn file_path(name: &str) -> &str {
    name.strip_prefix("file://").unwrap_or(name)
}

/// `str_replace("\n", "\r\n", str_replace("\r\n", "\n", $s))`.
fn crlf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + bytes.len() / 32);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            out.extend_from_slice(b"\r\n");
            i += 2;
        } else if bytes[i] == b'\n' {
            out.extend_from_slice(b"\r\n");
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// `convertMessageToSMimePart()`: OpenSSL's S/MIME output as a part with
/// its `Content-Type` parameters; the body is read in chunks of 16,372
/// bytes, each with `\r\n` line ends.
pub(crate) fn convert_message_to_smime_part(
    output: &[u8],
    media_type: &str,
    subtype: &str,
) -> Result<SMimePart> {
    // preg_match('/(\r\n\r\n|\n\n)/'): the first separator of either kind.
    let crlf_end = find(output, b"\r\n\r\n");
    let lf_end = find(output, b"\n\n");
    let (headers_pos_end, separator_len) = match (crlf_end, lf_end) {
        (Some(c), Some(l)) if c <= l => (c, 4),
        (_, Some(l)) => (l, 2),
        (Some(c), None) => (c, 4),
        (None, None) => {
            return Err(Error::new(
                Class::NotPorted,
                "S/MIME output without an end of headers",
            ));
        }
    };
    let headers = get_message_headers(trim(&output[..headers_pos_end]));
    let content_type = headers
        .iter()
        .find(|(name, _)| name == b"content-type")
        .map(|(_, value)| value.clone());
    let Some(content_type) = content_type else {
        return Err(Error::new(
            Class::NotPorted,
            "S/MIME output without a Content-Type header",
        ));
    };
    let body = stream_chunks(&output[headers_pos_end + separator_len..]);
    let parameters = get_parameters_from_header(&content_type)?;
    Ok(SMimePart::from_chunks(
        body,
        media_type,
        subtype,
        parameters.into_iter().map(|(k, v)| (k, Some(v))),
    ))
}

/// `getStreamIterator()`: the output as `fread()` reads it, with CRLF line
/// ends. A CRLF is not split across two chunks, or normalizing each chunk
/// turns it into `\r\r\n`.
fn stream_chunks(output: &[u8]) -> Vec<Vec<u8>> {
    let mut chunks = Vec::with_capacity(output.len() / 16372 + 1);
    let (mut start, mut read) = (0, 0);
    while start < output.len() {
        read = (read + 16372).min(output.len());
        let carry = read < output.len() && output[read - 1] == b'\r';
        let end = read - usize::from(carry);
        chunks.push(crlf(&output[start..end]));
        start = end;
    }
    chunks
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `getMessageHeaders()`: lowercase names and trimmed values, folded
/// lines joined with a space.
fn get_message_headers(header_data: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut headers: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let data = crlf(header_data);
    let mut current: Option<usize> = None;
    for line in data.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        // Empty lines between headers indicate a new mime-entity
        if line.is_empty() {
            break;
        }
        // Handle headers that span multiple lines
        let Some(colon) = line.iter().position(|&b| b == b':') else {
            if let Some((_, value)) = current.and_then(|i| headers.get_mut(i)) {
                value.push(b' ');
                value.extend_from_slice(trim(line));
            }
            continue;
        };
        let name = line[..colon].to_ascii_lowercase();
        let value = trim(&line[colon + 1..]).to_vec();
        if let Some(i) = headers.iter().position(|(n, _)| *n == name) {
            headers[i].1 = value;
            current = Some(i);
        } else {
            headers.push((name, value));
            current = Some(headers.len() - 1);
        }
    }
    headers
}

/// `getParametersFromHeader()`: name and value pairs, quotes trimmed; a
/// later name replaces the value of an earlier one in place.
fn get_parameters_from_header(header: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let Some(pattern) = PARAMETER.as_ref() else {
        return Err(Error::new(Class::NotPorted, "the parameter pattern"));
    };
    let mut params: Vec<(String, Vec<u8>)> = Vec::new();
    let mut offset = 0;
    while offset <= header.len() {
        let groups = pattern
            .captures_from(header, offset)
            .map_err(|e| Error::new(Class::Runtime, e.to_string()))?;
        let Some(groups) = groups else { break };
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        let group = |i: usize| {
            groups
                .get(i)
                .copied()
                .flatten()
                .map_or(&[][..], |(s, e)| &header[s..e])
        };
        let name = String::from_utf8_lossy(group(1)).into_owned();
        // trim($value, '"')
        let value = group(2);
        let first = value.iter().position(|&b| b != b'"').unwrap_or(value.len());
        let last = value
            .iter()
            .rposition(|&b| b != b'"')
            .map_or(first, |i| i + 1);
        let value = value[first..last.max(first)].to_vec();
        match params.iter().position(|(n, _)| *n == name) {
            Some(i) => params[i].1 = value,
            None => params.push((name, value)),
        }
        // a match is never empty: it has a name and "="
        offset = end.max(start + 1);
    }
    Ok(params)
}

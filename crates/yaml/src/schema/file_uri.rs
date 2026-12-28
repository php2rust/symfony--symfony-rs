//! Port of Symfony\Component\Yaml\Schema\FileUri.php: converts between
//! local paths and `file:` URIs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/yaml Schema/FileUri.php

use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::url::{rawurldecode, rawurlencode};

/// `FileUri::fromPath($path)`: a `file://` URI from an absolute path, with
/// forward slashes and percent-encoded path segments.
#[must_use]
pub fn from_path(path: &[u8]) -> PhpString {
    let path: Vec<u8> = path
        .iter()
        .map(|&b| if b == b'\\' { b'/' } else { b })
        .collect();
    // `{^[a-zA-Z]:/}` on Windows
    let drive = if cfg!(windows)
        && matches!(path.as_slice(), [letter, b':', b'/', ..] if letter.is_ascii_alphabetic())
    {
        3
    } else {
        0
    };
    let (drive, segments) = path.split_at(drive);
    let segments: Vec<Vec<u8>> = segments.split(|&b| b == b'/').map(rawurlencode).collect();
    let path = [drive, &segments.join(&b'/')].concat();

    // Windows paths ("C:/...") need an extra leading slash to form "file:///C:/...".
    let slash: &[u8] = if path.starts_with(b"/") { b"" } else { b"/" };
    PhpString::from([b"file://", slash, &path].concat())
}

/// `FileUri::toPath($uri)`: the decoded path of a local `file:` URI,
/// without its query and fragment, or `None` when the URI is on another
/// host.
///
/// The path is the same as `URI.parse($uri).fsPath` of vscode-uri, which
/// yaml-language-server uses, except that it is never a UNC path, since
/// that path would be read from another machine.
#[must_use]
pub fn to_path(uri: &[u8]) -> Option<PhpString> {
    // `{^file:(?://([^/?#]*))?([^?#]*)}i`
    let (scheme, rest) = uri.split_at_checked(5)?;
    if !scheme.eq_ignore_ascii_case(b"file:") {
        return None;
    }
    let until = |text: &[u8], ends: &[u8]| {
        text.iter()
            .position(|b| ends.contains(b))
            .unwrap_or(text.len())
    };
    let (host, rest) = rest
        .strip_prefix(b"//")
        .map_or((&b""[..], rest), |rest| rest.split_at(until(rest, b"/?#")));
    if !host.is_empty() && !host.eq_ignore_ascii_case(b"localhost") {
        return None;
    }
    let path = rawurldecode(&rest[..until(rest, b"?#")]);

    // A relative path is resolved against the root and leading slashes are merged: the path can neither hide a stream wrapper such as "phar://" nor be a UNC path.
    let start = path.iter().position(|&b| b != b'/').unwrap_or(path.len());
    let path = &path[start..];

    // "file:///C:/schema.json" is the Windows path "c:/schema.json", on every platform.
    Some(match path {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => {
            PhpString::from([&[letter.to_ascii_lowercase()], &path[1..]].concat())
        }
        _ => PhpString::from([b"/", path].concat()),
    })
}

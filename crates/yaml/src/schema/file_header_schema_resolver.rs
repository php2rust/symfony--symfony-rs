//! Port of Symfony\Component\Yaml\Schema\FileHeaderSchemaResolver.php:
//! the schema declared in the document header, before any YAML content.
//!
//! The header follows the syntax of yaml-language-server:
//! `# yaml-language-server: $schema=<location>` or `# $schema: <location>`.
//! The `none` location, in any letter case, resolves to [`NONE`] so that
//! the document is not validated. A relative location is resolved against
//! the directory of the file.
//!
//! A location that starts with `http://` or `https://` is kept as is. A
//! local `file:` URI is turned into its decoded path, as
//! yaml-language-server does, unless it has a fragment. Any other location
//! is a path whose percent-encoded characters are decoded, so a space is
//! written `%20`. A `#` after the first character starts a fragment, which
//! ends at the next `#` and is not decoded. A path with a fragment is
//! returned as a `file://` URI, because only a URI can have a fragment.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/yaml Schema/FileHeaderSchemaResolver.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::path::{dirname, from_path};
use php2rs_compatibility_tools::value::url::rawurldecode;
use regex::bytes::Regex;

use super::{NONE, SchemaResolverInterface, file_uri, is_remote};
use crate::inline::regex;

/// `/\R/`, on bytes.
static LINE_BREAK: LazyLock<Regex> = LazyLock::new(|| regex(r"(?-u)\r\n|[\n\x0b\x0c\r\x85]"));
/// `/^#\s+(?:yaml-language-server\s*:|\$schema:)/`
static HEADER: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?-u)^#[\t-\r ]+(?:yaml-language-server[\t-\r ]*:|\$schema:)"));
/// `/\$schema(?:=|:[^\S\r\n]*)(\S+)/`
static LOCATION: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?-u)\$schema(?:=|:[\t\x0b\x0c ]*)([^\t-\r ]+)"));

/// `FileHeaderSchemaResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FileHeaderSchemaResolver;

impl SchemaResolverInterface for FileHeaderSchemaResolver {
    fn resolve(&self, content: &[u8], file: Option<&PhpString>) -> Option<PhpString> {
        let schema = match_header(content)?;

        if schema.eq_ignore_ascii_case(NONE.as_bytes()) {
            return Some(PhpString::from(NONE));
        }

        if is_remote(&schema) {
            return Some(PhpString::from(schema));
        }

        if schema.starts_with(b"file:") {
            // Only a URI can have a fragment.
            let has_fragment = schema
                .iter()
                .position(|&b| b == b'#')
                .is_some_and(|at| at + 1 < schema.len());
            let path = if has_fragment {
                None
            } else {
                file_uri::to_path(&schema)
            };
            return Some(path.unwrap_or_else(|| PhpString::from(schema)));
        }

        // `strpos($schema, '#')`, when it is not the first character
        let (schema, fragment) = match schema.iter().position(|&b| b == b'#') {
            Some(at) if at > 0 => {
                let fragment = schema[at + 1..].split(|&b| b == b'#').next();
                (&schema[..at], fragment.unwrap_or_default())
            }
            _ => (&schema[..], &b""[..]),
        };

        let is_absolute = is_absolute_path(schema);
        let mut schema = rawurldecode(schema);

        if let Some(file) = file
            && !is_absolute
        {
            schema = [dirname(file).as_slice(), b"/", &schema].concat();
        }

        if fragment.is_empty() {
            return Some(PhpString::from(schema));
        }

        // In a path, a "#" decoded from "%23" is part of the file name.
        if !is_absolute_path(&schema) {
            schema = [getcwd().as_slice(), b"/", &schema].concat();
        }
        let uri = file_uri::from_path(&schema);
        Some(PhpString::from([uri.as_bytes(), b"#", fragment].concat()))
    }
}

/// `getcwd()`, `""` when there is none.
pub(crate) fn getcwd() -> Vec<u8> {
    std::env::current_dir().map_or_default(|path| from_path(&path))
}

/// `matchHeader()`: finds the modeline the way yaml-language-server does,
/// in the comments before the first YAML node.
fn match_header(content: &[u8]) -> Option<Vec<u8>> {
    let content = content.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(content);
    let mut in_document = false;

    for mut line in LINE_BREAK.split(content) {
        if !in_document {
            // Directives, such as "%YAML 1.2", can only come before the document start marker.
            if line.starts_with(b"%") {
                continue;
            }

            // `/^---(?=[ \t]|$)/`
            if let Some(rest) = line.strip_prefix(b"---")
                && matches!(rest.first(), None | Some(b' ' | b'\t'))
            {
                in_document = true;
                line = rest;
            }
        }

        let start = line
            .iter()
            .position(|b| !matches!(b, b' ' | b'\t'))
            .unwrap_or(line.len());
        let line = &line[start..];

        if line.is_empty() {
            continue;
        }

        // Stop at the first line that is not a comment: the header only applies at the top of the file.
        if !line.starts_with(b"#") {
            return None;
        }

        if HEADER.is_match(line) {
            return LOCATION.captures(line).map(|captures| captures[1].to_vec());
        }
    }

    None
}

/// `isAbsolutePath()`: the same as `path.isAbsolute()` of Node.js on the
/// current platform, which yaml-language-server calls before decoding the
/// path.
fn is_absolute_path(path: &[u8]) -> bool {
    if cfg!(windows) {
        // `{^(?:[A-Za-z]:)?[/\\]}`
        let rest = match path {
            [letter, b':', rest @ ..] if letter.is_ascii_alphabetic() => rest,
            _ => path,
        };
        return matches!(rest.first(), Some(b'/' | b'\\'));
    }

    path.starts_with(b"/")
}

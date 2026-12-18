//! Handles key sequence parsing for TUI tests.
//!
//! This centralizes the key name to escape sequence mapping used by
//! both the fixture recorder and regression tests.
//!
//! Upstream: symfony/tui Tests/KeySequenceParser.php

use indexmap::IndexMap;

/// Map of human-readable key names to terminal escape sequences.
const KEY_MAP: &[(&str, &[u8])] = &[
    ("<Enter>", b"\r"),
    ("<Return>", b"\r"),
    ("<Escape>", b"\x1b"),
    ("<Esc>", b"\x1b"),
    ("<Tab>", b"\t"),
    ("<Shift+Tab>", b"\x1b[Z"),
    ("<F6>", b"\x1b[17~"),
    ("<Shift+F6>", b"\x1b[17;2~"),
    ("<Backspace>", b"\x7f"),
    ("<Up>", b"\x1b[A"),
    ("<Down>", b"\x1b[B"),
    ("<Right>", b"\x1b[C"),
    ("<Left>", b"\x1b[D"),
    ("<Home>", b"\x1b[H"),
    ("<End>", b"\x1b[F"),
    ("<PageUp>", b"\x1b[5~"),
    ("<PageDown>", b"\x1b[6~"),
    ("<Delete>", b"\x1b[3~"),
    ("<Ctrl+A>", b"\x01"),
    ("<Ctrl+C>", b"\x03"),
    ("<Ctrl+E>", b"\x05"),
    ("<Ctrl+K>", b"\x0b"),
    ("<Ctrl+U>", b"\x15"),
    ("<Ctrl+W>", b"\x17"),
    ("<Ctrl+Y>", b"\x19"),
    ("<Ctrl+->", b"\x1f"),
    ("<Alt+Left>", b"\x1bb"),
    ("<Alt+Right>", b"\x1bf"),
    ("<Alt+Backspace>", b"\x1b\x7f"),
    ("<Alt+D>", b"\x1bd"),
    ("<Shift+Enter>", b"\x1b[27;2;13~"),
];

/// `KeySequenceParser`.
pub struct KeySequenceParser;

impl KeySequenceParser {
    /// Convert human-readable key notation to terminal escape sequences.
    ///
    /// Examples:
    ///   `<Enter>` => "\r"
    ///   `<Down><Down>` => "\x1b[B\x1b[B"
    ///   `hello` => `hello`
    ///   `<Escape><Down>` => "\x1b\x1b[B"
    ///
    /// As PHP's `str_replace()` with arrays: each name in turn is replaced
    /// in the result of the previous ones.
    pub fn parse_keys(keys: &str) -> Vec<u8> {
        KEY_MAP
            .iter()
            .fold(keys.as_bytes().to_vec(), |subject, (name, sequence)| {
                replace(&subject, name.as_bytes(), sequence)
            })
    }

    /// Get all supported key mappings.
    pub fn get_key_map() -> IndexMap<&'static str, &'static [u8]> {
        KEY_MAP.iter().copied().collect()
    }
}

/// `str_replace($search, $replace, $subject)` for one non-empty search.
fn replace(subject: &[u8], search: &[u8], replacement: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while !rest.is_empty() {
        if rest.starts_with(search) {
            result.extend_from_slice(replacement);
            rest = &rest[search.len()..];
        } else {
            result.push(rest[0]);
            rest = &rest[1..];
        }
    }
    result
}

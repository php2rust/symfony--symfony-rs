//! What `finfo` of PHP does, with `pure-magic` (a libmagic in safe Rust) and
//! the rules of the `file` version that PHP contains.
//!
//! The order is that of libmagic: the size of the file, then the tests for
//! an archive, JSON and CSV, then the rules, then the bytes of a text.
//!
//! Upstream: none

mod database;
mod openpgp;
mod text_formats;

use std::borrow::Cow;
use std::fs::File;
use std::sync::LazyLock;

use encoding_rs::{UTF_16BE, UTF_16LE};
use pure_magic::readers::{DataRead, DataReader};
use pure_magic::{Magic, MagicDb};

use crate::database::Rules;

/// libmagic's answer for a file of zero bytes.
const EMPTY: &str = "application/x-empty";
/// libmagic's answer for a file of one byte, which it does not test, and for
/// bytes that it does not know.
const UNKNOWN: &str = "application/octet-stream";
const TEXT: &str = "text/plain";
const TAR: &str = "application/x-tar";
/// How many bytes libmagic reads (`bytes_max`).
const BYTES_MAX: u64 = 7 * 1024 * 1024;

/// The rules, loaded once.
static DATABASE: LazyLock<Option<MagicDb>> = LazyLock::new(|| Rules::open().ok());

/// `(new finfo(FILEINFO_MIME_TYPE))->file($path)`: `None` where PHP gives
/// `false`.
#[must_use]
pub fn mime_type(file: File) -> Option<String> {
    match file.metadata().ok()?.len() {
        0 => Some(EMPTY.to_owned()),
        1 => Some(UNKNOWN.to_owned()),
        _ => guess(DataReader::from_file(file).ok()?),
    }
}

/// `(new finfo(FILEINFO_MIME_TYPE))->buffer($string)`: `None` where PHP
/// gives `false`.
#[must_use]
pub fn buffer_mime_type(string: &[u8]) -> Option<String> {
    match string.len() {
        0 => Some(EMPTY.to_owned()),
        1 => Some(UNKNOWN.to_owned()),
        _ => guess(DataReader::from_slice(string)),
    }
}

fn guess(mut reader: DataReader<'_>) -> Option<String> {
    let db = DATABASE.as_ref()?;
    let bytes = reader.read_range(0..BYTES_MAX).ok()?.to_vec();
    if let Some(mime_type) = text_formats::guess(&bytes) {
        return Some(mime_type.to_owned());
    }
    let magic = db.first_magic(&mut reader, None).ok()?;
    if is_tar(&magic) && is_gentoo_package(&bytes) {
        return Some("application/vnd.gentoo.gpkg".to_owned());
    }
    let text = Text::new(&bytes);
    let found = by_rules(db, &mut reader, &magic)
        // libmagic uses this rule only for a text, `pure-magic` for all UTF-8
        .filter(|mime_type| mime_type != "text/x-php" || text != Text::No)
        .or_else(|| text.mime_type(db));
    Some(found.unwrap_or_else(|| {
        let mime_type = if openpgp::is_key(&bytes) {
            "application/pgp-keys"
        } else {
            UNKNOWN
        };
        mime_type.to_owned()
    }))
}

/// The type that a rule gives. The first `magic` can come from the tests for
/// JSON and CSV that `pure-magic` makes before the rules.
fn by_rules(db: &MagicDb, reader: &mut impl DataRead, magic: &Magic<'_>) -> Option<String> {
    let known = |magic: &Magic<'_>| {
        let mime_type = magic.mime_type();
        // a rule without a type
        let known = !magic.is_default() && mime_type != TEXT && mime_type != UNKNOWN;
        known.then(|| mime_type.to_owned())
    };
    if is_own_test(magic) && !is_tar(magic) {
        let all = db.all_magics(reader).ok()?;
        all.iter().find(|m| !is_own_test(m)).and_then(known)
    } else {
        known(magic)
    }
}

/// What libmagic does with a file when no rule matches its bytes.
#[derive(PartialEq, Eq)]
enum Text<'a> {
    No,
    /// ASCII or UTF-8: the rules are complete.
    Utf8,
    /// Another encoding: libmagic converts the text and uses the rules again.
    Converted(Cow<'a, str>),
    /// NUL characters at the end: the rules are for the text before them.
    /// Without a match, the file is not a text.
    BeforeNuls(&'a str),
}

impl<'a> Text<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        let text = match bytes {
            [0xff, 0xfe, text @ ..] => UTF_16LE.decode_without_bom_handling(text).0,
            [0xfe, 0xff, text @ ..] => UTF_16BE.decode_without_bom_handling(text).0,
            _ => match std::str::from_utf8(bytes) {
                Ok(_) if text_formats::is_text(bytes) => return Self::Utf8,
                Ok(text) => {
                    let text = text.trim_end_matches('\0');
                    return if text_formats::is_text(text.as_bytes()) {
                        Self::BeforeNuls(text)
                    } else {
                        Self::No
                    };
                }
                Err(_) => encoding_rs::mem::decode_latin1(bytes),
            },
        };
        if text_formats::is_text(text.as_bytes()) {
            Self::Converted(text)
        } else {
            Self::No
        }
    }

    fn mime_type(&self, db: &MagicDb) -> Option<String> {
        let by_rules = |text: &str| {
            let mut reader = DataReader::from_slice(text.as_bytes());
            let magic = db.first_magic(&mut reader, None).ok()?;
            by_rules(db, &mut reader, &magic)
        };
        match self {
            Self::No => None,
            Self::Utf8 => Some(TEXT.to_owned()),
            Self::Converted(text) => text_formats::csv(text.as_bytes())
                .map(str::to_owned)
                .or_else(|| by_rules(text))
                .or_else(|| Some(TEXT.to_owned())),
            Self::BeforeNuls(text) => by_rules(text),
        }
    }
}

fn is_own_test(magic: &Magic<'_>) -> bool {
    !magic.is_default() && magic.source() == Some("hardcoded")
}

fn is_tar(magic: &Magic<'_>) -> bool {
    is_own_test(magic) && magic.mime_type() == TAR
}

/// The first file of a Gentoo binary package has the name `…/gpkg-1`.
fn is_gentoo_package(tar: &[u8]) -> bool {
    tar.get(..100).is_some_and(|name| {
        let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
        name[..end].ends_with(b"/gpkg-1")
    })
}

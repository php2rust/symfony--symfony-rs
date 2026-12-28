//! PHP's `mb_detect_encoding($string, $encodings, strict: true)` for
//! `CharsetValidator`. Written from PHP's answers on recorded inputs
//! (`scripts/record.sh validator-mb-detect-encoding`), not from php-src.
//!
//! An encoding is a candidate when the string is valid in it: `ASCII`
//! (bytes below 0x80), `UTF-8` (well-formed UTF-8) and `ISO-8859-1` (any
//! bytes); `7bit` and `8bit` are never detected. With no candidate the
//! answer is `false`; with one, that encoding. Between candidates PHP
//! picks by a score of the decoded text; ported are the cases where the
//! score cannot decide: an ASCII string (all candidates tie, so the first
//! listed one wins) and a single candidate. Other encodings mbstring knows,
//! and a non-ASCII string valid both as UTF-8 and as ISO-8859-1, are
//! refused with an `Unsupported` error (PLAN.md decision 25).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Thrown;

use crate::exception::Error;

/// The encodings to try, as `mb_detect_encoding()`'s second argument.
#[derive(Clone, Copy, Debug)]
pub enum Encodings<'a> {
    /// `null`: `mb_detect_order()`, `ASCII, UTF-8` by default.
    DetectOrder,
    /// An array of names.
    Names(&'a [String]),
    /// A string: a comma-separated list of names.
    List(&'a str),
}

/// The encodings this port detects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ported {
    Ascii,
    Utf8,
    Latin1,
    /// `7bit` and `8bit`: known, never detected.
    Never,
}

impl Ported {
    fn name(self) -> &'static str {
        match self {
            Self::Ascii => "ASCII",
            Self::Utf8 => "UTF-8",
            Self::Latin1 => "ISO-8859-1",
            Self::Never => "",
        }
    }

    fn is_valid(self, string: &[u8]) -> bool {
        match self {
            Self::Ascii => string.is_ascii(),
            Self::Utf8 => std::str::from_utf8(string).is_ok(),
            Self::Latin1 => true,
            Self::Never => false,
        }
    }
}

/// mbstring's encodings and their aliases (`mb_list_encodings()`,
/// `mb_encoding_aliases()`, PHP 8.4.27).
const NAMES: &[(&str, &[&str])] = &[
    ("BASE64", &[]),
    ("UUENCODE", &[]),
    ("HTML-ENTITIES", &["HTML", "html"]),
    ("Quoted-Printable", &["qprint"]),
    ("7bit", &[]),
    ("8bit", &["binary"]),
    ("UCS-4", &["ISO-10646-UCS-4", "UCS4"]),
    ("UCS-4BE", &["byte4be"]),
    ("UCS-4LE", &["byte4le"]),
    ("UCS-2", &["ISO-10646-UCS-2", "UCS2", "UNICODE"]),
    ("UCS-2BE", &["byte2be"]),
    ("UCS-2LE", &["byte2le"]),
    ("UTF-32", &["utf32"]),
    ("UTF-32BE", &[]),
    ("UTF-32LE", &[]),
    ("UTF-16", &["utf16"]),
    ("UTF-16BE", &[]),
    ("UTF-16LE", &[]),
    ("UTF-8", &["utf8"]),
    ("UTF-7", &["utf7"]),
    ("UTF7-IMAP", &["mUTF-7"]),
    (
        "ASCII",
        &[
            "ANSI_X3.4-1968",
            "iso-ir-6",
            "ANSI_X3.4-1986",
            "ISO_646.irv:1991",
            "US-ASCII",
            "ISO646-US",
            "us",
            "IBM367",
            "IBM-367",
            "cp367",
            "csASCII",
        ],
    ),
    ("EUC-JP", &["EUC", "EUC_JP", "eucJP", "x-euc-jp"]),
    ("SJIS", &["x-sjis", "SHIFT-JIS"]),
    ("eucJP-win", &["eucJP-open", "eucJP-ms"]),
    ("EUC-JP-2004", &["EUC_JP-2004"]),
    (
        "SJIS-Mobile#DOCOMO",
        &["SJIS-DOCOMO", "shift_jis-imode", "x-sjis-emoji-docomo"],
    ),
    (
        "SJIS-Mobile#KDDI",
        &["SJIS-KDDI", "shift_jis-kddi", "x-sjis-emoji-kddi"],
    ),
    (
        "SJIS-Mobile#SOFTBANK",
        &[
            "SJIS-SOFTBANK",
            "shift_jis-softbank",
            "x-sjis-emoji-softbank",
        ],
    ),
    ("SJIS-mac", &["MacJapanese", "x-Mac-Japanese"]),
    ("SJIS-2004", &["SJIS2004", "Shift_JIS-2004"]),
    ("UTF-8-Mobile#DOCOMO", &["UTF-8-DOCOMO", "UTF8-DOCOMO"]),
    ("UTF-8-Mobile#KDDI-A", &[]),
    (
        "UTF-8-Mobile#KDDI-B",
        &["UTF-8-Mobile#KDDI", "UTF-8-KDDI", "UTF8-KDDI"],
    ),
    (
        "UTF-8-Mobile#SOFTBANK",
        &["UTF-8-SOFTBANK", "UTF8-SOFTBANK"],
    ),
    ("CP932", &["MS932", "Windows-31J", "MS_Kanji"]),
    ("SJIS-win", &["SJIS-ms", "SJIS-open"]),
    ("CP51932", &["cp51932"]),
    ("JIS", &[]),
    ("ISO-2022-JP", &[]),
    ("ISO-2022-JP-MS", &["ISO2022JPMS"]),
    ("GB18030", &["gb-18030", "gb-18030-2000"]),
    ("GB18030-2022", &[]),
    ("Windows-1252", &["cp1252"]),
    ("Windows-1254", &["CP1254", "CP-1254", "WINDOWS-1254"]),
    ("ISO-8859-1", &["ISO8859-1", "latin1"]),
    ("ISO-8859-2", &["ISO8859-2", "latin2"]),
    ("ISO-8859-3", &["ISO8859-3", "latin3"]),
    ("ISO-8859-4", &["ISO8859-4", "latin4"]),
    ("ISO-8859-5", &["ISO8859-5", "cyrillic"]),
    ("ISO-8859-6", &["ISO8859-6", "arabic"]),
    ("ISO-8859-7", &["ISO8859-7", "greek"]),
    ("ISO-8859-8", &["ISO8859-8", "hebrew"]),
    ("ISO-8859-9", &["ISO8859-9", "latin5"]),
    ("ISO-8859-10", &["ISO8859-10", "latin6"]),
    ("ISO-8859-13", &["ISO8859-13"]),
    ("ISO-8859-14", &["ISO8859-14", "latin8"]),
    ("ISO-8859-15", &["ISO8859-15"]),
    ("ISO-8859-16", &["ISO8859-16"]),
    (
        "EUC-CN",
        &["CN-GB", "EUC_CN", "eucCN", "x-euc-cn", "gb2312"],
    ),
    ("CP936", &["CP-936", "GBK"]),
    ("HZ", &[]),
    ("EUC-TW", &["EUC_TW", "eucTW", "x-euc-tw"]),
    ("BIG-5", &["CN-BIG5", "BIG-FIVE", "BIGFIVE"]),
    ("CP950", &[]),
    ("EUC-KR", &["EUC_KR", "eucKR", "x-euc-kr"]),
    ("UHC", &["CP949"]),
    ("ISO-2022-KR", &[]),
    ("Windows-1251", &["CP1251", "CP-1251", "WINDOWS-1251"]),
    ("CP866", &["CP-866", "IBM866", "IBM-866"]),
    ("KOI8-R", &["KOI8R"]),
    ("KOI8-U", &["KOI8U"]),
    ("ArmSCII-8", &["ArmSCII8", "ARMSCII-8", "ARMSCII8"]),
    ("CP850", &["CP-850", "IBM850", "IBM-850"]),
    ("ISO-2022-JP-2004", &[]),
    ("ISO-2022-JP-MOBILE#KDDI", &["ISO-2022-JP-KDDI"]),
    ("CP50220", &["cp50220raw", "cp50220-raw", "JIS-ms"]),
    ("CP50221", &[]),
    ("CP50222", &[]),
];

fn value_error(message: &str) -> Error {
    Error::php(Thrown::new(
        "ValueError",
        format!("mb_detect_encoding(): Argument #2 ($encodings) {message}"),
        0,
    ))
}

/// The encoding a name stands for: `Ok(None)` for one mbstring knows that is
/// not ported.
fn lookup(name: &str) -> Result<Option<Ported>, Error> {
    let canonical = NAMES
        .iter()
        .find(|(canonical, aliases)| {
            canonical.eq_ignore_ascii_case(name)
                || aliases.iter().any(|alias| alias.eq_ignore_ascii_case(name))
        })
        .map(|(canonical, _)| *canonical)
        .ok_or_else(|| value_error(&format!("contains invalid encoding \"{name}\"")))?;
    Ok(match canonical {
        "ASCII" => Some(Ported::Ascii),
        "UTF-8" => Some(Ported::Utf8),
        "ISO-8859-1" => Some(Ported::Latin1),
        "7bit" | "8bit" => Some(Ported::Never),
        _ => None,
    })
}

fn unsupported(message: &str) -> Error {
    Error::php(Thrown::new(
        "Unsupported",
        format!("mb_detect_encoding(): {message}"),
        0,
    ))
}

/// `mb_detect_encoding($string, $encodings, true)`: the encoding's name, or
/// `None` for PHP's `false`.
pub fn mb_detect_encoding(
    string: &[u8],
    encodings: Encodings<'_>,
) -> Result<Option<&'static str>, Error> {
    let names: Vec<&str> = match encodings {
        Encodings::DetectOrder => vec!["ASCII", "UTF-8"],
        Encodings::Names(names) => names.iter().map(String::as_str).collect(),
        Encodings::List(list) if list.trim().is_empty() => Vec::new(),
        Encodings::List(list) => list.split(',').map(str::trim).collect(),
    };
    if names.is_empty() {
        return Err(value_error("must specify at least one encoding"));
    }

    let mut list = Vec::with_capacity(names.len());
    let mut unported = None;
    for name in names {
        // "auto": the language's detect order, ASCII and UTF-8 for neutral
        if name.eq_ignore_ascii_case("auto") {
            list.extend([Ported::Ascii, Ported::Utf8]);
            continue;
        }
        match lookup(name)? {
            Some(encoding) => list.push(encoding),
            None => unported = unported.or(Some(name)),
        }
    }
    if let Some(name) = unported {
        return Err(unsupported(&format!("detecting \"{name}\" is not ported")));
    }

    let candidates: Vec<Ported> = list
        .into_iter()
        .filter(|encoding| encoding.is_valid(string))
        .collect();
    let Some(&first) = candidates.first() else {
        return Ok(None);
    };
    if string.is_ascii() || candidates.iter().all(|&encoding| encoding == first) {
        return Ok(Some(first.name()));
    }
    Err(unsupported(
        "choosing between UTF-8 and ISO-8859-1 for a non-ASCII string is not ported",
    ))
}

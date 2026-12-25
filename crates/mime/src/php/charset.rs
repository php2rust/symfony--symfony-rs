//! `mb_convert_encoding()` from and to UTF-8, for the charsets that both
//! mbstring and `encoding_rs` have. The names are those of
//! `mb_list_encodings()` and `mb_encoding_aliases()` of PHP 8.4.27.
//!
//! Upstream: none

use encoding_rs::{
    BIG5, EUC_JP, EUC_KR, EncoderResult, Encoding, GB18030, GBK, IBM866, ISO_2022_JP, ISO_8859_2,
    ISO_8859_3, ISO_8859_4, ISO_8859_5, ISO_8859_6, ISO_8859_7, ISO_8859_8, ISO_8859_10,
    ISO_8859_13, ISO_8859_14, ISO_8859_15, ISO_8859_16, KOI8_R, KOI8_U, SHIFT_JIS, UTF_8,
    WINDOWS_1251, WINDOWS_1252, WINDOWS_1254,
};

/// A charset that mbstring knows.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Charset {
    encoding: &'static Encoding,
    difference: Difference,
}

/// How mbstring's charset differs from the one of `encoding_rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Difference {
    None,
    /// The bytes 0x80 to 0x9F are the C1 controls, not characters of the
    /// Windows code page.
    C1,
    /// There is no byte above 0x7F.
    Ascii,
}

/// Mbstring's names, in lower case.
const NAMES: &[(&[&str], &Encoding, Difference)] = &[
    (&["utf-8", "utf8"], UTF_8, Difference::None),
    (
        &[
            "ascii",
            "ansi_x3.4-1968",
            "iso-ir-6",
            "ansi_x3.4-1986",
            "iso_646.irv:1991",
            "us-ascii",
            "iso646-us",
            "us",
            "ibm367",
            "ibm-367",
            "cp367",
            "csascii",
        ],
        UTF_8,
        Difference::Ascii,
    ),
    (
        &["iso-8859-1", "iso8859-1", "latin1"],
        WINDOWS_1252,
        Difference::C1,
    ),
    (
        &["iso-8859-2", "iso8859-2", "latin2"],
        ISO_8859_2,
        Difference::None,
    ),
    (
        &["iso-8859-3", "iso8859-3", "latin3"],
        ISO_8859_3,
        Difference::None,
    ),
    (
        &["iso-8859-4", "iso8859-4", "latin4"],
        ISO_8859_4,
        Difference::None,
    ),
    (
        &["iso-8859-5", "iso8859-5", "cyrillic"],
        ISO_8859_5,
        Difference::None,
    ),
    (
        &["iso-8859-6", "iso8859-6", "arabic"],
        ISO_8859_6,
        Difference::None,
    ),
    (
        &["iso-8859-7", "iso8859-7", "greek"],
        ISO_8859_7,
        Difference::None,
    ),
    (
        &["iso-8859-8", "iso8859-8", "hebrew"],
        ISO_8859_8,
        Difference::None,
    ),
    (
        &["iso-8859-9", "iso8859-9", "latin5"],
        WINDOWS_1254,
        Difference::C1,
    ),
    (
        &["iso-8859-10", "iso8859-10", "latin6"],
        ISO_8859_10,
        Difference::None,
    ),
    (
        &["iso-8859-13", "iso8859-13"],
        ISO_8859_13,
        Difference::None,
    ),
    (
        &["iso-8859-14", "iso8859-14", "latin8"],
        ISO_8859_14,
        Difference::None,
    ),
    (
        &["iso-8859-15", "iso8859-15"],
        ISO_8859_15,
        Difference::None,
    ),
    (
        &["iso-8859-16", "iso8859-16"],
        ISO_8859_16,
        Difference::None,
    ),
    (
        &["windows-1251", "cp1251", "cp-1251"],
        WINDOWS_1251,
        Difference::None,
    ),
    (&["windows-1252", "cp1252"], WINDOWS_1252, Difference::None),
    (
        &["windows-1254", "cp1254", "cp-1254"],
        WINDOWS_1254,
        Difference::None,
    ),
    (
        &["cp866", "cp-866", "ibm866", "ibm-866"],
        IBM866,
        Difference::None,
    ),
    (&["koi8-r", "koi8r"], KOI8_R, Difference::None),
    (&["koi8-u", "koi8u"], KOI8_U, Difference::None),
    (
        &["euc-jp", "euc", "euc_jp", "eucjp", "x-euc-jp"],
        EUC_JP,
        Difference::None,
    ),
    (
        &[
            "sjis",
            "x-sjis",
            "shift-jis",
            "shift_jis",
            "cp932",
            "ms932",
            "windows-31j",
            "ms_kanji",
            "sjis-win",
        ],
        SHIFT_JIS,
        Difference::None,
    ),
    (&["iso-2022-jp"], ISO_2022_JP, Difference::None),
    (
        &["gb18030", "gb-18030", "gb-18030-2000"],
        GB18030,
        Difference::None,
    ),
    (
        &[
            "euc-cn", "cn-gb", "euc_cn", "euccn", "x-euc-cn", "gb2312", "cp936", "cp-936", "gbk",
        ],
        GBK,
        Difference::None,
    ),
    (
        &["big-5", "cn-big5", "big-five", "bigfive", "cp950"],
        BIG5,
        Difference::None,
    ),
    (
        &["euc-kr", "euc_kr", "euckr", "x-euc-kr", "uhc", "cp949"],
        EUC_KR,
        Difference::None,
    ),
];

impl Charset {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        NAMES
            .iter()
            .find(|(names, ..)| names.contains(&name.as_str()))
            .map(|&(_, encoding, difference)| Self {
                encoding,
                difference,
            })
    }

    /// `mb_convert_encoding($string, 'UTF-8', $this)`: `?` for what the
    /// charset does not have.
    pub(crate) fn decode(self, string: &[u8]) -> String {
        if self.difference == Difference::None {
            let (text, _) = self.encoding.decode_without_bom_handling(string);
            return text.replace('\u{fffd}', "?");
        }
        let mut text = String::with_capacity(string.len());
        for run in string.chunk_by(|a, b| a.is_ascii() == b.is_ascii() && is_c1(*a) == is_c1(*b)) {
            if run.is_ascii() || (self.difference == Difference::C1 && is_c1(run[0])) {
                text.extend(run.iter().copied().map(char::from));
            } else if self.difference == Difference::C1 {
                text.push_str(&self.encoding.decode_without_bom_handling(run).0);
            } else {
                text.extend(run.iter().map(|_| '?'));
            }
        }
        text
    }

    /// `mb_convert_encoding($text, $this, 'UTF-8')`: `?` for a character
    /// that the charset does not have.
    pub(crate) fn encode(self, text: &[u8]) -> Vec<u8> {
        let text = String::from_utf8_lossy(text);
        if self.difference != Difference::None {
            return text.chars().map(|c| self.encode_char(c)).collect();
        }
        let mut encoder = self.encoding.new_encoder();
        let mut out = Vec::with_capacity(text.len() * 4 + 16);
        let mut rest = &*text;
        loop {
            let (result, read) =
                encoder.encode_from_utf8_to_vec_without_replacement(rest, &mut out, true);
            rest = &rest[read..];
            match result {
                EncoderResult::InputEmpty => return out,
                EncoderResult::OutputFull => out.reserve(rest.len() * 4 + 16),
                EncoderResult::Unmappable(_) => out.push(b'?'),
            }
        }
    }

    /// The byte of a character in a charset of one byte that differs from
    /// `encoding`.
    fn encode_char(self, c: char) -> u8 {
        match u8::try_from(u32::from(c)) {
            Ok(b) if b.is_ascii() => b,
            _ if self.difference == Difference::Ascii => b'?',
            Ok(b) if is_c1(b) => b,
            _ => match *self.encoding.encode(c.encode_utf8(&mut [0; 4])).0 {
                [b] if !is_c1(b) => b,
                _ => b'?',
            },
        }
    }
}

fn is_c1(b: u8) -> bool {
    matches!(b, 0x80..=0x9f)
}

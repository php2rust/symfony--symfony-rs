//! `mb_convert_encoding()`, `mb_detect_encoding()` of one encoding and the
//! `iconv()` fallback, between UTF-8 and the encodings that
//! [`encoding_rs`] has.
//!
//! mbstring and iconv do not read every byte as `encoding_rs`, which follows
//! the encoding standard of the web. The differences were found with a
//! comparison of all characters and are corrected here; a character that is
//! left is refused ([`Error::Unsupported`]), and so is an encoding that is
//! not in [`NAMES`]. `tests/data/encodings.json` has PHP's answers.
//!
//! Upstream: none

use encoding_rs::{self as rs, DecoderResult};

use crate::exception::{Error, Result};

/// How an encoding reads its bytes, next to `encoding_rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// The same characters.
    Same,
    /// Only the first 128.
    Ascii,
    /// The bytes 0x80 to 0x9F are the controls of the same number.
    Controls,
    /// The bytes that become a control are invalid.
    NoControls,
    /// The bytes 0x80 to 0xA0 are invalid too.
    Tis620,
    Koi8U,
    Macintosh,
    /// JIS X 0201 and 0208, without the characters of the vendors.
    ShiftJis,
    /// `CP932`.
    WindowsShiftJis,
    EucJp,
    /// KS X 1001 only.
    EucKr,
    /// The unified code of Korean.
    Korean,
    Gb2312,
    Gbk,
    Gb18030,
    Utf16(ByteOrder),
    Utf32(ByteOrder),
}

/// The order of the bytes in a unit of UTF-16 or UTF-32.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ByteOrder {
    Big,
    Little,
    /// The order of the byte order mark, or else [`Self::Big`].
    Mark,
}

/// An encoding with the function of PHP that knows its name.
#[derive(Debug, Clone, Copy)]
pub struct Encoding {
    web: &'static rs::Encoding,
    rule: Rule,
    /// mbstring does not know the name, so `iconv()` converts.
    pub is_iconv: bool,
}

const fn mb(web: &'static rs::Encoding, rule: Rule) -> Encoding {
    Encoding {
        web,
        rule,
        is_iconv: false,
    }
}

const fn iconv(web: &'static rs::Encoding, rule: Rule) -> Encoding {
    Encoding {
        web,
        rule,
        is_iconv: true,
    }
}

const fn utf16(order: ByteOrder) -> Encoding {
    mb(rs::UTF_8, Rule::Utf16(order))
}

const fn utf32(order: ByteOrder) -> Encoding {
    mb(rs::UTF_8, Rule::Utf32(order))
}

/// The names, in lower case.
#[rustfmt::skip]
const NAMES: &[(&[&str], Encoding)] = &[
    (&["ascii", "us-ascii"], mb(rs::WINDOWS_1252, Rule::Ascii)),
    (&["iso-8859-1", "iso8859-1", "latin1"], mb(rs::WINDOWS_1252, Rule::Controls)),
    (&["iso-8859-2", "iso8859-2", "latin2"], mb(rs::ISO_8859_2, Rule::Same)),
    (&["iso-8859-3", "iso8859-3", "latin3"], mb(rs::ISO_8859_3, Rule::Same)),
    (&["iso-8859-4", "iso8859-4", "latin4"], mb(rs::ISO_8859_4, Rule::Same)),
    (&["iso-8859-5", "iso8859-5", "cyrillic"], mb(rs::ISO_8859_5, Rule::Same)),
    (&["iso-8859-6", "iso8859-6", "arabic"], mb(rs::ISO_8859_6, Rule::Same)),
    (&["iso-8859-7", "iso8859-7", "greek"], mb(rs::ISO_8859_7, Rule::Same)),
    (&["iso-8859-8", "iso8859-8", "hebrew"], mb(rs::ISO_8859_8, Rule::Same)),
    (&["iso-8859-9", "iso8859-9", "latin5"], mb(rs::WINDOWS_1254, Rule::Controls)),
    (&["iso-8859-10", "iso8859-10", "latin6"], mb(rs::ISO_8859_10, Rule::Same)),
    (&["iso-8859-11"], iconv(rs::WINDOWS_874, Rule::Controls)),
    (&["iso-8859-13", "iso8859-13"], mb(rs::ISO_8859_13, Rule::Same)),
    (&["iso-8859-14", "iso8859-14", "latin8"], mb(rs::ISO_8859_14, Rule::Same)),
    (&["iso-8859-15", "iso8859-15"], mb(rs::ISO_8859_15, Rule::Same)),
    (&["iso-8859-16", "iso8859-16"], mb(rs::ISO_8859_16, Rule::Same)),
    (&["koi8-r"], mb(rs::KOI8_R, Rule::Same)),
    (&["koi8-u"], mb(rs::KOI8_U, Rule::Koi8U)),
    (&["cp866", "ibm866"], mb(rs::IBM866, Rule::Same)),
    (&["macintosh"], iconv(rs::MACINTOSH, Rule::Macintosh)),
    (&["tis-620"], iconv(rs::WINDOWS_874, Rule::Tis620)),
    (&["windows-874", "cp874"], iconv(rs::WINDOWS_874, Rule::NoControls)),
    (&["windows-1250", "cp1250"], iconv(rs::WINDOWS_1250, Rule::NoControls)),
    (&["windows-1251", "cp1251"], mb(rs::WINDOWS_1251, Rule::NoControls)),
    (&["windows-1252", "cp1252"], mb(rs::WINDOWS_1252, Rule::Same)),
    (&["windows-1253", "cp1253"], iconv(rs::WINDOWS_1253, Rule::NoControls)),
    (&["windows-1254", "cp1254"], mb(rs::WINDOWS_1254, Rule::NoControls)),
    (&["windows-1256", "cp1256"], iconv(rs::WINDOWS_1256, Rule::Same)),
    (&["windows-1257", "cp1257"], iconv(rs::WINDOWS_1257, Rule::NoControls)),
    (&["shift_jis", "sjis"], mb(rs::SHIFT_JIS, Rule::ShiftJis)),
    (&["cp932", "sjis-win", "windows-31j"], mb(rs::SHIFT_JIS, Rule::WindowsShiftJis)),
    (&["euc-jp"], mb(rs::EUC_JP, Rule::EucJp)),
    (&["euc-kr"], mb(rs::EUC_KR, Rule::EucKr)),
    (&["cp949", "uhc"], mb(rs::EUC_KR, Rule::Korean)),
    (&["gb2312", "euc-cn"], mb(rs::GBK, Rule::Gb2312)),
    (&["gbk", "cp936"], mb(rs::GBK, Rule::Gbk)),
    (&["gb18030"], mb(rs::GB18030, Rule::Gb18030)),
    (&["utf-16"], utf16(ByteOrder::Mark)),
    (&["utf-16be"], utf16(ByteOrder::Big)),
    (&["utf-16le"], utf16(ByteOrder::Little)),
    (&["utf-32"], utf32(ByteOrder::Mark)),
    (&["utf-32be"], utf32(ByteOrder::Big)),
    (&["utf-32le"], utf32(ByteOrder::Little)),
];

/// The characters of JIS X 0208 that the web reads as their full-width
/// or mathematical forms.
const JIS: [(char, char); 6] = [
    ('\u{FF5E}', '\u{301C}'),
    ('\u{2225}', '\u{2016}'),
    ('\u{FF0D}', '\u{2212}'),
    ('\u{FFE0}', '\u{A2}'),
    ('\u{FFE1}', '\u{A3}'),
    ('\u{FFE2}', '\u{AC}'),
];

/// The cells of the rows of GB 2312 that have no character there, but one in
/// GBK.
const NOT_GB2312: [(u16, u16); 14] = [
    (0xa2a1, 0xa2b0),
    (0xa2e3, 0xa2e4),
    (0xa2ef, 0xa2f0),
    (0xa2fd, 0xa2fe),
    (0xa4f4, 0xa4fe),
    (0xa5f7, 0xa5fe),
    (0xa6b9, 0xa6c0),
    (0xa6d9, 0xa6fe),
    (0xa7c2, 0xa7d0),
    (0xa7f2, 0xa7fe),
    (0xa8bb, 0xa8c4),
    (0xa8ea, 0xa8fe),
    (0xa9a1, 0xa9a3),
    (0xd7fa, 0xd7fe),
];

/// The cells of GBK that mbstring keeps in the private use area, where the
/// web has the characters of a later version.
const GBK_PRIVATE: [(u16, u16); 9] = [
    (0xa2e3, 0xa2e3),
    (0xa3a0, 0xa3a0),
    (0xa6d9, 0xa6df),
    (0xa6ec, 0xa6ed),
    (0xa6f3, 0xa6f3),
    (0xa8bc, 0xa8bc),
    (0xa8bf, 0xa8bf),
    (0xa989, 0xa995),
    (0xfe50, 0xfea0),
];

fn is_in(ranges: &[(u16, u16)], cell: u16) -> bool {
    let mut ranges = ranges.iter();
    ranges.any(|&(first, last)| (first..=last).contains(&cell))
}

const fn is_control(c: char) -> bool {
    matches!(c, '\u{80}'..='\u{9F}')
}

/// What one sequence of bytes is.
enum Decoded {
    Char(char),
    Invalid,
    /// PHP has another answer, which this port does not know.
    Refused,
}

impl Rule {
    /// PHP's reading of `bytes`, which `encoding_rs` reads as `web`.
    fn read(self, bytes: &[u8], web: char) -> Decoded {
        let cell = match *bytes {
            [lead, trail] => u16::from_be_bytes([lead, trail]),
            _ => 0,
        };
        let lead = bytes[0];
        let is_valid = match self {
            Self::Ascii => lead < 0x80,
            Self::NoControls => !is_control(web),
            Self::Tis620 => !(0x80..=0xa0).contains(&lead),
            Self::ShiftJis => !matches!(lead, 0x80 | 0x87 | 0xed..),
            Self::WindowsShiftJis | Self::Gb18030 => lead != 0x80,
            Self::EucJp => !matches!(lead, 0xad | 0xf9..=0xfc),
            Self::EucKr => bytes.len() == 1 || lead >= 0xa1 && bytes[1] >= 0xa1,
            Self::Gb2312 => {
                lead < 0x80
                    || matches!(lead, 0xA1..=0xA9 | 0xB0..=0xF7)
                        && bytes.get(1).is_some_and(|&trail| trail >= 0xa1)
                        && !is_in(&NOT_GB2312, cell)
                        && !matches!(web, '\u{E000}'..='\u{F8FF}')
            }
            _ => true,
        };
        if !is_valid {
            return Decoded::Invalid;
        }
        Decoded::Char(match self {
            Self::Controls if (0x80..0xa0).contains(&lead) => char::from(lead),
            Self::Koi8U if lead == 0xae => '\u{255D}',
            Self::Koi8U if lead == 0xbe => '\u{256C}',
            Self::Macintosh if lead == 0xc6 => '\u{394}',
            Self::Macintosh if lead == 0xf0 => '\u{E01E}',
            Self::Gb2312 if cell == 0xa1a4 => '\u{30FB}',
            Self::Gb2312 if cell == 0xa1aa => '\u{2015}',
            // JIS X 0212, which mbstring reads in its own way.
            Self::EucJp if bytes.len() == 3 => return Decoded::Refused,
            Self::Gbk if is_in(&GBK_PRIVATE, cell) => return Decoded::Refused,
            Self::Gb18030
                if cell == 0xa3a0
                    || cell != 0
                        && matches!(web, '\u{1E3F}' | '\u{9FB4}'..='\u{9FBB}' | '\u{FE10}'..='\u{FE19}') =>
            {
                return Decoded::Refused;
            }
            Self::ShiftJis | Self::EucJp => {
                let other = JIS.iter().find(|&&(of_web, _)| of_web == web);
                other.map_or(web, |&(_, of_php)| of_php)
            }
            _ => web,
        })
    }

    /// The character that `encoding_rs` has at the place of PHP's `c`.
    fn web(self, c: char) -> char {
        match (self, c) {
            (Self::Koi8U, '\u{255D}') => '\u{45E}',
            (Self::Koi8U, '\u{256C}') => '\u{40E}',
            (Self::Macintosh, '\u{394}') => '\u{2206}',
            (Self::Macintosh, '\u{E01E}') => '\u{F8FF}',
            (Self::Gb2312, '\u{30FB}') => '\u{B7}',
            (Self::Gb2312, '\u{2015}') => '\u{2014}',
            (Self::ShiftJis | Self::EucJp, _) => {
                let other = JIS.iter().find(|&&(_, of_php)| of_php == c);
                other.map_or(c, |&(of_web, _)| of_web)
            }
            _ => c,
        }
    }

    /// The character that mbstring writes in the place of a similar one.
    fn similar(self, c: char) -> char {
        match (self, c) {
            (Self::ShiftJis, '\u{A5}') => '\u{FFE5}',
            (Self::ShiftJis | Self::WindowsShiftJis, '\u{AF}')
            | (Self::ShiftJis | Self::EucJp | Self::Gbk, '\u{203E}') => '\u{FFE3}',
            (Self::WindowsShiftJis, '\u{A5}') => '\\',
            (Self::WindowsShiftJis, '\u{203E}') => '~',
            (Self::Gbk, '\u{2218}') => '\u{B0}',
            (Self::Gbk, '\u{223C}') => '\u{FF5E}',
            (Self::ShiftJis | Self::EucJp, _) => {
                let other = JIS.iter().find(|&&(of_web, _)| of_web == c);
                other.map_or(c, |&(_, of_php)| of_php)
            }
            (Self::WindowsShiftJis, _) => {
                let other = JIS.iter().find(|&&(_, of_php)| of_php == c);
                other.map_or(c, |&(of_web, _)| of_web)
            }
            _ => c,
        }
    }

    /// Whether PHP writes a character that `encoding_rs` does not.
    fn is_refused(self, c: char) -> bool {
        match self {
            // JIS X 0212.
            Self::EucJp => !c.is_ascii() && u32::from(c) < 0x1_0000,
            // The private use area, and the ideographs for compatibility.
            Self::WindowsShiftJis | Self::Gbk | Self::Gb18030 => {
                matches!(c, '\u{1E3F}' | '\u{9FB4}'..='\u{9FBB}' | '\u{E000}'..='\u{FFFF}')
            }
            _ => false,
        }
    }
}

impl Encoding {
    /// The encoding of a name, as mbstring and iconv match names: without
    /// regard to case.
    ///
    /// # Errors
    ///
    /// `Unsupported` for a name that is not in the list.
    pub fn for_name(name: &str) -> Result<Self> {
        let lower = name.to_ascii_lowercase();
        let mut names = NAMES.iter();
        names
            .find(|(names, _)| names.contains(&lower.as_str()))
            .map(|&(_, encoding)| encoding)
            .ok_or_else(|| Error::Unsupported(format!("encoding \"{name}\"")))
    }

    /// The text in UTF-8; `None` if PHP finds the bytes invalid.
    ///
    /// # Errors
    ///
    /// `Unsupported` for a character that this port does not read as PHP.
    pub fn decode(self, bytes: &[u8]) -> Result<Option<String>> {
        match self.rule {
            Rule::Utf16(order) => return Ok(decode_utf16(bytes, order)),
            Rule::Utf32(order) => return Ok(decode_utf32(bytes, order)),
            _ => {}
        }
        let mut text = String::with_capacity(bytes.len());
        let mut rest = bytes;
        while !rest.is_empty() {
            // The shortest sequence that is a character.
            let next = (1..=rest.len().min(4)).find_map(|length| {
                let mut buffer = [0; 8];
                let mut decoder = self.web.new_decoder_without_bom_handling();
                let (result, _, written) =
                    decoder.decode_to_utf8_without_replacement(&rest[..length], &mut buffer, true);
                let text = std::str::from_utf8(&buffer[..written]).ok()?;
                let mut chars = text.chars();
                match (result, chars.next(), chars.next()) {
                    (DecoderResult::InputEmpty, Some(c), None) => Some((length, c)),
                    _ => None,
                }
            });
            let (length, decoded) = match next {
                Some((length, web)) => (length, self.rule.read(&rest[..length], web)),
                // A private character of mbstring.
                None if self.rule == Rule::Gbk && rest[0] == 0xff => (1, Decoded::Refused),
                None => return Ok(None),
            };
            match decoded {
                Decoded::Char(c) => text.push(c),
                Decoded::Invalid => return Ok(None),
                Decoded::Refused => {
                    return Err(Error::Unsupported(format!(
                        "the bytes {:02X?} of {}",
                        &rest[..length],
                        self.web.name()
                    )));
                }
            }
            rest = &rest[length..];
        }
        Ok(Some(text))
    }

    /// The bytes of a text. For a character that the encoding does not
    /// have, mbstring writes `?` and `iconv()` fails (`None`).
    ///
    /// # Errors
    ///
    /// `Unsupported` for a character that this port does not write as PHP.
    pub fn encode(self, text: &str) -> Result<Option<Vec<u8>>> {
        let mut out = Vec::with_capacity(text.len());
        for c in text.chars() {
            match self.rule {
                Rule::Utf16(order) => {
                    for unit in c.encode_utf16(&mut [0; 2]) {
                        out.extend(if order == ByteOrder::Little {
                            unit.to_le_bytes()
                        } else {
                            unit.to_be_bytes()
                        });
                    }
                    continue;
                }
                Rule::Utf32(order) => {
                    let c = u32::from(c);
                    out.extend(if order == ByteOrder::Little {
                        c.to_le_bytes()
                    } else {
                        c.to_be_bytes()
                    });
                    continue;
                }
                Rule::Controls if is_control(c) => {
                    out.extend(u8::try_from(u32::from(c)));
                    continue;
                }
                _ => {}
            }
            let c = self.rule.similar(c);
            let web = self.rule.web(c).to_string();
            let (bytes, _, is_unknown) = self.web.encode(&web);
            // The bytes are PHP's if PHP reads them as the same character.
            if !is_unknown && matches!(self.decode(&bytes), Ok(Some(read)) if read.chars().eq([c]))
            {
                out.extend_from_slice(&bytes);
            } else if self.rule.is_refused(c) {
                return Err(Error::Unsupported(format!(
                    "the character U+{:04X} in {}",
                    u32::from(c),
                    self.web.name()
                )));
            } else if self.is_iconv {
                return Ok(None);
            } else {
                out.push(b'?');
            }
        }
        Ok(Some(out))
    }
}

/// The byte order that a byte order mark gives, and the bytes after it.
fn byte_order<const N: usize>(units: &[[u8; N]], order: ByteOrder) -> (&[[u8; N]], ByteOrder) {
    if order != ByteOrder::Mark {
        return (units, order);
    }
    let is_mark = |unit: &[u8; N]| {
        unit.ends_with(&[0xfe, 0xff]) && unit[..N - 2].iter().all(|&byte| byte == 0)
    };
    let reversed = |unit: &[u8; N]| {
        let mut unit = *unit;
        unit.reverse();
        unit
    };
    match units {
        [first, rest @ ..] if is_mark(first) => (rest, ByteOrder::Big),
        [first, rest @ ..] if is_mark(&reversed(first)) => (rest, ByteOrder::Little),
        _ => (units, ByteOrder::Big),
    }
}

fn decode_utf16(bytes: &[u8], order: ByteOrder) -> Option<String> {
    let (units, []) = bytes.as_chunks::<2>() else {
        return None;
    };
    let (units, order) = byte_order(units, order);
    let read = if order == ByteOrder::Little {
        u16::from_le_bytes
    } else {
        u16::from_be_bytes
    };
    let units = units.iter().map(|unit| read(*unit));
    char::decode_utf16(units)
        .collect::<std::result::Result<_, _>>()
        .ok()
}

fn decode_utf32(bytes: &[u8], order: ByteOrder) -> Option<String> {
    let (units, []) = bytes.as_chunks::<4>() else {
        return None;
    };
    let (units, order) = byte_order(units, order);
    let read = if order == ByteOrder::Little {
        u32::from_le_bytes
    } else {
        u32::from_be_bytes
    };
    units
        .iter()
        .map(|unit| char::from_u32(read(*unit)))
        .collect()
}

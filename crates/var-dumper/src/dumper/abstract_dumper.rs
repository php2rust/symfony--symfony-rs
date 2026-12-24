//! Port of Symfony\Component\VarDumper\Dumper\AbstractDumper.php: the
//! output, the charset and the line buffer every dumper shares.
//!
//! The output is a [`Output`]: standard output (`php://stdout`, the
//! `CliDumper` default), a stream resource, a line callback, or a buffer
//! (`dump($data, true)`). `php://output` is standard output here (there is
//! no output buffering). `setlocale(LC_NUMERIC)` has nothing to switch.
//! `utf8Encode()` converts from CP1252 (what PHP maps UTF-8 to) and from
//! ISO-8859-1; another charset takes upstream's fallback conversion, as
//! when `iconv` fails.
//!
//! Upstream: symfony/var-dumper Dumper/AbstractDumper.php Dumper/DataDumperInterface.php

use std::fmt;
use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};

use php2rs_compatibility_tools::value::stream::{Resource, fwrite};
use php2rs_compatibility_tools::value::{PhpString, Thrown};

use crate::cloner::data::Data;

/// `$lineDumper`: called with the line, its depth (-1 for the end of the
/// dump) and the indent pad.
pub type LineDumper = Box<dyn FnMut(&[u8], i64, &[u8]) + Send>;

/// Where a dumper writes.
pub enum Output {
    /// `php://stdout` (and `php://output`).
    Stdout,
    /// A stream resource.
    Stream(Resource),
    /// A callable taking each line.
    Callable(LineDumper),
    /// `dump($data, true)`: lines kept to be returned.
    Buffer(Vec<u8>),
}

impl fmt::Debug for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stdout => f.write_str("Stdout"),
            Self::Stream(r) => f.debug_tuple("Stream").field(&r.id()).finish(),
            Self::Callable(_) => f.write_str("Callable"),
            Self::Buffer(b) => f.debug_tuple("Buffer").field(&b.len()).finish(),
        }
    }
}

/// The state of `AbstractDumper`.
#[derive(Debug)]
pub struct AbstractDumper {
    pub(crate) line: Vec<u8>,
    pub(crate) output: Output,
    pub(crate) decimal_point: String,
    pub(crate) indent_pad: Vec<u8>,
    charset: String,
    pub(crate) flags: i64,
    /// Tells one output from another (`HtmlDumper` writes its header once
    /// per output).
    serial: u64,
}

/// The serial of the next output.
static NEXT_OUTPUT: AtomicU64 = AtomicU64::new(1);

/// Which output a dumper writes to: `$this->outputStream ??
/// $this->lineDumper`. A stream resource is itself; any other output is
/// the one set at a given time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputKey {
    Stream(i64),
    Other(u64),
}

impl AbstractDumper {
    pub const DUMP_LIGHT_ARRAY: i64 = 1;
    pub const DUMP_STRING_LENGTH: i64 = 2;
    pub const DUMP_COMMA_SEPARATOR: i64 = 4;
    pub const DUMP_TRAILING_COMMA: i64 = 8;

    /// `__construct($output, $charset, $flags)`: `charset` defaults to
    /// UTF-8 (`default_charset`).
    pub fn new(output: Output, charset: Option<&str>, flags: i64) -> Self {
        let mut dumper = Self {
            line: Vec::new(),
            output,
            decimal_point: ".".to_owned(),
            indent_pad: b"  ".to_vec(),
            charset: String::new(),
            flags,
            serial: NEXT_OUTPUT.fetch_add(1, Ordering::Relaxed),
        };
        dumper.set_charset(charset.filter(|c| !c.is_empty()).unwrap_or("UTF-8"));
        dumper
    }

    /// `setOutput()`: the previous output.
    pub fn set_output(&mut self, output: Output) -> Output {
        self.serial = NEXT_OUTPUT.fetch_add(1, Ordering::Relaxed);
        std::mem::replace(&mut self.output, output)
    }

    /// The output now written to.
    pub(crate) fn output_key(&self) -> OutputKey {
        match &self.output {
            Output::Stream(resource) => OutputKey::Stream(resource.id()),
            _ => OutputKey::Other(self.serial),
        }
    }

    /// `setCharset()`: the previous charset. UTF-8 is kept as CP1252, the
    /// charset non-UTF-8 strings are read in.
    pub fn set_charset(&mut self, charset: &str) -> String {
        let charset = charset.to_ascii_uppercase();
        let charset = if charset == "UTF-8" || charset == "UTF8" {
            "CP1252".to_owned()
        } else {
            charset
        };
        std::mem::replace(&mut self.charset, charset)
    }

    /// `setIndentPad()`: the previous pad.
    pub fn set_indent_pad(&mut self, pad: &[u8]) -> Vec<u8> {
        std::mem::replace(&mut self.indent_pad, pad.to_vec())
    }

    /// `dumpLine()`: hands the line to the output and empties it.
    pub(crate) fn dump_line(&mut self, depth: i64) -> Result<(), Thrown> {
        let line = std::mem::take(&mut self.line);
        if let Output::Callable(f) = &mut self.output {
            f(&line, depth, &self.indent_pad);
            return Ok(());
        }
        if depth == -1 {
            return Ok(());
        }
        let mut text = self.indent_pad.repeat(usize::try_from(depth).unwrap_or(0));
        text.extend_from_slice(&line);
        text.push(b'\n');
        match &mut self.output {
            Output::Stdout => {
                let mut stdout = io::stdout().lock();
                stdout
                    .write_all(&text)
                    .and_then(|()| stdout.flush())
                    .map_err(|e| Thrown::new("RuntimeException", e.to_string(), 0))?;
            }
            Output::Stream(resource) => {
                fwrite(resource, &text)?;
            }
            Output::Buffer(buffer) => buffer.extend_from_slice(&text),
            Output::Callable(_) => {}
        }
        Ok(())
    }

    /// `utf8Encode()`: a string that is not UTF-8 converted from the
    /// charset.
    pub fn utf8_encode(&self, s: &[u8]) -> String {
        if let Ok(text) = str::from_utf8(s) {
            return text.to_owned();
        }
        match self.charset.as_str() {
            "CP1252" | "WINDOWS-1252" if s.iter().all(|b| cp1252(*b).is_some()) => {
                return s.iter().filter_map(|b| cp1252(*b)).collect();
            }
            "ISO-8859-1" | "LATIN1" => return s.iter().map(|b| char::from(*b)).collect(),
            "CP1251" | "WINDOWS-1251" if s.iter().all(|b| cp1251(*b).is_some()) => {
                return s.iter().filter_map(|b| cp1251(*b)).collect();
            }
            _ => {}
        }
        if self.charset != "CP1252" && s.iter().all(|b| cp1252(*b).is_some()) {
            return s.iter().filter_map(|b| cp1252(*b)).collect();
        }
        // upstream's conversion without iconv: each byte as Latin-1, with
        // CP1252's characters for 0x80-0x9F where it has them
        s.iter()
            .map(|b| cp1252(*b).unwrap_or_else(|| char::from(*b)))
            .collect()
    }
}

/// The character of a CP1252 byte; `None` for the five bytes CP1252
/// leaves undefined.
fn cp1252(b: u8) -> Option<char> {
    const HIGH: [Option<char>; 32] = [
        Some('€'),
        None,
        Some('‚'),
        Some('ƒ'),
        Some('„'),
        Some('…'),
        Some('†'),
        Some('‡'),
        Some('ˆ'),
        Some('‰'),
        Some('Š'),
        Some('‹'),
        Some('Œ'),
        None,
        Some('Ž'),
        None,
        None,
        Some('‘'),
        Some('’'),
        Some('“'),
        Some('”'),
        Some('•'),
        Some('–'),
        Some('—'),
        Some('˜'),
        Some('™'),
        Some('š'),
        Some('›'),
        Some('œ'),
        None,
        Some('ž'),
        Some('Ÿ'),
    ];
    match b {
        0x80..=0x9f => HIGH[usize::from(b - 0x80)],
        _ => Some(char::from(b)),
    }
}

/// The character of a CP1251 byte (as `iconv` reads it); `None` for the
/// byte CP1251 leaves undefined (0x98).
fn cp1251(b: u8) -> Option<char> {
    const HIGH: [char; 128] = [
        '\u{0402}', '\u{0403}', '\u{201A}', '\u{0453}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{20AC}', '\u{2030}', '\u{0409}', '\u{2039}', '\u{040A}', '\u{040C}',
        '\u{040B}', '\u{040F}', '\u{0452}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\0', '\u{2122}', '\u{0459}', '\u{203A}', '\u{045A}',
        '\u{045C}', '\u{045B}', '\u{045F}', '\u{00A0}', '\u{040E}', '\u{045E}', '\u{0408}',
        '\u{00A4}', '\u{0490}', '\u{00A6}', '\u{00A7}', '\u{0401}', '\u{00A9}', '\u{0404}',
        '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{0407}', '\u{00B0}', '\u{00B1}',
        '\u{0406}', '\u{0456}', '\u{0491}', '\u{00B5}', '\u{00B6}', '\u{00B7}', '\u{0451}',
        '\u{2116}', '\u{0454}', '\u{00BB}', '\u{0458}', '\u{0405}', '\u{0455}', '\u{0457}',
        '\u{0410}', '\u{0411}', '\u{0412}', '\u{0413}', '\u{0414}', '\u{0415}', '\u{0416}',
        '\u{0417}', '\u{0418}', '\u{0419}', '\u{041A}', '\u{041B}', '\u{041C}', '\u{041D}',
        '\u{041E}', '\u{041F}', '\u{0420}', '\u{0421}', '\u{0422}', '\u{0423}', '\u{0424}',
        '\u{0425}', '\u{0426}', '\u{0427}', '\u{0428}', '\u{0429}', '\u{042A}', '\u{042B}',
        '\u{042C}', '\u{042D}', '\u{042E}', '\u{042F}', '\u{0430}', '\u{0431}', '\u{0432}',
        '\u{0433}', '\u{0434}', '\u{0435}', '\u{0436}', '\u{0437}', '\u{0438}', '\u{0439}',
        '\u{043A}', '\u{043B}', '\u{043C}', '\u{043D}', '\u{043E}', '\u{043F}', '\u{0440}',
        '\u{0441}', '\u{0442}', '\u{0443}', '\u{0444}', '\u{0445}', '\u{0446}', '\u{0447}',
        '\u{0448}', '\u{0449}', '\u{044A}', '\u{044B}', '\u{044C}', '\u{044D}', '\u{044E}',
        '\u{044F}',
    ];
    match b {
        0x80..=0xff => Some(HIGH[usize::from(b - 0x80)]).filter(|c| *c != '\0'),
        _ => Some(char::from(b)),
    }
}

/// `DataDumperInterface`: dumps a `Data`.
pub trait DataDumperInterface {
    /// `dump($data)`; with `return_dump` the dump is returned instead of
    /// written (`dump($data, true)`).
    fn dump(&mut self, data: &Data, return_dump: bool) -> Result<Option<PhpString>, Thrown>;
}

//! `Symfony\Component\Tui\Widget\Figlet\FigletFont`: a `FIGlet` font (`.flf`
//! file), parsed into its characters.
//!
//! Upstream: symfony/tui Widget/Figlet/FigletFont.php

use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use crate::php::php_int;
use crate::{Exception, Result};

/// The largest `.flf` entry read out of a ZIP archive.
const MAX_DECOMPRESSED_BYTES: u64 = 4 * 1024 * 1024;

/// The required Deutsch characters, which have no code tag.
const DEUTSCH: [i64; 7] = [196, 214, 220, 228, 246, 252, 223];

/// `FigletFont`.
#[derive(Debug, Clone)]
pub struct FigletFont {
    height: i64,
    hardblank: Option<u8>,
    characters: HashMap<i64, Vec<Vec<u8>>>,
}

impl FigletFont {
    /// Load a font file; a ZIP-compressed one (as some font sites
    /// distribute them) is read from its first `.flf` entry.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the file is missing, unreadable
    /// or not a `FIGlet` font.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Err(Exception::InvalidArgument(format!(
                "FIGlet font file \"{}\" does not exist.",
                path.display()
            )));
        }
        let content = fs::read(path).map_err(|_| {
            Exception::InvalidArgument(format!(
                "Cannot read FIGlet font file \"{}\".",
                path.display()
            ))
        })?;

        if content.starts_with(b"PK\x03\x04") {
            return Self::parse(&extract_from_zip(path, content)?);
        }

        Self::parse(&content)
    }

    /// Parse the content of a font file.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` without the `flf2` signature.
    pub fn parse(content: &[u8]) -> Result<Self> {
        let lines: Vec<&[u8]> = content.split(|&b| b == b'\n').collect();

        // The header: flf2a<hardblank> <height> <baseline> <maxLength> <oldLayout> <commentLines> ...
        let header = lines.first().copied().unwrap_or_default();
        if !header.starts_with(b"flf2") {
            return Err(Exception::InvalidArgument(
                "Invalid FIGlet font: missing flf2 signature.".to_owned(),
            ));
        }
        let hardblank = header.get(5).copied();
        let header_parts: Vec<&[u8]> = split_whitespace(header);
        let height = header_parts.get(1).map_or(0, |part| php_int(part));
        let comment_lines = header_parts.get(5).map_or(0, |part| php_int(part));

        let mut font = Self {
            height,
            hardblank,
            characters: HashMap::new(),
        };

        // The character data starts after the header and the comments.
        let mut line_index = usize::try_from(comment_lines.saturating_add(1)).unwrap_or(0);

        // Phase 1: the required ASCII characters, 32 to 126.
        for codepoint in 32..=126 {
            let Some(char_lines) = font.read_character_lines(&lines, &mut line_index) else {
                break;
            };
            font.characters.insert(codepoint, char_lines);
        }

        // Phase 2: the required Deutsch characters, which have no code tag.
        for codepoint in DEUTSCH {
            let Some(char_lines) = font.read_character_lines(&lines, &mut line_index) else {
                break;
            };
            font.characters.insert(codepoint, char_lines);
        }

        // Phase 3: the code-tagged (extended) characters.
        while let Some(tag_line) = lines.get(line_index) {
            let Some(codepoint) = code_tag(tag_line) else {
                break;
            };
            line_index += 1;
            let Some(char_lines) = font.read_character_lines(&lines, &mut line_index) else {
                break;
            };
            font.characters.insert(codepoint, char_lines);
        }

        Ok(font)
    }

    /// `getHeight()`.
    #[must_use]
    pub const fn get_height(&self) -> i64 {
        self.height
    }

    /// The lines of a character; empty lines for a character the font
    /// does not have.
    #[must_use]
    pub fn get_character(&self, codepoint: i64) -> Vec<Vec<u8>> {
        self.characters
            .get(&codepoint)
            .cloned()
            .unwrap_or_else(|| vec![Vec::new(); usize::try_from(self.height).unwrap_or(0)])
    }

    /// `hasCharacter()`.
    #[must_use]
    pub fn has_character(&self, codepoint: i64) -> bool {
        self.characters.contains_key(&codepoint)
    }

    /// The `height` lines of the next character, end marks stripped and
    /// hardblanks made spaces; `None` when the file ends first.
    fn read_character_lines(
        &self,
        lines: &[&[u8]],
        line_index: &mut usize,
    ) -> Option<Vec<Vec<u8>>> {
        let mut char_lines = Vec::new();
        for _ in 0..self.height {
            let line = lines.get(*line_index)?;
            *line_index += 1;

            // Strip the end marks (@ or @@) from the right.
            let mut line = rtrim_newlines(line);
            for _ in 0..2 {
                if let Some(rest) = line.strip_suffix(b"@") {
                    line = rest;
                }
            }
            char_lines.push(match self.hardblank {
                Some(hardblank) => line
                    .iter()
                    .map(|&b| if b == hardblank { b' ' } else { b })
                    .collect(),
                None => line.to_vec(),
            });
        }

        Some(char_lines)
    }
}

/// `rtrim($line, "\r\n")`.
fn rtrim_newlines(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|&b| b != b'\r' && b != b'\n')
        .map_or(0, |at| at + 1);
    &line[..end]
}

/// `preg_split('/\s+/', $header)`: PCRE's `\s` without the `u` flag.
fn split_whitespace(header: &[u8]) -> Vec<&[u8]> {
    header
        .split(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r'))
        .enumerate()
        .filter(|(index, part)| *index == 0 || !part.is_empty())
        .map(|(_, part)| part)
        .collect()
}

/// A code tag at the start of a line: decimal, octal (leading 0) or
/// hexadecimal (leading 0x), maybe negative, read as `intval($tag, 0)`.
fn code_tag(line: &[u8]) -> Option<i64> {
    let (negative, rest) = match line.strip_prefix(b"-") {
        Some(rest) => (true, rest),
        None => (false, line),
    };

    let value = if let Some(hex) = rest
        .strip_prefix(b"0x")
        .or_else(|| rest.strip_prefix(b"0X"))
        .filter(|hex| hex.first().is_some_and(u8::is_ascii_hexdigit))
    {
        parse_radix(hex, 16)
    } else if rest.first().is_some_and(u8::is_ascii_digit) {
        if rest.first() == Some(&b'0') {
            parse_radix(rest, 8)
        } else {
            parse_radix(rest, 10)
        }
    } else {
        return None;
    };

    Some(if negative {
        value.saturating_neg()
    } else {
        value
    })
}

/// `strtol()`'s reading of the leading digits in `radix`: it stops at
/// the first other character and saturates.
fn parse_radix(digits: &[u8], radix: u32) -> i64 {
    let mut value: i64 = 0;
    for digit in digits.iter().map_while(|&b| char::from(b).to_digit(radix)) {
        value = value
            .saturating_mul(i64::from(radix))
            .saturating_add(i64::from(digit));
    }
    value
}

/// The first `.flf` entry of a ZIP archive.
fn extract_from_zip(path: &Path, content: Vec<u8>) -> Result<Vec<u8>> {
    let cannot_open =
        || Exception::InvalidArgument(format!("Cannot open ZIP archive \"{}\".", path.display()));
    let mut archive = zip::ZipArchive::new(Cursor::new(content)).map_err(|_| cannot_open())?;

    for index in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        let Ok(name) = entry.name().map(std::borrow::Cow::into_owned) else {
            continue;
        };
        #[expect(
            clippy::case_sensitive_file_extension_comparisons,
            reason = "upstream's str_ends_with() is case-sensitive"
        )]
        if !name.ends_with(".flf") {
            continue;
        }
        let too_large = || {
            Exception::InvalidArgument(format!(
                "FIGlet font entry \"{name}\" inside ZIP archive \"{}\" is too large.",
                path.display()
            ))
        };
        if entry.size() > MAX_DECOMPRESSED_BYTES {
            return Err(too_large());
        }
        let mut data = Vec::new();
        if (&mut entry)
            .take(MAX_DECOMPRESSED_BYTES + 1)
            .read_to_end(&mut data)
            .is_ok()
        {
            if u64::try_from(data.len()).unwrap_or(u64::MAX) > MAX_DECOMPRESSED_BYTES {
                return Err(too_large());
            }
            return Ok(data);
        }
    }

    Err(Exception::InvalidArgument(format!(
        "No .flf file found inside ZIP archive \"{}\".",
        path.display()
    )))
}

//! Port of `Symfony\Component\Tui\Ansi\AnsiCodeTracker`: the SGR
//! attributes, colors and hyperlink active at a point of the text, to carry
//! them across line breaks.
//!
//! Upstream: symfony/tui Ansi/AnsiCodeTracker.php

use crate::php::php_int;

/// `AnsiCodeTracker`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the attribute flags of the PHP class"
)]
pub struct AnsiCodeTracker {
    bold: bool,
    dim: bool,
    italic: bool,
    underline: bool,
    double_underline: bool,
    blink: bool,
    inverse: bool,
    hidden: bool,
    strikethrough: bool,
    fg_color: Option<String>,
    bg_color: Option<String>,
    underline_color: Option<String>,
    /// A styled underline, like 4:3 (curly): kept as is.
    underline_variant: Option<String>,
    /// The OSC 8 sequence that opened the hyperlink being drawn.
    link: Option<Vec<u8>>,
}

impl AnsiCodeTracker {
    /// `new AnsiCodeTracker()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `process($ansiCode)`: update the state from one escape sequence.
    pub fn process(&mut self, ansi_code: &[u8]) {
        if ansi_code.starts_with(b"\x1b]8;") {
            self.link = link_of(ansi_code);

            return;
        }
        if ansi_code.len() < 3
            || ansi_code[0] != 0x1b
            || ansi_code[1] != b'['
            || ansi_code.last() != Some(&b'm')
        {
            return;
        }

        let params = &ansi_code[2..ansi_code.len() - 1];
        if params.is_empty() || params == b"0" {
            self.reset();

            return;
        }

        self.process_params(&params.split(|&b| b == b';').collect::<Vec<_>>());
    }

    /// `reset()`: colors and attributes off, like SGR 0; a hyperlink stays
    /// open until an OSC 8 closes it.
    pub fn reset(&mut self) {
        let link = self.link.take();
        *self = Self {
            link,
            ..Self::default()
        };
    }

    /// `getActiveCodes()`: the sequence restoring the active codes.
    pub fn get_active_codes(&self) -> Vec<u8> {
        let mut codes: Vec<String> = Vec::new();

        if self.bold {
            codes.push("1".to_owned());
        }
        if self.dim {
            codes.push("2".to_owned());
        }
        if self.italic {
            codes.push("3".to_owned());
        }
        if let Some(variant) = &self.underline_variant {
            codes.push(variant.clone());
        } else if self.underline {
            codes.push("4".to_owned());
        }
        if self.double_underline {
            codes.push("21".to_owned());
        }
        if self.blink {
            codes.push("5".to_owned());
        }
        if self.inverse {
            codes.push("7".to_owned());
        }
        if self.hidden {
            codes.push("8".to_owned());
        }
        if self.strikethrough {
            codes.push("9".to_owned());
        }
        for color in [&self.fg_color, &self.bg_color, &self.underline_color]
            .into_iter()
            .flatten()
        {
            codes.push(color.clone());
        }

        let mut out = Vec::new();
        if !codes.is_empty() {
            out.extend_from_slice(format!("\x1b[{}m", codes.join(";")).as_bytes());
        }
        if let Some(link) = &self.link {
            out.extend_from_slice(link);
        }
        out
    }

    /// `getBackgroundCode()`: the sequence of the current background
    /// alone, empty without one.
    pub fn get_background_code(&self) -> Vec<u8> {
        self.bg_color
            .as_ref()
            .map_or_else(Vec::new, |color| format!("\x1b[{color}m").into_bytes())
    }

    /// `hasActiveCodes()`.
    pub fn has_active_codes(&self) -> bool {
        self.bold
            || self.dim
            || self.italic
            || self.underline
            || self.double_underline
            || self.blink
            || self.inverse
            || self.hidden
            || self.strikethrough
            || self.fg_color.is_some()
            || self.bg_color.is_some()
            || self.underline_color.is_some()
            || self.link.is_some()
    }

    /// `getLineEndReset()`: the codes turning off the underline,
    /// strikethrough, inverse, background and a hyperlink at line end, as
    /// they bleed into the padding.
    pub fn get_line_end_reset(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.underline || self.double_underline {
            out.extend_from_slice(b"\x1b[24m");
        }
        if self.strikethrough {
            out.extend_from_slice(b"\x1b[29m");
        }
        if self.inverse {
            out.extend_from_slice(b"\x1b[27m");
        }
        if self.bg_color.is_some() {
            out.extend_from_slice(b"\x1b[49m");
        }
        if self.link.is_some() {
            out.extend_from_slice(b"\x1b]8;;\x07");
        }
        out
    }

    /// `AnsiCodeTracker::showsSpaces($style)`: whether a space shows
    /// something with the style, like a background or an underline.
    pub fn shows_spaces(style: &[u8]) -> bool {
        if style.is_empty() {
            return false;
        }

        let mut tracker = Self::new();
        tracker.process(style);

        // Exactly the attributes that would bleed into the padding of a line
        !tracker.get_line_end_reset().is_empty()
    }

    /// `processText($text)`: update the state from every sequence of the
    /// text.
    pub fn process_text(&mut self, text: &[u8]) {
        if !text.contains(&0x1b) {
            return;
        }

        // The last hyperlink opened or closed
        if let Some(link) = last_hyperlink(text) {
            self.link = link_of(link);
        }

        // /\x1b\[([\d;:]*)m/
        let mut i = 0;
        while i + 1 < text.len() {
            if text[i] == 0x1b && text[i + 1] == b'[' {
                let mut j = i + 2;
                while j < text.len()
                    && (text[j].is_ascii_digit() || text[j] == b';' || text[j] == b':')
                {
                    j += 1;
                }
                if text.get(j) == Some(&b'm') {
                    let params = &text[i + 2..j];
                    if params.is_empty() || params == b"0" {
                        self.reset();
                    } else {
                        self.process_params(&params.split(|&b| b == b';').collect::<Vec<_>>());
                    }
                    i = j + 1;
                    continue;
                }
            }
            i += 1;
        }
    }

    fn process_params(&mut self, parts: &[&[u8]]) {
        let text = |p: &[u8]| String::from_utf8_lossy(p).into_owned();
        let mut i = 0;
        let count = parts.len();

        while i < count {
            // A styled underline: 4:0 is none, 4:1 to 4:5 a shape
            if parts[i].starts_with(b"4:") {
                self.underline = parts[i] != b"4:0";
                self.double_underline = false;
                self.underline_variant = self.underline.then(|| text(parts[i]));
                i += 1;
                continue;
            }
            if parts[i].contains(&b':') {
                // Colors are kept as is; other colon forms are not tracked
                if let Some(code) = colon_color(parts[i]) {
                    self.set_color(code, text(parts[i]));
                }
                i += 1;
                continue;
            }

            let code = php_int(parts[i]);

            // Handle 256-color and RGB codes which consume multiple parameters
            if matches!(code, 38 | 48 | 58) {
                if parts.get(i + 1) == Some(&&b"5"[..]) {
                    if let Some(n) = parts.get(i + 2) {
                        // 256 color: 38;5;N, 48;5;N or 58;5;N
                        self.set_color(
                            code,
                            format!("{};{};{}", text(parts[i]), text(parts[i + 1]), text(n)),
                        );
                        i += 3;
                    } else {
                        // Malformed: 38;5 / 48;5 / 58;5 without color number, skip both
                        i += 2;
                    }
                    continue;
                } else if parts.get(i + 1) == Some(&&b"2"[..]) {
                    if i + 4 < count {
                        // RGB color: 38;2;R;G;B, 48;2;R;G;B or 58;2;R;G;B
                        let value = parts[i..i + 5]
                            .iter()
                            .map(|p| text(p))
                            .collect::<Vec<_>>()
                            .join(";");
                        self.set_color(code, value);
                        i += 5;
                    } else {
                        // Malformed: insufficient RGB components, skip all remaining parts
                        i = count;
                    }
                    continue;
                }
                // 38/48/58 not followed by 5 or 2, ignore and move on
                i += 1;
                continue;
            }

            match code {
                0 => self.reset(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => {
                    self.underline = true;
                    self.underline_variant = None;
                }
                5 => self.blink = true,
                7 => self.inverse = true,
                8 => self.hidden = true,
                9 => self.strikethrough = true,
                21 => self.double_underline = true,
                22 => {
                    self.bold = false;
                    self.dim = false;
                }
                23 => self.italic = false,
                24 => {
                    self.underline = false;
                    self.double_underline = false;
                    self.underline_variant = None;
                }
                25 => self.blink = false,
                27 => self.inverse = false,
                28 => self.hidden = false,
                29 => self.strikethrough = false,
                30..=37 | 90..=97 => self.fg_color = Some(code.to_string()),
                39 => self.fg_color = None,
                40..=47 | 100..=107 => self.bg_color = Some(code.to_string()),
                49 => self.bg_color = None,
                59 => self.underline_color = None,
                _ => {}
            }

            i += 1;
        }
    }

    fn set_color(&mut self, code: i64, value: String) {
        match code {
            38 => self.fg_color = Some(value),
            48 => self.bg_color = Some(value),
            _ => self.underline_color = Some(value),
        }
    }
}

/// `COLON_COLOR_PATTERN`, `/^([345]8):(?:5|2:\d*:\d*):\d*/`: the code (38,
/// 48 or 58) of a color written with colons, as `38:5:N`, `38:2:R:G:B` or
/// `38:2:ID:R:G:B`.
pub(crate) fn colon_color(param: &[u8]) -> Option<i64> {
    let (code, rest) = match param {
        [tens @ b'3'..=b'5', b'8', b':', rest @ ..] => (i64::from(tens - b'0') * 10 + 8, rest),
        _ => return None,
    };
    let is_color = rest.starts_with(b"5:")
        || rest.strip_prefix(b"2:").is_some_and(|components| {
            let mut fields = components.split(|&b| b == b':');
            let mut digits = || {
                fields
                    .next()
                    .is_some_and(|field| field.iter().all(u8::is_ascii_digit))
            };
            digits() && digits() && fields.next().is_some()
        });
    is_color.then_some(code)
}

/// The length of an OSC 8 sequence at `at`:
/// `\x1b\]8;[^;\x07\x1b]*;[^\x07\x1b]*(?:\x07|\x1b\\)`.
fn osc8_length(text: &[u8], at: usize) -> Option<usize> {
    if !text.get(at..)?.starts_with(b"\x1b]8;") {
        return None;
    }
    let mut j = at + 4;
    while j < text.len() && !matches!(text[j], b';' | 0x07 | 0x1b) {
        j += 1;
    }
    if text.get(j) != Some(&b';') {
        return None;
    }
    j += 1;
    while j < text.len() && !matches!(text[j], 0x07 | 0x1b) {
        j += 1;
    }
    match text.get(j) {
        Some(0x07) => Some(j + 1 - at),
        Some(0x1b) if text.get(j + 1) == Some(&b'\\') => Some(j + 2 - at),
        _ => None,
    }
}

fn last_hyperlink(text: &[u8]) -> Option<&[u8]> {
    let mut last = None;
    let mut i = 0;
    while i < text.len() {
        if let Some(length) = osc8_length(text, i) {
            last = Some(&text[i..i + length]);
            i += length;
        } else {
            i += 1;
        }
    }
    last
}

/// The sequence of a hyperlink opened, `None` for one that closes it (an
/// empty URI): `linkOf()`.
fn link_of(code: &[u8]) -> Option<Vec<u8>> {
    // /^\x1b\]8;[^;\x07\x1b]*;(?:\x07|\x1b\\)$/
    let closes = code.starts_with(b"\x1b]8;") && {
        let rest = &code[4..];
        rest.iter()
            .position(|&b| matches!(b, b';' | 0x07 | 0x1b))
            .is_some_and(|p| rest[p] == b';' && matches!(&rest[p + 1..], b"\x07" | b"\x1b\\"))
    };
    (!closes).then(|| code.to_vec())
}

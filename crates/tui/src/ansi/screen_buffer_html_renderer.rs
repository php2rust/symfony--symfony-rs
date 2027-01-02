//! Port of `Symfony\Component\Tui\Ansi\ScreenBufferHtmlRenderer`: renders a
//! `ScreenBuffer` to HTML with inline CSS styles.
//!
//! Upstream: symfony/tui Ansi/ScreenBufferHtmlRenderer.php

use indexmap::IndexMap;

use super::AnsiCodeTracker;
use crate::php;
use crate::style::Color;
use crate::terminal::ScreenBuffer;
use crate::terminal::screen_buffer::{Cell, Row};

/// `ScreenBufferHtmlRenderer`.
#[derive(Clone, Debug)]
pub struct ScreenBufferHtmlRenderer {
    default_foreground: String,
    default_background: String,
}

impl Default for ScreenBufferHtmlRenderer {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl ScreenBufferHtmlRenderer {
    /// `new ScreenBufferHtmlRenderer($defaultForeground, $defaultBackground)`:
    /// the colors reverse video swaps when a cell sets none, `#d4d4d4` and
    /// `#1e1e1e` by default.
    pub fn new(default_foreground: Option<Color>, default_background: Option<Color>) -> Self {
        Self {
            default_foreground: default_foreground
                .map_or_else(|| "#d4d4d4".to_owned(), |color| color.to_hex()),
            default_background: default_background
                .map_or_else(|| "#1e1e1e".to_owned(), |color| color.to_hex()),
        }
    }

    /// Converts a `ScreenBuffer` to HTML with inline styles.
    pub fn convert(&self, screen: &ScreenBuffer) -> Vec<u8> {
        let cells = screen.get_cells();
        let empty = Row::new();
        let mut result = Vec::new();
        let mut last_non_empty_end = 0;

        for row in 0..screen.get_height() {
            if row > 0 {
                result.push(b'\n');
            }
            let cells = cells.get(&row).unwrap_or(&empty);
            result.extend_from_slice(&self.convert_line(cells));
            if cells.values().any(shows) {
                last_non_empty_end = result.len();
            }
        }

        result.truncate(last_non_empty_end);
        result
    }

    /// Converts a single line of cells to HTML.
    fn convert_line(&self, cells: &Row) -> Vec<u8> {
        let Some(&max_col) = cells.keys().max() else {
            return Vec::new();
        };

        let blank = Cell {
            char: b" ".to_vec(),
            style: Vec::new(),
        };
        let mut html = Vec::new();
        let mut last_style: &[u8] = b"";
        let mut in_span = false;

        for col in 0..=max_col {
            let cell = cells.get(&col).unwrap_or(&blank);

            // Skip wide character continuation cells (empty string placeholders)
            if cell.char.is_empty() {
                continue;
            }

            if cell.style != last_style {
                if in_span {
                    html.extend_from_slice(b"</span>");
                    in_span = false;
                }
                if !cell.style.is_empty() {
                    let css = self.ansi_to_css(&cell.style);
                    if !css.is_empty() {
                        html.extend_from_slice(b"<span style=\"");
                        html.extend_from_slice(css.as_bytes());
                        html.extend_from_slice(b"\">");
                        in_span = true;
                    }
                }
                last_style = &cell.style;
            }

            html.extend_from_slice(&htmlspecialchars(&cell.char));
        }

        if in_span {
            html.extend_from_slice(b"</span>");
        }

        html
    }

    /// Converts an ANSI escape sequence to a CSS style string.
    fn ansi_to_css(&self, ansi: &[u8]) -> String {
        // Parse SGR parameters from the style string
        // Style is stored as the full escape sequence, e.g., "\x1b[1;32m"
        let Some(matched) = sgr_parameters(ansi) else {
            return String::new();
        };

        let mut params = Vec::new();
        let parts: Vec<&[u8]> = if matched.is_empty() {
            vec![b"0"]
        } else {
            matched.split(|&b| b == b';').collect()
        };
        for param in parts {
            // A styled underline, like 4:3 (curly), is drawn as a plain one, colors are read like the ones with semicolons, other colon forms are skipped
            if param.contains(&b':') {
                if param.starts_with(b"4:") && param != b"4:0" {
                    params.push(4);
                } else {
                    params.extend(colon_color_parameters(param));
                }
                continue;
            }
            params.push(php::php_int(param));
        }

        // PHP's array: insertion order, assignment in place, unset() then
        // append. The markers (`--underline`...) hold an empty value.
        let mut css: IndexMap<&str, String> = IndexMap::new();

        let mut i = 0;
        while i < params.len() {
            let code = params[i];
            match code {
                0 => css.clear(), // Reset
                1 => _ = css.insert("font-weight", "bold".to_owned()),
                2 => _ = css.insert("opacity", "0.7".to_owned()), // Dim
                3 => _ = css.insert("font-style", "italic".to_owned()),
                4 | 21 => _ = css.insert("--underline", String::new()),
                7 => _ = css.insert("--reverse", String::new()), // Mark for fg/bg swap
                27 => _ = css.shift_remove("--reverse"),         // Reverse off
                9 => _ = css.insert("--strikethrough", String::new()),
                _ => {
                    if let Some(color) = Color::from_sgr_foreground(code) {
                        // Foreground colors (30-37, 90-97)
                        css.insert("color", color.to_hex());
                    } else if let Some(color) = Color::from_sgr_background(code) {
                        // Background colors (40-47, 100-107)
                        css.insert("background-color", color.to_hex());
                    } else if let Some(prop) = match code {
                        38 => Some("color"),
                        48 => Some("background-color"),
                        58 => Some("text-decoration-color"),
                        _ => None,
                    } {
                        // 256-color mode (38;5;N / 48;5;N) and RGB truecolor
                        // (38;2;R;G;B / 48;2;R;G;B). A component out of range
                        // is skipped like any other code this method does
                        // not understand, but its parameters are consumed.
                        let at = |k: usize| params.get(i + k).copied();
                        if at(1) == Some(5)
                            && let Some(index) = at(2)
                        {
                            if let Ok(color) = Color::palette(index) {
                                css.insert(prop, color.to_hex());
                            }
                            i += 2;
                        } else if at(1) == Some(2)
                            && let (Some(r), Some(g), Some(b)) = (at(2), at(3), at(4))
                        {
                            if let Ok(color) = Color::rgb(r, g, b) {
                                css.insert(prop, color.to_hex());
                            }
                            i += 4;
                        }
                    } else if code == 59 {
                        css.shift_remove("text-decoration-color");
                    }
                }
            }
            i += 1;
        }

        // Combine text-decoration from underline and strikethrough markers
        let mut decorations = Vec::new();
        if css.shift_remove("--underline").is_some() {
            decorations.push("underline");
        }
        if css.shift_remove("--strikethrough").is_some() {
            decorations.push("line-through");
        }
        if !decorations.is_empty() {
            css.insert("text-decoration", decorations.join(" "));
        }

        // Handle reverse video: swap foreground and background colors
        if css.shift_remove("--reverse").is_some() {
            let fg = css
                .get("color")
                .cloned()
                .unwrap_or_else(|| self.default_foreground.clone());
            let bg = css
                .get("background-color")
                .cloned()
                .unwrap_or_else(|| self.default_background.clone());
            css.insert("color", bg);
            css.insert("background-color", fg);
        }

        let mut css_str = String::new();
        for (prop, value) in &css {
            css_str.push_str(prop);
            css_str.push_str(": ");
            css_str.push_str(value);
            css_str.push_str("; ");
        }

        css_str.trim_end().to_owned()
    }
}

/// Whether a cell shows something: a character, or a space whose style
/// shows.
pub(crate) fn shows(cell: &Cell) -> bool {
    (cell.char != b" " && !cell.char.is_empty()) || AnsiCodeTracker::shows_spaces(&cell.style)
}

/// The parameters of a color written with colons (`38:5:N`, `38:2:R:G:B` or
/// `38:2:ID:R:G:B`; 48 and 58 too) as the form with semicolons has them:
/// `/^([345]8):(?|(5):(\d*)|(2):(?:\d*:)?(\d*):(\d*):(\d*))/`.
fn colon_color_parameters(param: &[u8]) -> Vec<i64> {
    let [b'3'..=b'5', b'8', b':', rest @ ..] = param else {
        return Vec::new();
    };
    let code = php::php_int(param);
    if let Some(index) = rest.strip_prefix(b"5:") {
        return vec![code, 5, php::php_int(index)];
    }
    let Some(components) = rest.strip_prefix(b"2:") else {
        return Vec::new();
    };

    // The fields of digits; one followed by another byte than a colon is
    // the last
    let mut fields = Vec::new();
    for field in components.split(|&b| b == b':').take(4) {
        fields.push(php::php_int(field));
        if !field.iter().all(u8::is_ascii_digit) {
            break;
        }
    }
    match fields[..] {
        [_, r, g, b] | [r, g, b] => vec![code, 2, r, g, b],
        _ => Vec::new(),
    }
}

/// `preg_match('/\x1b\[([0-9;:]*)m/', $ansi, $matches)`: the parameters
/// of the first SGR sequence.
fn sgr_parameters(ansi: &[u8]) -> Option<&[u8]> {
    (0..ansi.len()).find_map(|at| {
        let rest = ansi[at..].strip_prefix(b"\x1b[")?;
        let len = rest
            .iter()
            .position(|&b| !(b.is_ascii_digit() || b == b';' || b == b':'))?;
        (rest[len] == b'm').then(|| &rest[..len])
    })
}

/// `htmlspecialchars($char, ENT_QUOTES | ENT_HTML5)`: `''` for a string
/// that is not valid UTF-8.
fn htmlspecialchars(s: &[u8]) -> Vec<u8> {
    if !php::is_utf8(s) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(s.len());
    for &b in s {
        match b {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'"' => out.extend_from_slice(b"&quot;"),
            b'\'' => out.extend_from_slice(b"&apos;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b => out.push(b),
        }
    }
    out
}

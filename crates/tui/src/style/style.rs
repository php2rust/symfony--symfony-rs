//! Port of `Symfony\Component\Tui\Style\Style`: an immutable set of visual
//! and layout properties; a property left `None` inherits.
//!
//! Upstream: symfony/tui Style/Style.php

use std::cell::OnceCell;
use std::fmt;

use crate::exception::Result;
use crate::style::border::PatternValue;
use crate::style::{
    Align, Border, Color, ColorValue, CursorShape, Direction, Padding, TextAlign, VerticalAlign,
};

/// The SGR codes that cancel an attribute or color, by the reset code that
/// cancels each: when the text sets one, the style's own value is restored
/// at the matching reset.
const RESET_CODES: &[(&str, u8)] = &[
    ("1", 22),
    ("2", 22),
    ("3", 23),
    ("4", 24),
    ("4:1", 24),
    ("4:2", 24),
    ("4:3", 24),
    ("4:4", 24),
    ("4:5", 24),
    ("21", 24),
    ("7", 27),
    ("9", 29),
    ("30", 39),
    ("31", 39),
    ("32", 39),
    ("33", 39),
    ("34", 39),
    ("35", 39),
    ("36", 39),
    ("37", 39),
    ("38", 39),
    ("90", 39),
    ("91", 39),
    ("92", 39),
    ("93", 39),
    ("94", 39),
    ("95", 39),
    ("96", 39),
    ("97", 39),
    ("40", 49),
    ("41", 49),
    ("42", 49),
    ("43", 49),
    ("44", 49),
    ("45", 49),
    ("46", 49),
    ("47", 49),
    ("48", 49),
    ("100", 49),
    ("101", 49),
    ("102", 49),
    ("103", 49),
    ("104", 49),
    ("105", 49),
    ("106", 49),
    ("107", 49),
    ("58", 59),
];

fn reset_code(param: &str) -> Option<u8> {
    RESET_CODES
        .iter()
        .find(|(code, _)| *code == param)
        .map(|&(_, reset)| reset)
}

/// The ANSI codes of a style, computed on first use.
#[derive(Debug, Default)]
struct AnsiCodes {
    prefix: String,
    suffix: String,
    /// The sequence that turns each attribute back on, keyed by its reset
    /// code, in the order they were set.
    restore_codes: Vec<(u8, String)>,
    /// The SGR parameters after which `apply()` restores attributes
    /// (`restorePattern`); `None` when the style sets nothing.
    restore_params: Option<Vec<String>>,
}

impl AnsiCodes {
    fn restore_code(&self, key: &str) -> Option<(u8, &str)> {
        self.restore_codes
            .iter()
            .find(|(code, _)| code.to_string() == key)
            .map(|(code, sequence)| (*code, sequence.as_str()))
    }
}

/// `Style`.
#[derive(Default)]
pub struct Style {
    padding: Option<Padding>,
    border: Option<Border>,
    background_color: Option<Color>,
    foreground_color: Option<Color>,
    bold: Option<bool>,
    dim: Option<bool>,
    italic: Option<bool>,
    strikethrough: Option<bool>,
    underline: Option<bool>,
    reverse: Option<bool>,
    direction: Option<Direction>,
    gap: Option<i64>,
    hidden: Option<bool>,
    cursor_shape: Option<CursorShape>,
    text_align: Option<TextAlign>,
    font: Option<String>,
    max_columns: Option<i64>,
    align: Option<Align>,
    vertical_align: Option<VerticalAlign>,
    flex: Option<i64>,
    ansi: OnceCell<AnsiCodes>,
}

impl Clone for Style {
    /// `clone`: the computed ANSI codes are not kept (`__clone()`).
    fn clone(&self) -> Self {
        Self {
            padding: self.padding,
            border: self.border.clone(),
            background_color: self.background_color.clone(),
            foreground_color: self.foreground_color.clone(),
            bold: self.bold,
            dim: self.dim,
            italic: self.italic,
            strikethrough: self.strikethrough,
            underline: self.underline,
            reverse: self.reverse,
            direction: self.direction,
            gap: self.gap,
            hidden: self.hidden,
            cursor_shape: self.cursor_shape,
            text_align: self.text_align,
            font: self.font.clone(),
            max_columns: self.max_columns,
            align: self.align,
            vertical_align: self.vertical_align,
            flex: self.flex,
            ansi: OnceCell::new(),
        }
    }
}

impl PartialEq for Style {
    fn eq(&self, other: &Self) -> bool {
        self.padding == other.padding
            && self.border == other.border
            && self.background_color == other.background_color
            && self.foreground_color == other.foreground_color
            && self.bold == other.bold
            && self.dim == other.dim
            && self.italic == other.italic
            && self.strikethrough == other.strikethrough
            && self.underline == other.underline
            && self.reverse == other.reverse
            && self.direction == other.direction
            && self.gap == other.gap
            && self.hidden == other.hidden
            && self.cursor_shape == other.cursor_shape
            && self.text_align == other.text_align
            && self.font == other.font
            && self.max_columns == other.max_columns
            && self.align == other.align
            && self.vertical_align == other.vertical_align
            && self.flex == other.flex
    }
}

impl Eq for Style {}

impl fmt::Debug for Style {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Style")
            .field("padding", &self.padding)
            .field("border", &self.border)
            .field("background", &self.background_color)
            .field("color", &self.foreground_color)
            .field("bold", &self.bold)
            .field("dim", &self.dim)
            .field("italic", &self.italic)
            .field("strikethrough", &self.strikethrough)
            .field("underline", &self.underline)
            .field("reverse", &self.reverse)
            .field("direction", &self.direction)
            .field("gap", &self.gap)
            .field("hidden", &self.hidden)
            .field("cursor_shape", &self.cursor_shape)
            .field("text_align", &self.text_align)
            .field("font", &self.font)
            .field("max_columns", &self.max_columns)
            .field("align", &self.align)
            .field("vertical_align", &self.vertical_align)
            .field("flex", &self.flex)
            .finish_non_exhaustive()
    }
}

macro_rules! getter {
    ($(#[$doc:meta] $name:ident: $field:ident -> $ty:ty;)*) => {
        $(
            #[$doc]
            pub fn $name(&self) -> $ty {
                self.$field
            }
        )*
    };
}

macro_rules! with_flag {
    ($(#[$doc:meta] $name:ident: $field:ident;)*) => {
        $(
            #[$doc]
            #[must_use]
            pub fn $name(&self, value: bool) -> Self {
                let mut clone = self.clone();
                clone.$field = Some(value);
                clone
            }
        )*
    };
}

impl Style {
    /// `new Style()`: every property unset. Set properties with the
    /// `with_*()` methods, as the constructor's named arguments do.
    pub fn new() -> Self {
        Self::default()
    }

    /// `getBackground()`.
    pub fn get_background(&self) -> Option<&Color> {
        self.background_color.as_ref()
    }

    /// `getColor()`.
    pub fn get_color(&self) -> Option<&Color> {
        self.foreground_color.as_ref()
    }

    /// `getPadding()`.
    pub fn get_padding(&self) -> Option<&Padding> {
        self.padding.as_ref()
    }

    /// `getBorder()`.
    pub fn get_border(&self) -> Option<&Border> {
        self.border.as_ref()
    }

    /// `getFont()`.
    pub fn get_font(&self) -> Option<&str> {
        self.font.as_deref()
    }

    getter! {
        /// `getBold()`.
        get_bold: bold -> Option<bool>;
        /// `getDim()`.
        get_dim: dim -> Option<bool>;
        /// `getItalic()`.
        get_italic: italic -> Option<bool>;
        /// `getStrikethrough()`.
        get_strikethrough: strikethrough -> Option<bool>;
        /// `getUnderline()`.
        get_underline: underline -> Option<bool>;
        /// `getReverse()`.
        get_reverse: reverse -> Option<bool>;
        /// `getDirection()`.
        get_direction: direction -> Option<Direction>;
        /// `getGap()`.
        get_gap: gap -> Option<i64>;
        /// `getHidden()`.
        get_hidden: hidden -> Option<bool>;
        /// `getCursorShape()`.
        get_cursor_shape: cursor_shape -> Option<CursorShape>;
        /// `getTextAlign()`.
        get_text_align: text_align -> Option<TextAlign>;
        /// `getMaxColumns()`.
        get_max_columns: max_columns -> Option<i64>;
        /// `getAlign()`.
        get_align: align -> Option<Align>;
        /// `getVerticalAlign()`.
        get_vertical_align: vertical_align -> Option<VerticalAlign>;
        /// `getFlex()`.
        get_flex: flex -> Option<i64>;
    }

    /// `isPlain()`: whether no color or text attribute is set.
    pub fn is_plain(&self) -> bool {
        self.background_color.is_none()
            && self.foreground_color.is_none()
            && self.bold.is_none()
            && self.dim.is_none()
            && self.italic.is_none()
            && self.strikethrough.is_none()
            && self.underline.is_none()
            && self.reverse.is_none()
    }

    /// `Style::padding($padding)`.
    pub fn padding(padding: Padding) -> Self {
        Self {
            padding: Some(padding),
            ..Self::default()
        }
    }

    /// `Style::border($border, $pattern, $color)` with an array.
    pub fn border(
        border: &[i64],
        pattern: Option<PatternValue>,
        color: Option<ColorValue>,
    ) -> Result<Self> {
        Ok(Self {
            border: Some(Border::from_array(border, pattern, color)?),
            ..Self::default()
        })
    }

    /// `Style::mergeAll($styles)`: each property from the last style that
    /// sets it.
    pub fn merge_all<'a>(styles: impl IntoIterator<Item = &'a Self>) -> Self {
        let mut merged = Self::new();
        for style in styles {
            macro_rules! take {
                ($($field:ident),*) => {
                    $(
                        if style.$field.is_some() {
                            merged.$field.clone_from(&style.$field);
                        }
                    )*
                };
            }
            take!(
                padding,
                border,
                background_color,
                foreground_color,
                bold,
                dim,
                italic,
                strikethrough,
                underline,
                reverse,
                direction,
                gap,
                hidden,
                cursor_shape,
                text_align,
                font,
                max_columns,
                align,
                vertical_align,
                flex
            );
        }

        merged
    }

    /// `withPadding($padding)`.
    #[must_use]
    pub fn with_padding(&self, padding: Padding) -> Self {
        let mut clone = self.clone();
        clone.padding = Some(padding);
        clone
    }

    /// `withPadding([...])`.
    pub fn with_padding_array(&self, padding: &[i64]) -> Result<Self> {
        Ok(self.with_padding(Padding::from_array(padding)?))
    }

    /// `withBorder($border)` with a border.
    #[must_use]
    pub fn with_border(&self, border: Border) -> Self {
        let mut clone = self.clone();
        clone.border = Some(border);
        clone
    }

    /// `withBorder([...], $pattern, $color)`.
    pub fn with_border_array(
        &self,
        border: &[i64],
        pattern: Option<PatternValue>,
        color: Option<ColorValue>,
    ) -> Result<Self> {
        Ok(self.with_border(Border::from_array(border, pattern, color)?))
    }

    /// `withBorderPattern($pattern)`.
    pub fn with_border_pattern(&self, pattern: Option<PatternValue>) -> Result<Self> {
        let border = match &self.border {
            Some(border) => border.clone(),
            None => Border::new(0, 0, 0, 0, None, None)?,
        };
        Ok(self.with_border(border.with_pattern(pattern)?))
    }

    /// `withBorderColor($color)`.
    pub fn with_border_color(&self, color: Option<ColorValue>) -> Result<Self> {
        let border = match &self.border {
            Some(border) => border.clone(),
            None => Border::new(0, 0, 0, 0, None, None)?,
        };
        Ok(self.with_border(border.with_color(color)?))
    }

    /// `withBackground($background)`.
    pub fn with_background(&self, background: impl Into<ColorValue>) -> Result<Self> {
        let mut clone = self.clone();
        clone.background_color = Some(Color::from_value(background)?);
        Ok(clone)
    }

    /// `withBackground(null)`.
    #[must_use]
    pub fn without_background(&self) -> Self {
        let mut clone = self.clone();
        clone.background_color = None;
        clone
    }

    /// `withColor($color)`.
    pub fn with_color(&self, color: impl Into<ColorValue>) -> Result<Self> {
        let mut clone = self.clone();
        clone.foreground_color = Some(Color::from_value(color)?);
        Ok(clone)
    }

    /// `withColor(null)`.
    #[must_use]
    pub fn without_color(&self) -> Self {
        let mut clone = self.clone();
        clone.foreground_color = None;
        clone
    }

    with_flag! {
        /// `withBold($bold = true)`.
        with_bold: bold;
        /// `withDim($dim = true)`.
        with_dim: dim;
        /// `withItalic($italic = true)`.
        with_italic: italic;
        /// `withStrikethrough($strikethrough = true)`.
        with_strikethrough: strikethrough;
        /// `withUnderline($underline = true)`.
        with_underline: underline;
        /// `withReverse($reverse = true)`.
        with_reverse: reverse;
        /// `withHidden($hidden = true)`.
        with_hidden: hidden;
    }

    /// `withDirection($direction)`.
    #[must_use]
    pub fn with_direction(&self, direction: Direction) -> Self {
        let mut clone = self.clone();
        clone.direction = Some(direction);
        clone
    }

    /// `withGap($gap)`: never negative.
    #[must_use]
    pub fn with_gap(&self, gap: i64) -> Self {
        let mut clone = self.clone();
        clone.gap = Some(gap.max(0));
        clone
    }

    /// `withCursorShape($cursorShape)`.
    #[must_use]
    pub fn with_cursor_shape(&self, cursor_shape: CursorShape) -> Self {
        let mut clone = self.clone();
        clone.cursor_shape = Some(cursor_shape);
        clone
    }

    /// `withTextAlign($textAlign)`.
    #[must_use]
    pub fn with_text_align(&self, text_align: TextAlign) -> Self {
        let mut clone = self.clone();
        clone.text_align = Some(text_align);
        clone
    }

    /// `withFont($font)`.
    #[must_use]
    pub fn with_font(&self, font: Option<&str>) -> Self {
        let mut clone = self.clone();
        clone.font = font.map(str::to_owned);
        clone
    }

    /// `withMaxColumns($maxColumns)`.
    #[must_use]
    pub fn with_max_columns(&self, max_columns: Option<i64>) -> Self {
        let mut clone = self.clone();
        clone.max_columns = max_columns;
        clone
    }

    /// `withAlign($align)`.
    #[must_use]
    pub fn with_align(&self, align: Align) -> Self {
        let mut clone = self.clone();
        clone.align = Some(align);
        clone
    }

    /// `withVerticalAlign($verticalAlign)`.
    #[must_use]
    pub fn with_vertical_align(&self, vertical_align: VerticalAlign) -> Self {
        let mut clone = self.clone();
        clone.vertical_align = Some(vertical_align);
        clone
    }

    /// `withFlex($flex)`: never negative.
    #[must_use]
    pub fn with_flex(&self, flex: Option<i64>) -> Self {
        let mut clone = self.clone();
        clone.flex = flex.map(|flex| flex.max(0));
        clone
    }

    /// `withoutLayoutProperties()`: the style without padding, border, gap,
    /// direction, hidden, cursor shape, text alignment, max columns,
    /// alignment and flex.
    #[must_use]
    pub fn without_layout_properties(&self) -> Self {
        let mut clone = self.clone();
        clone.padding = None;
        clone.border = None;
        clone.gap = None;
        clone.direction = None;
        clone.hidden = None;
        clone.cursor_shape = None;
        clone.text_align = None;
        clone.max_columns = None;
        clone.align = None;
        clone.vertical_align = None;
        clone.flex = None;
        clone
    }

    /// `getAnsiRestore()`: the sequence turning this style's attributes on.
    pub fn get_ansi_restore(&self) -> &str {
        &self.ansi().prefix
    }

    /// `apply($text)`: the text in this style, restoring the style's
    /// attributes after each sequence of the text that resets them.
    pub fn apply(&self, text: &[u8]) -> Vec<u8> {
        let ansi = self.ansi();
        let mut out = Vec::with_capacity(ansi.prefix.len() + text.len() + ansi.suffix.len());
        out.extend_from_slice(ansi.prefix.as_bytes());
        match &ansi.restore_params {
            Some(params) if text.windows(2).any(|w| w == b"\x1b[") => {
                restore_after_resets(text, ansi, params, &mut out);
            }
            _ => out.extend_from_slice(text),
        }
        out.extend_from_slice(ansi.suffix.as_bytes());
        out
    }

    fn ansi(&self) -> &AnsiCodes {
        self.ansi.get_or_init(|| self.compute_ansi_codes())
    }

    fn compute_ansi_codes(&self) -> AnsiCodes {
        let mut prefix = String::new();
        let mut suffix = String::new();
        let mut restore_codes: Vec<(u8, String)> = Vec::new();
        let mut set = |code: u8, sequence: String, prefix: &mut String| {
            prefix.push_str(&sequence);
            restore_codes.push((code, sequence));
        };

        if let Some(color) = &self.foreground_color {
            set(39, color.to_foreground_code(), &mut prefix);
            suffix.insert_str(0, Color::reset_foreground());
        }

        if let Some(color) = &self.background_color {
            set(49, color.to_background_code(), &mut prefix);
            suffix.insert_str(0, Color::reset_background());
        }

        // Bold (SGR 1) and dim (SGR 2) share the same reset code (SGR 22),
        // so they must be handled together. Emit the reset first, then
        // re-enable whichever attributes should be active.
        let mut intensity = if Some(false) == self.bold || Some(false) == self.dim {
            "\x1b[22m".to_owned()
        } else {
            String::new()
        };
        if Some(true) == self.bold {
            intensity.push_str("\x1b[1m");
        }
        if Some(true) == self.dim {
            intensity.push_str("\x1b[2m");
        }
        if !intensity.is_empty() {
            set(22, intensity, &mut prefix);
        }
        if Some(true) == self.bold || Some(true) == self.dim {
            suffix.insert_str(0, "\x1b[22m");
        }

        for (value, on, off) in [
            (self.italic, "\x1b[3m", 23),
            (self.strikethrough, "\x1b[9m", 29),
            (self.underline, "\x1b[4m", 24),
            (self.reverse, "\x1b[7m", 27),
        ] {
            match value {
                Some(true) => {
                    set(off, on.to_owned(), &mut prefix);
                    suffix.insert_str(0, &format!("\x1b[{off}m"));
                }
                Some(false) => set(off, format!("\x1b[{off}m"), &mut prefix),
                None => {}
            }
        }

        let restore_params = if restore_codes.is_empty() {
            None
        } else {
            let mut codes: Vec<String> = restore_codes.iter().map(|(c, _)| c.to_string()).collect();
            codes.push("4:0".to_owned());
            for (code, reset) in RESET_CODES {
                if restore_codes.iter().any(|(c, _)| c == reset) {
                    codes.push((*code).to_owned());
                }
            }
            Some(codes)
        };

        AnsiCodes {
            prefix,
            suffix,
            restore_codes,
            restore_params,
        }
    }
}

/// The SGR sequences `restorePattern` matches: `ESC [ params m`, where the
/// parameters are digits, `:` and `;`, and one `;`-separated field is
/// empty, `0` or one of `codes`.
fn match_restore_sequence<'t>(text: &'t [u8], at: usize, codes: &[String]) -> Option<&'t [u8]> {
    let rest = text.get(at + 2..)?;
    let end = rest
        .iter()
        .position(|b| !(b.is_ascii_digit() || b":;".contains(b)))?;
    if rest[end] != b'm' {
        return None;
    }
    let params = &rest[..end];
    params
        .split(|&b| b == b';')
        .any(|field| {
            field.is_empty() || field == b"0" || codes.iter().any(|c| c.as_bytes() == field)
        })
        .then_some(params)
}

fn restore_after_resets(text: &[u8], ansi: &AnsiCodes, codes: &[String], out: &mut Vec<u8>) {
    // The attributes the text turned on itself, by reset code.
    let mut opened: Vec<String> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i] == 0x1b
            && text.get(i + 1) == Some(&b'[')
            && let Some(params) = match_restore_sequence(text, i, codes)
        {
            let length = 2 + params.len() + 1;
            out.extend_from_slice(&text[i..i + length]);
            restore_for(params, ansi, &mut opened, out);
            i += length;
            continue;
        }
        out.push(text[i]);
        i += 1;
    }
}

/// What to write after one matched sequence: the codes it reset that the
/// text did not open itself.
fn restore_for(params: &[u8], ansi: &AnsiCodes, opened: &mut Vec<String>, out: &mut Vec<u8>) {
    let all: Vec<(String, String)> = ansi
        .restore_codes
        .iter()
        .map(|(c, s)| (c.to_string(), s.clone()))
        .collect();
    // PHP array semantics: keys in insertion order.
    let mut restore: Vec<(String, String)> = Vec::new();
    let params: Vec<String> = params
        .split(|&b| b == b';')
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect();
    let mut i = 0;
    while i < params.len() {
        let param = if params[i] == "4:0" {
            "24"
        } else {
            params[i].as_str()
        };
        if param.is_empty() || param == "0" {
            opened.clear();
            restore.clone_from(&all);
        } else if let Some((_, sequence)) = ansi.restore_code(param) {
            if let Some(at) = opened.iter().position(|o| o == param) {
                opened.remove(at);
                if !restore.iter().any(|(k, _)| k == param) {
                    restore.push((param.to_owned(), sequence.to_owned()));
                }
            } else if !opened.iter().any(|o| o == param) {
                opened.push(param.to_owned());
            }
        } else if let Some(reset) = reset_code(param) {
            let reset = reset.to_string();
            if ansi.restore_code(&reset).is_some() {
                if !opened.contains(&reset) {
                    opened.push(reset.clone());
                }
                restore.retain(|(k, _)| *k != reset);
            }
            // Skip the arguments of 256 and true colors, like 38;5;N or 48;2;R;G;B
            if matches!(param, "38" | "48" | "58") {
                i += match params.get(i + 1).map(String::as_str) {
                    Some("5") => 2,
                    Some("2") => 4,
                    _ => 0,
                };
            }
        }
        i += 1;
    }

    for (_, sequence) in restore {
        out.extend_from_slice(sequence.as_bytes());
    }
}

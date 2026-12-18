//! Port of `Symfony\Component\Tui\Style\Color`: a terminal color, named,
//! from the 256-color palette, or 24-bit.
//!
//! Upstream: symfony/tui Style/Color.php

use crate::exception::{Exception, Result};
use crate::style::ColorType;

/// The basic 16 ANSI color codes (foreground), with the `gray`/`grey`
/// aliases.
const BASIC_COLORS: &[(&str, u8)] = &[
    ("black", 30),
    ("red", 31),
    ("green", 32),
    ("yellow", 33),
    ("blue", 34),
    ("magenta", 35),
    ("cyan", 36),
    ("white", 37),
    ("default", 39),
    ("bright_black", 90),
    ("bright_red", 91),
    ("bright_green", 92),
    ("bright_yellow", 93),
    ("bright_blue", 94),
    ("bright_magenta", 95),
    ("bright_cyan", 96),
    ("bright_white", 97),
    // Aliases
    ("gray", 90),
    ("grey", 90),
];

/// The RGB values of the named colors (xterm's defaults).
const NAMED_RGB: &[(&str, [u8; 3])] = &[
    ("black", [0, 0, 0]),
    ("red", [205, 0, 0]),
    ("green", [0, 205, 0]),
    ("yellow", [205, 205, 0]),
    ("blue", [0, 0, 238]),
    ("magenta", [205, 0, 205]),
    ("cyan", [0, 205, 205]),
    ("white", [229, 229, 229]),
    ("default", [229, 229, 229]),
    ("bright_black", [127, 127, 127]),
    ("bright_red", [255, 0, 0]),
    ("bright_green", [0, 255, 0]),
    ("bright_yellow", [255, 255, 0]),
    ("bright_blue", [92, 92, 255]),
    ("bright_magenta", [255, 0, 255]),
    ("bright_cyan", [0, 255, 255]),
    ("bright_white", [255, 255, 255]),
    ("gray", [127, 127, 127]),
    ("grey", [127, 127, 127]),
];

/// The palette indexes 0 to 15, by name.
const PALETTE_NAMES: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

/// The red, green and blue components of a color (`toRgb()`'s array).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    /// `['r']`.
    pub r: i64,
    /// `['g']`.
    pub g: i64,
    /// `['b']`.
    pub b: i64,
}

/// What `Color::from()` takes: a color, a palette index or a name/hex
/// string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorValue {
    /// A color, taken as is.
    Color(Color),
    /// A palette index.
    Int(i64),
    /// A hex color (`#...`) or a color name.
    Str(String),
}

impl From<Color> for ColorValue {
    fn from(color: Color) -> Self {
        Self::Color(color)
    }
}

impl From<&Color> for ColorValue {
    fn from(color: &Color) -> Self {
        Self::Color(color.clone())
    }
}

impl From<i64> for ColorValue {
    fn from(index: i64) -> Self {
        Self::Int(index)
    }
}

impl From<&str> for ColorValue {
    fn from(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

impl From<String> for ColorValue {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

/// The value of a color, by type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Value {
    Named(String),
    Palette(u8),
    Hex(String),
}

/// `Color`: an immutable terminal color.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    value: Value,
}

impl Color {
    /// `Color::named($name)`: a basic ANSI color, by its name (case
    /// insensitive).
    pub fn named(name: &str) -> Result<Self> {
        let name = name.to_ascii_lowercase();
        if basic_code(&name).is_none() {
            return Err(Exception::InvalidArgument(format!(
                "Unknown color name: \"{name}\"."
            )));
        }

        Ok(Self {
            value: Value::Named(name),
        })
    }

    /// `Color::palette($index)`: a color of the 256-color palette.
    pub fn palette(index: i64) -> Result<Self> {
        match u8::try_from(index) {
            Ok(index) => Ok(Self {
                value: Value::Palette(index),
            }),
            Err(_) => Err(Exception::InvalidArgument(format!(
                "Color palette index must be 0-255, got: {index}"
            ))),
        }
    }

    /// `Color::hex($hex)`: a 24-bit color, as `#rrggbb` or `#rgb` (the `#`
    /// is optional).
    pub fn hex(hex: &str) -> Result<Self> {
        let mut hex = hex.trim_start_matches('#').to_owned();

        // Expand short form (#f50 -> #ff5500)
        if 3 == hex.len() {
            let b = hex.as_bytes();
            let expanded = [b[0], b[0], b[1], b[1], b[2], b[2]];
            hex = String::from_utf8_lossy(&expanded).into_owned();
        }

        if 6 != hex.len() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Exception::InvalidArgument(format!(
                "Invalid hex color: \"{hex}\"."
            )));
        }

        Ok(Self {
            value: Value::Hex(hex),
        })
    }

    /// `Color::rgb($r, $g, $b)`.
    pub fn rgb(r: i64, g: i64, b: i64) -> Result<Self> {
        if !(0..=255).contains(&r) || !(0..=255).contains(&g) || !(0..=255).contains(&b) {
            return Err(Exception::InvalidArgument(format!(
                "RGB values must be 0-255, got: {r}, {g}, {b}"
            )));
        }

        Ok(Self {
            value: Value::Hex(format!("{r:02x}{g:02x}{b:02x}")),
        })
    }

    /// `Color::from($color)`: a color as is, a palette index, a hex string
    /// (starting with `#`) or a name.
    pub fn from_value(color: impl Into<ColorValue>) -> Result<Self> {
        match color.into() {
            ColorValue::Color(color) => Ok(color),
            ColorValue::Int(index) => Self::palette(index),
            ColorValue::Str(color) if color.starts_with('#') => Self::hex(&color),
            ColorValue::Str(color) => Self::named(&color),
        }
    }

    /// The type of the color.
    pub fn color_type(&self) -> ColorType {
        match self.value {
            Value::Named(_) => ColorType::Named,
            Value::Palette(_) => ColorType::Palette,
            Value::Hex(_) => ColorType::Hex,
        }
    }

    /// `toRgb()`.
    pub fn to_rgb(&self) -> Rgb {
        match &self.value {
            Value::Named(name) => named_to_rgb(name),
            Value::Palette(index) => palette_to_rgb(*index),
            Value::Hex(hex) => hex_to_rgb(hex),
        }
    }

    /// `mix($color, $percentage)`: this color moved `$percentage` percent
    /// toward `$color`.
    pub fn mix(&self, color: impl Into<ColorValue>, percentage: i64) -> Result<Self> {
        if !(0..=100).contains(&percentage) {
            return Err(Exception::InvalidArgument(format!(
                "Percentage must be 0-100, got: {percentage}"
            )));
        }

        let color = Self::from_value(color)?;
        let base = self.to_rgb();
        let other = color.to_rgb();
        #[expect(clippy::cast_precision_loss, reason = "a percentage, at most 100")]
        let factor = percentage as f64 / 100.0;
        let channel = |a: i64, b: i64| -> i64 {
            #[expect(clippy::cast_precision_loss, reason = "a channel, 0 to 255")]
            let mixed = (a as f64 * (1.0 - factor) + b as f64 * factor).round();
            #[expect(clippy::cast_possible_truncation, reason = "(int) of 0 to 255")]
            let mixed = mixed as i64;
            mixed
        };

        Self::rgb(
            channel(base.r, other.r),
            channel(base.g, other.g),
            channel(base.b, other.b),
        )
    }

    /// `tint($percentage)`: mixed with white.
    pub fn tint(&self, percentage: i64) -> Result<Self> {
        self.mix("#ffffff", percentage)
    }

    /// `shade($percentage)`: mixed with black.
    pub fn shade(&self, percentage: i64) -> Result<Self> {
        self.mix("#000000", percentage)
    }

    /// `scale($percentage)`: shaded when positive, tinted when negative.
    pub fn scale(&self, percentage: i64) -> Result<Self> {
        if percentage > 0 {
            self.shade(percentage)
        } else {
            self.tint(-percentage)
        }
    }

    /// `Color::fromSgrForeground($code)`: the palette color of a basic SGR
    /// foreground code (30-37, 90-97).
    pub fn from_sgr_foreground(code: i64) -> Option<Self> {
        match code {
            30..=37 => Self::palette(code - 30).ok(),
            90..=97 => Self::palette(code - 90 + 8).ok(),
            _ => None,
        }
    }

    /// `Color::fromSgrBackground($code)`: the palette color of a basic SGR
    /// background code (40-47, 100-107).
    pub fn from_sgr_background(code: i64) -> Option<Self> {
        match code {
            40..=47 => Self::palette(code - 40).ok(),
            100..=107 => Self::palette(code - 100 + 8).ok(),
            _ => None,
        }
    }

    /// `toHex()`: `#rrggbb`.
    pub fn to_hex(&self) -> String {
        let rgb = self.to_rgb();
        format!("#{:02x}{:02x}{:02x}", rgb.r, rgb.g, rgb.b)
    }

    /// `toForegroundCode()`: the SGR sequence setting this foreground.
    pub fn to_foreground_code(&self) -> String {
        match &self.value {
            Value::Named(name) => format!("\x1b[{}m", basic_code(name).unwrap_or(39)),
            Value::Palette(index) => format!("\x1b[38;5;{index}m"),
            Value::Hex(hex) => {
                let rgb = hex_to_rgb(hex);
                format!("\x1b[38;2;{};{};{}m", rgb.r, rgb.g, rgb.b)
            }
        }
    }

    /// `toBackgroundCode()`: the SGR sequence setting this background.
    pub fn to_background_code(&self) -> String {
        match &self.value {
            Value::Named(name) => {
                format!("\x1b[{}m", u16::from(basic_code(name).unwrap_or(39)) + 10)
            }
            Value::Palette(index) => format!("\x1b[48;5;{index}m"),
            Value::Hex(hex) => {
                let rgb = hex_to_rgb(hex);
                format!("\x1b[48;2;{};{};{}m", rgb.r, rgb.g, rgb.b)
            }
        }
    }

    /// `Color::resetForeground()`.
    pub fn reset_foreground() -> &'static str {
        "\x1b[39m"
    }

    /// `Color::resetBackground()`.
    pub fn reset_background() -> &'static str {
        "\x1b[49m"
    }
}

fn basic_code(name: &str) -> Option<u8> {
    BASIC_COLORS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, code)| code)
}

fn named_to_rgb(name: &str) -> Rgb {
    let [r, g, b] = NAMED_RGB
        .iter()
        .find(|(n, _)| *n == name)
        .map_or([0, 0, 0], |&(_, rgb)| rgb);
    Rgb {
        r: r.into(),
        g: g.into(),
        b: b.into(),
    }
}

fn palette_to_rgb(index: u8) -> Rgb {
    // 0–15: basic 16 colors
    if index < 16 {
        return named_to_rgb(PALETTE_NAMES[usize::from(index)]);
    }

    // 16–231: 6×6×6 color cube
    if index < 232 {
        let i = usize::from(index - 16);
        let levels = [0, 95, 135, 175, 215, 255];
        return Rgb {
            r: levels[i / 36],
            g: levels[(i % 36) / 6],
            b: levels[i % 6],
        };
    }

    // 232–255: grayscale ramp
    let level = 8 + 10 * (i64::from(index) - 232);
    Rgb {
        r: level,
        g: level,
        b: level,
    }
}

fn hex_to_rgb(hex: &str) -> Rgb {
    let channel = |at: usize| {
        hex.get(at..at + 2)
            .and_then(|digits| i64::from_str_radix(digits, 16).ok())
            .unwrap_or(0)
    };
    Rgb {
        r: channel(0),
        g: channel(2),
        b: channel(4),
    }
}

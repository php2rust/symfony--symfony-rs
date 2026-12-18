//! `Symfony\Component\Tui\Widget\Figlet\FigletRenderer`: renders text as
//! `FIGlet` ASCII art.
//!
//! Upstream: symfony/tui Widget/Figlet/FigletRenderer.php

use super::FigletFont;
use crate::Result;
use crate::php::{Unit, rtrim, units};
use crate::style::{Color, ColorValue};

/// `FigletRenderer`.
#[derive(Debug, Clone, Copy)]
pub struct FigletRenderer<'a> {
    font: &'a FigletFont,
}

impl<'a> FigletRenderer<'a> {
    /// `new FigletRenderer($font)`.
    #[must_use]
    pub const fn new(font: &'a FigletFont) -> Self {
        Self { font }
    }

    /// Render the text, one line per row of the font, trailing blanks
    /// trimmed and trailing blank lines removed; with a color, each line
    /// that is not empty is colored.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an invalid color.
    pub fn render(self, text: &[u8], color: Option<ColorValue>) -> Result<Vec<Vec<u8>>> {
        if text.is_empty() {
            return Ok(Vec::new());
        }

        let height = usize::try_from(self.font.get_height()).unwrap_or(0);
        let mut output_lines = vec![Vec::new(); height];

        for unit in units(text) {
            // mb_ord() of an invalid sequence is false, which reads as 0.
            let codepoint = match unit {
                Unit::Char(c, _) => i64::from(u32::from(c)),
                Unit::Invalid(_) => 0,
            };
            let char_lines = self.font.get_character(codepoint);
            for (line, char_line) in output_lines.iter_mut().zip(char_lines) {
                line.extend_from_slice(&char_line);
            }
        }

        let mut output_lines: Vec<Vec<u8>> = output_lines
            .iter()
            .map(|line| rtrim(line).to_vec())
            .collect();

        while output_lines.last().is_some_and(Vec::is_empty) {
            output_lines.pop();
        }

        if let Some(color) = color {
            let fg_code = Color::from_value(color)?.to_foreground_code();
            for line in &mut output_lines {
                if !line.is_empty() {
                    let mut colored = fg_code.as_bytes().to_vec();
                    colored.append(line);
                    colored.extend_from_slice(b"\x1b[0m");
                    *line = colored;
                }
            }
        }

        Ok(output_lines)
    }
}

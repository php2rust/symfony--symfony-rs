//! `Symfony\Component\Tui\Widget\TextWidget`: text, wrapped or truncated
//! to the width, or drawn with a `FIGlet` font when the style names one.
//!
//! Upstream: symfony/tui Widget/TextWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::figlet::FigletRenderer;
use super::{AbstractWidget, Lines, Widget};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::ansi::text_wrapper::TextWrapper;
use crate::php::trim;
use crate::render::RenderContext;

/// `TextWidget`.
pub struct TextWidget {
    base: AbstractWidget,
    text: RefCell<Vec<u8>>,
    truncate: Cell<bool>,
}

impl TextWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\TextWidget";

    /// `new TextWidget($text)`: wrapped to the width.
    #[must_use]
    pub fn new(text: impl Into<Vec<u8>>) -> Rc<Self> {
        Self::with_truncate(text, false)
    }

    /// `new TextWidget($text, $truncate)`: with `truncate`, each line is
    /// cut to the width instead of wrapped.
    #[must_use]
    pub fn with_truncate(text: impl Into<Vec<u8>>, truncate: bool) -> Rc<Self> {
        AbstractWidget::share(Self::with_hierarchy(&[Self::CLASS], text, truncate))
    }

    /// The text part of a widget whose class extends `TextWidget`:
    /// `class_hierarchy` starts with `TextWidget`.
    #[must_use]
    pub fn with_hierarchy(
        class_hierarchy: &'static [&'static str],
        text: impl Into<Vec<u8>>,
        truncate: bool,
    ) -> Self {
        Self {
            base: AbstractWidget::new(class_hierarchy),
            text: RefCell::new(text.into()),
            truncate: Cell::new(truncate),
        }
    }

    /// `setText()`.
    pub fn set_text(&self, text: impl Into<Vec<u8>>) -> &Self {
        let text = text.into();
        if *self.text.borrow() != text {
            self.text.replace(text);
            self.base.invalidate();
        }
        self
    }

    /// `getText()`.
    #[must_use]
    pub fn get_text(&self) -> Vec<u8> {
        self.text.borrow().clone()
    }

    fn render_text(&self, text: &[u8], context: &RenderContext) -> Lines {
        let mut normalized_text = Vec::with_capacity(text.len());
        for &b in text {
            if b == b'\t' {
                normalized_text.extend_from_slice(&[b' '; AnsiUtils::TAB_WIDTH]);
            } else {
                normalized_text.push(b);
            }
        }

        // The context already has the inner dimensions.
        let content_columns = context.get_columns();

        let processed_lines = if self.truncate.get() {
            split_lines(&normalized_text)
                .into_iter()
                .map(|line| AnsiUtils::truncate_to_width(line, content_columns, b"...", false))
                .collect()
        } else {
            TextWrapper::wrap_text_with_ansi(&normalized_text, content_columns)
        };

        if processed_lines.is_empty() {
            vec![Vec::new()]
        } else {
            processed_lines
        }
    }

    fn render_figlet(text: &[u8], context: &RenderContext, font_name: &str) -> Result<Lines> {
        let font = context.get_font_registry().get(font_name)?;
        let lines = FigletRenderer::new(&font).render(text, None)?;

        // Truncate the lines wider than the columns (ANSI-aware).
        let columns = context.get_columns();
        Ok(lines
            .into_iter()
            .map(|line| {
                if i64::try_from(AnsiUtils::visible_width(&line)).unwrap_or(i64::MAX) > columns {
                    AnsiUtils::truncate_to_width(&line, columns, b"", false)
                } else {
                    line
                }
            })
            .collect())
    }
}

impl Widget for TextWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let text = self.get_text();

        // Nothing to render without actual text.
        if text.is_empty() || trim(&text).is_empty() {
            return Ok(Vec::new());
        }

        if let Some(font) = context.get_style().get_font() {
            return Self::render_figlet(&text, context, font);
        }

        Ok(self.render_text(&text, context))
    }
}

/// `preg_split('/\r\n|\r|\n/', $text)`.
fn split_lines(text: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < text.len() {
        match text[at] {
            b'\r' if text.get(at + 1) == Some(&b'\n') => {
                lines.push(&text[start..at]);
                at += 2;
                start = at;
            }
            b'\r' | b'\n' => {
                lines.push(&text[start..at]);
                at += 1;
                start = at;
            }
            _ => at += 1,
        }
    }
    lines.push(&text[start..]);
    lines
}

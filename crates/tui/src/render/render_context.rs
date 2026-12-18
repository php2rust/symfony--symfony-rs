//! `Symfony\Component\Tui\Render\RenderContext`: what a widget renders
//! into: the columns and rows it has, its resolved style and the fonts.
//!
//! Upstream: symfony/tui Render/RenderContext.php
#![expect(
    clippy::disallowed_types,
    reason = "the style and the font registry are shared by every context of a render, as PHP objects"
)]

use std::rc::Rc;

use crate::style::Style;
use crate::widget::figlet::FontRegistry;

/// `RenderContext`.
#[derive(Debug, Clone)]
pub struct RenderContext {
    columns: i64,
    rows: i64,
    style: Rc<Style>,
    font_registry: Rc<FontRegistry>,
    fill_rows: bool,
}

impl RenderContext {
    /// `new RenderContext($columns, $rows)`: no style, the bundled fonts.
    #[must_use]
    pub fn new(columns: i64, rows: i64) -> Self {
        Self::with(columns, rows, None, None, false)
    }

    /// `new RenderContext($columns, $rows, $style, $fontRegistry, $fillRows)`.
    #[must_use]
    pub fn with(
        columns: i64,
        rows: i64,
        style: Option<Rc<Style>>,
        font_registry: Option<Rc<FontRegistry>>,
        fill_rows: bool,
    ) -> Self {
        Self {
            columns,
            rows,
            style: style.unwrap_or_default(),
            font_registry: font_registry.unwrap_or_default(),
            fill_rows,
        }
    }

    /// `getColumns()`.
    #[must_use]
    pub const fn get_columns(&self) -> i64 {
        self.columns
    }

    /// `getRows()`.
    #[must_use]
    pub const fn get_rows(&self) -> i64 {
        self.rows
    }

    /// `getStyle()`.
    #[must_use]
    pub const fn get_style(&self) -> &Rc<Style> {
        &self.style
    }

    /// `getFontRegistry()`.
    #[must_use]
    pub const fn get_font_registry(&self) -> &Rc<FontRegistry> {
        &self.font_registry
    }

    /// `shouldFillRows()`.
    #[must_use]
    pub const fn should_fill_rows(&self) -> bool {
        self.fill_rows
    }

    /// `withColumns()`: the fill flag is kept.
    #[must_use]
    pub fn with_columns(&self, columns: i64) -> Self {
        Self {
            columns,
            ..self.clone()
        }
    }

    /// `withRows()`: the fill flag is dropped, as upstream does.
    #[must_use]
    pub fn with_rows(&self, rows: i64) -> Self {
        Self {
            rows,
            fill_rows: false,
            ..self.clone()
        }
    }

    /// `withSize()`: the fill flag is dropped, as upstream does.
    #[must_use]
    pub fn with_size(&self, columns: i64, rows: i64) -> Self {
        Self {
            columns,
            rows,
            fill_rows: false,
            ..self.clone()
        }
    }

    /// `withStyle()`: the fill flag is kept.
    #[must_use]
    pub fn with_style(&self, style: Rc<Style>) -> Self {
        Self {
            style,
            ..self.clone()
        }
    }
}

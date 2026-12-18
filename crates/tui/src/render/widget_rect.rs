//! `Symfony\Component\Tui\Render\WidgetRect`: the absolute position and
//! size of a rendered widget on screen.
//!
//! Coordinates are in terminal character cells, with (0, 0) at the
//! top-left.
//!
//! Upstream: symfony/tui Render/WidgetRect.php

/// Widget-relative coordinates: `array{row: int, col: int}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelativePosition {
    /// `row`.
    pub row: i64,
    /// `col`.
    pub col: i64,
}

/// `WidgetRect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetRect {
    /// `row`.
    pub row: i64,
    /// `col`.
    pub col: i64,
    /// `columns`.
    pub columns: i64,
    /// `rows`.
    pub rows: i64,
}

impl WidgetRect {
    /// `new WidgetRect($row, $col, $columns, $rows)`.
    #[must_use]
    pub fn new(row: i64, col: i64, columns: i64, rows: i64) -> Self {
        Self {
            row,
            col,
            columns,
            rows,
        }
    }

    /// Check if the given screen coordinates (0-indexed) are within this
    /// rect.
    #[must_use]
    pub fn contains(&self, row: i64, col: i64) -> bool {
        // PHP sums past the int range as floats; i128 holds every sum.
        row >= self.row
            && i128::from(row) < i128::from(self.row) + i128::from(self.rows)
            && col >= self.col
            && i128::from(col) < i128::from(self.col) + i128::from(self.columns)
    }

    /// Convert absolute screen coordinates to widget-relative coordinates.
    ///
    /// A difference past the int range, a float in PHP, saturates.
    #[must_use]
    pub const fn to_relative(self, row: i64, col: i64) -> RelativePosition {
        RelativePosition {
            row: row.saturating_sub(self.row),
            col: col.saturating_sub(self.col),
        }
    }
}

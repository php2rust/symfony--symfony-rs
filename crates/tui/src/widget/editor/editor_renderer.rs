//! `Symfony\Component\Tui\Widget\Editor\EditorRenderer`.
//!
//! Upstream: symfony/tui Widget/Editor/EditorRenderer.php

use super::editor_viewport::Viewport;
use crate::ansi::AnsiUtils;
use crate::ansi::text_wrapper::TextWrapper;
use crate::php::{grapheme_str_split, rtrim};
use crate::style::{CursorShape, Style};

/// A logical line rendered by `renderLine()`.
struct RenderedLine {
    /// `['lines']`: the display lines (one or more if wrapped).
    lines: Vec<Vec<u8>>,
    /// `['cursor_row']`: which of them carries the cursor.
    cursor_row: Option<usize>,
}

/// `EditorRenderer`: renders editor content lines with cursor and
/// word-wrap.
///
/// This is a stateless helper: all state (document content, cursor position,
/// scroll offset) is passed in from the `EditorWidget`.
#[derive(Clone, Debug, Default)]
pub struct EditorRenderer;

impl EditorRenderer {
    /// `new EditorRenderer()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `render($lines, $viewport, $cursorLine, $cursorCol, $columns,
    /// $maxDisplayRows, $verticallyExpanded, $focused, $cursorShape,
    /// $frameStyle)`: render the full editor output: borders + content
    /// lines + padding.
    ///
    /// `lines` are the document lines, `viewport` the viewport parameters,
    /// `cursor_col` the cursor column (a byte offset in its line),
    /// `columns` the terminal columns, `vertically_expanded` whether to fill
    /// all rows, `focused` whether the editor has focus, `frame_style` the
    /// style for borders.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parameters of upstream's render()"
    )]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of upstream's render()"
    )]
    #[expect(
        clippy::unused_self,
        reason = "an instance method upstream: EditorWidget holds a renderer"
    )]
    #[must_use]
    pub fn render<L: AsRef<[u8]>>(
        &self,
        lines: &[L],
        viewport: &Viewport,
        cursor_line: usize,
        cursor_col: usize,
        columns: i64,
        max_display_rows: usize,
        vertically_expanded: bool,
        focused: bool,
        cursor_shape: CursorShape,
        frame_style: &Style,
    ) -> Vec<Vec<u8>> {
        let mut result = Vec::new();

        // Top border (with scroll indicator if scrolled down)
        result.push(Self::render_frame_row(
            viewport.lines_above,
            "↑",
            columns,
            frame_style,
        ));

        // Render visible lines
        let mut content_rows: Vec<Vec<u8>> = Vec::new();
        let mut cursor_row = None;
        for i in 0..viewport.visible_line_count {
            let line_index = viewport.scroll_offset + i;
            let line = lines.get(line_index).map_or(&[][..], AsRef::as_ref);
            let is_cursor_line = line_index == cursor_line;

            let rendered = Self::render_line(
                line,
                is_cursor_line,
                cursor_col,
                columns,
                cursor_shape,
                focused,
            );
            if let Some(row) = rendered.cursor_row {
                cursor_row = Some(content_rows.len() + row);
            }
            content_rows.extend(rendered.lines);
        }

        // The viewport hands back whole logical lines and always keeps at
        // least one, so the cursor line is drawn even when it wraps to more
        // rows than the editor was given. Show the window of rows the cursor
        // is in rather than every one of them, which would run the editor
        // past its own frame and push whatever is laid out below off screen.
        if content_rows.len() > max_display_rows {
            let start = match cursor_row {
                Some(cursor_row) if cursor_row >= max_display_rows => {
                    (cursor_row - max_display_rows + 1).min(content_rows.len() - max_display_rows)
                }
                _ => 0,
            };
            content_rows = content_rows
                .drain(start..start + max_display_rows)
                .collect();
        }

        let display_rows_rendered = content_rows.len();
        result.extend(content_rows);

        // In fill mode, pad with empty rows to fill the allocated space
        if vertically_expanded && display_rows_rendered < max_display_rows {
            let empty_line = b" ".repeat(usize::try_from(columns).unwrap_or(0));
            for _ in display_rows_rendered..max_display_rows {
                result.push(empty_line.clone());
            }
        }

        // Bottom border (with scroll indicator if more content below)
        result.push(Self::render_frame_row(
            viewport.lines_below,
            "↓",
            columns,
            frame_style,
        ));

        result
    }

    /// `renderFrameRow()`: render one frame row, carrying the count of
    /// lines hidden in that direction when there are any.
    fn render_frame_row(
        hidden_lines: usize,
        arrow: &str,
        columns: i64,
        frame_style: &Style,
    ) -> Vec<u8> {
        let width = usize::try_from(columns).unwrap_or(0);
        if hidden_lines < 1 {
            return frame_style.apply("─".repeat(width).as_bytes());
        }

        // The indicator has a width of its own, and a pane can be narrower
        // than that. Padding it out to the frame is only half the job: what
        // does not fit has to come off, or the row runs past the box and the
        // Renderer rejects it.
        let indicator = format!("─── {arrow} {hidden_lines} more ");
        let indicator_width = AnsiUtils::visible_width(indicator.as_bytes());

        if indicator_width > width {
            return frame_style.apply(&AnsiUtils::truncate_to_width(
                indicator.as_bytes(),
                columns,
                b"",
                false,
            ));
        }

        frame_style.apply(format!("{indicator}{}", "─".repeat(width - indicator_width)).as_bytes())
    }

    /// `renderLine()`: render a logical line, possibly wrapped into
    /// multiple display lines.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of upstream's renderLine()"
    )]
    fn render_line(
        line: &[u8],
        is_cursor_line: bool,
        cursor_col: usize,
        columns: i64,
        cursor_shape: CursorShape,
        focused: bool,
    ) -> RenderedLine {
        let chunks = TextWrapper::wrap_line_into_chunks(line, columns);
        let width = usize::try_from(columns).unwrap_or(0);

        let mut result = Vec::new();
        let mut cursor_row = None;
        let chunk_count = chunks.len();

        for (i, chunk) in chunks.iter().enumerate() {
            let chunk_text = &chunk.text;
            let mut display_line = rtrim(chunk_text).to_vec();
            let is_last_chunk = i == chunk_count - 1;

            // Determine if the cursor is in this chunk
            let mut has_cursor = false;
            let mut cursor_pos_in_chunk = 0;

            if is_cursor_line {
                if is_last_chunk {
                    if cursor_col >= chunk.start_index {
                        has_cursor = true;
                        cursor_pos_in_chunk = cursor_col - chunk.start_index;
                    }
                } else if cursor_col >= chunk.start_index && cursor_col < chunk.end_index {
                    has_cursor = true;
                    cursor_pos_in_chunk = cursor_col - chunk.start_index;
                }
            }

            if has_cursor {
                cursor_row.get_or_insert(result.len());
                display_line = Self::render_cursor_in_chunk(
                    chunk_text,
                    cursor_pos_in_chunk,
                    width,
                    cursor_shape,
                    focused,
                );
            }

            // A grapheme cannot be split, so a chunk still overflows when one
            // character is wider than the whole box (a CJK glyph in a
            // one-column pane, a joined emoji in four). The Renderer rejects
            // an over-wide line, so cut what does not fit.
            let mut visible_width = AnsiUtils::visible_width(&display_line);
            if visible_width > width {
                display_line = AnsiUtils::truncate_to_width(&display_line, columns, b"", false);
                visible_width = AnsiUtils::visible_width(&display_line);
            }

            // Pad to width
            let padding = width.saturating_sub(visible_width);

            display_line.extend(b" ".repeat(padding));
            result.push(display_line);
        }

        RenderedLine {
            lines: result,
            cursor_row,
        }
    }

    /// `renderCursorInChunk()`: render a chunk of text with the cursor
    /// marker inserted at the given byte position.
    ///
    /// Upstream falls back to bytes when `grapheme_str_split()` fails on
    /// invalid UTF-8; [`grapheme_str_split`] never fails (it reads each
    /// invalid sequence as one grapheme), so there is no such branch here.
    fn render_cursor_in_chunk(
        chunk_text: &[u8],
        cursor_pos_in_chunk: usize,
        columns: usize,
        cursor_shape: CursorShape,
        focused: bool,
    ) -> Vec<u8> {
        let graphemes = grapheme_str_split(chunk_text);
        let mut byte_pos = 0;
        let mut cursor_char_index = None;
        for (index, grapheme) in graphemes.iter().enumerate() {
            if cursor_pos_in_chunk < byte_pos + grapheme.len() {
                cursor_char_index = Some(index);
                break;
            }
            byte_pos += grapheme.len();
        }
        let cursor_char_index = cursor_char_index.unwrap_or(graphemes.len());

        let before_cursor = graphemes[..cursor_char_index].concat();
        let at_cursor = graphemes
            .get(cursor_char_index)
            .copied()
            .unwrap_or_default();
        let after_cursor = graphemes
            .get(cursor_char_index + 1..)
            .map_or_else(Vec::new, <[&[u8]]>::concat);

        let marker = if focused {
            AnsiUtils::cursor_marker(cursor_shape)
        } else {
            Vec::new()
        };

        if !after_cursor.is_empty() || !at_cursor.is_empty() {
            // Cursor is on a character
            return [
                before_cursor.as_slice(),
                marker.as_slice(),
                at_cursor,
                after_cursor.as_slice(),
            ]
            .concat();
        }

        // Cursor is at the end of the line
        if columns > AnsiUtils::visible_width(&before_cursor) {
            // Room for cursor after the text
            return [before_cursor.as_slice(), marker.as_slice(), b" "].concat();
        }

        // Full width, place cursor on the last grapheme that takes a column
        let mut graphemes_fallback = grapheme_str_split(&before_cursor);
        if !graphemes_fallback.is_empty() {
            let mut last_graphemes = Vec::new();
            while let Some(last) = graphemes_fallback.pop() {
                last_graphemes.splice(0..0, last.iter().copied());
                if graphemes_fallback.is_empty() || AnsiUtils::visible_width(&last_graphemes) != 0 {
                    break;
                }
            }

            return [
                graphemes_fallback.concat().as_slice(),
                marker.as_slice(),
                last_graphemes.as_slice(),
            ]
            .concat();
        }

        before_cursor
    }
}

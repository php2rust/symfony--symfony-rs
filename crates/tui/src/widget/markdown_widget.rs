//! Port of Symfony\Component\Tui\Widget\MarkdownWidget.php: Markdown text,
//! rendered with styles.
//!
//! Upstream parses with league/commonmark (`CommonMark` and its GitHub
//! extensions) and walks the tree it builds. The port parses with comrak,
//! which builds the same kind of tree with the same extensions (autolinks,
//! strikethrough, tables, task lists), and walks it the same way:
//!
//! | league/commonmark | comrak |
//! |---|---|
//! | `FencedCode`, `IndentedCode` | `CodeBlock` with `fenced` true or false |
//! | `ListItem` and its `TaskListItemMarker` | `Item`, or `TaskItem` (the marker is the item's) |
//! | `TableSection` (`isHead()`) | `TableRow` (`header`) |
//! | `Newline` | `SoftBreak`, `LineBreak` |
//! | `Strikethrough::getOpeningDelimiter()` | the source at the node's position |
//! | `HtmlBlock::getLiteral()` | `HtmlBlock`'s literal, without its last line break |
//!
//! Supports headings, bold, italic, code, lists, links, blockquotes,
//! tables, and horizontal rules.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/tui Widget/MarkdownWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent and the application, as a PHP object"
)]

use std::cell::RefCell;
use std::rc::Rc;

use comrak::nodes::{AstNode, ListType, NodeValue};
use comrak::{Arena, Options, parse_document};

use super::markdown::{DarkTerminalTheme, SyntaxHighlighter};
use super::util::string_utils::{sanitize_utf8, strip_control_bytes};
use super::{AbstractWidget, Lines, Widget};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::ansi::text_wrapper::TextWrapper;
use crate::php::{grapheme_str_split, starts_with_cjk, trim};
use crate::render::RenderContext;

/// A longer word, like a URL, is cut rather than taking the width of the
/// other columns of a table.
const MAX_UNBROKEN_WORD_WIDTH: usize = 30;

/// `HtmlBlock::TYPE_1_CODE_CONTAINER`.
const HTML_BLOCK_TYPE_1_CODE_CONTAINER: u8 = 1;

/// `HtmlBlock::TYPE_2_COMMENT`.
const HTML_BLOCK_TYPE_2_COMMENT: u8 = 2;

/// Turns the code of a fenced code block into highlighted text, as
/// tempest/highlight's `Highlighter::parse()`. The default is
/// [`SyntaxHighlighter`] with [`DarkTerminalTheme`].
pub trait Highlighter {
    /// The code, highlighted for `language`.
    ///
    /// # Errors
    ///
    /// Any failure: the code is then shown as plain text.
    fn parse(&self, code: &[u8], language: &[u8]) -> std::result::Result<Vec<u8>, String>;
}

/// `MarkdownWidget`.
pub struct MarkdownWidget {
    base: AbstractWidget,
    text: RefCell<Vec<u8>>,
    highlighter: Option<Rc<dyn Highlighter>>,
    /// ANSI codes to restore the context's style after inline style
    /// overrides.
    ///
    /// When the Markdown widget is rendered inside a styled context (e.g.
    /// gray italic for thinking blocks), inline styles (yellow for code,
    /// bold for strong, etc.) emit reset codes that cancel the context's
    /// attributes. This restore sequence re-applies the context's
    /// formatting after each inline style.
    restore_context: RefCell<Vec<u8>>,
    /// ANSI codes to restore the style of the block being rendered (a
    /// heading, a blockquote) after inline style overrides, which reset it
    /// otherwise.
    restore_block: RefCell<Vec<u8>>,
}

/// A node of the parsed document.
type Node<'a> = &'a AstNode<'a>;

impl MarkdownWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\MarkdownWidget";

    /// `new MarkdownWidget($text)`, with the default highlighter.
    #[must_use]
    pub fn new(text: impl AsRef<[u8]>) -> Rc<Self> {
        Self::with_highlighter(text, Some(default_highlighter()))
    }

    /// `new MarkdownWidget($text, highlighter: $highlighter)`; `None`
    /// shows code as plain text.
    #[must_use]
    pub fn with_highlighter(
        text: impl AsRef<[u8]>,
        highlighter: Option<Rc<dyn Highlighter>>,
    ) -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            text: RefCell::new(strip_control_bytes(&sanitize_utf8(text.as_ref()))),
            highlighter,
            restore_context: RefCell::new(Vec::new()),
            restore_block: RefCell::new(Vec::new()),
        })
    }

    /// `setText()`.
    pub fn set_text(&self, text: impl AsRef<[u8]>) -> &Self {
        let text = strip_control_bytes(&sanitize_utf8(text.as_ref()));
        if *self.text.borrow() != text {
            self.text.replace(text);
            self.base.invalidate();
        }
        self
    }

    /// `getText()`: the markdown text.
    #[must_use]
    pub fn get_text(&self) -> Vec<u8> {
        self.text.borrow().clone()
    }

    fn this(&self) -> &dyn Widget {
        self
    }

    fn resolve_element(&self, element: &str) -> Rc<crate::style::Style> {
        self.this().resolve_element(element)
    }

    fn render_markdown(&self, context: &RenderContext) -> Lines {
        // Context already has inner dimensions (chrome subtracted by the Renderer)
        let content_columns = context.get_columns();

        // Compute the restore sequence from the context's resolved style.
        // When the context has styling (e.g. gray italic for thinking blocks),
        // inline styles (yellow for code, bold for strong, etc.) emit reset codes
        // that cancel the context's attributes. This restore sequence re-applies them.
        self.restore_context
            .replace(context.get_style().get_ansi_restore().as_bytes().to_vec());

        // Parse markdown to AST
        let text = String::from_utf8_lossy(&self.text.borrow()).into_owned();
        let arena = Arena::new();
        let document = parse_document(&arena, &text, &parser_options());
        prepare(document);
        trim_partial_closing_fence(document, text.as_bytes());
        remove_html_comments(document, text.as_bytes());

        // Render AST to styled lines
        let rendered_lines = self.render_document(document, content_columns);

        // Wrap all lines to ensure they fit within width
        rendered_lines
            .iter()
            .flat_map(|line| TextWrapper::wrap_text_with_ansi(line, content_columns))
            .collect()
    }

    fn render_document(&self, document: Node<'_>, columns: i64) -> Lines {
        let mut lines = Vec::new();
        let mut is_first = true;

        for child in document.children() {
            // Add spacing between blocks
            if !is_first && !matches!(child.data.borrow().value, NodeValue::TableRow(_)) {
                lines.push(Vec::new());
            }
            is_first = false;

            lines.extend(self.render_node(child, columns));
        }

        lines
    }

    fn render_node(&self, node: Node<'_>, columns: i64) -> Lines {
        let value = node.data.borrow().value.clone();
        match value {
            NodeValue::Heading(_) => self.render_heading(node, columns),
            NodeValue::Paragraph => self.render_paragraph(node, columns),
            NodeValue::CodeBlock(code) => {
                let content = rtrim_newlines(code.literal.as_bytes());
                if code.fenced {
                    let language = code.info.split_whitespace().next().map(str::as_bytes);
                    self.render_code_block(content, language, columns)
                } else {
                    self.render_code_block(content, None, columns)
                }
            }
            NodeValue::BlockQuote => self.render_block_quote(node, columns),
            NodeValue::List(list) => self.render_list(node, &list, columns),
            NodeValue::ThematicBreak(_) => {
                vec![self.resolve_element("hr").apply(&repeat("─", columns))]
            }
            NodeValue::Table(_) => self.render_table(node, columns),
            NodeValue::HtmlBlock(html) => {
                let mut text = self.resolve_element("code").apply(html.literal.as_bytes());
                text.extend_from_slice(&self.restore_context.borrow());
                TextWrapper::wrap_text_with_ansi(&text, columns)
            }
            _ => self.render_generic_block(node, columns),
        }
    }

    fn render_heading(&self, heading: Node<'_>, columns: i64) -> Lines {
        let heading_style = self.resolve_element("heading");

        let previous_restore_block = self.restore_block.borrow().clone();
        self.restore_block
            .borrow_mut()
            .extend_from_slice(heading_style.get_ansi_restore().as_bytes());
        let text = self.render_inline_nodes(heading);
        self.restore_block.replace(previous_restore_block);

        let styled_text = heading_style.apply(&text);

        TextWrapper::wrap_text_with_ansi(&styled_text, columns)
    }

    fn render_paragraph(&self, paragraph: Node<'_>, columns: i64) -> Lines {
        let text = self.render_inline_nodes(paragraph);

        TextWrapper::wrap_text_with_ansi(&text, columns)
    }

    fn render_code_block(&self, code: &[u8], language: Option<&[u8]>, columns: i64) -> Lines {
        let mut lines = Vec::new();

        let code_block_border_style = self.resolve_element("code-block-border");

        // Top border
        lines.push(code_block_border_style.apply(&repeat("─", columns)));

        let indent = b"  "; // Code block indent
        let available_columns = (columns - 2).max(1);

        // Try syntax highlighting
        let highlighted = match (language, &self.highlighter) {
            (Some(language), Some(highlighter)) if !language.is_empty() => {
                // Fall back to plain text
                highlighter.parse(code, language).ok()
            }
            _ => None,
        };

        for line in TextWrapper::wrap_text_with_ansi(
            highlighted.as_deref().unwrap_or(code),
            available_columns,
        ) {
            let mut indented = indent.to_vec();
            indented.extend(AnsiUtils::truncate_to_width(
                &line,
                available_columns,
                b"",
                true,
            ));
            lines.push(indented);
        }

        // Bottom border
        lines.push(code_block_border_style.apply(&repeat("─", columns)));

        lines
    }

    fn render_block_quote(&self, quote: Node<'_>, columns: i64) -> Lines {
        let mut lines = Vec::new();
        let quote_columns = (columns - 2).max(1);
        let quote_style = self.resolve_element("quote");
        let quote_border_style = self.resolve_element("quote-border");

        for child in quote.children() {
            let previous_restore_block = self.restore_block.borrow().clone();
            self.restore_block
                .borrow_mut()
                .extend_from_slice(quote_style.get_ansi_restore().as_bytes());
            let child_lines = self.render_node(child, quote_columns);
            self.restore_block.replace(previous_restore_block);
            for line in child_lines {
                let styled_line = quote_style.apply(&line);
                let mut border = quote_border_style.apply("│ ".as_bytes());
                border.extend_from_slice(&self.restore_context.borrow());
                border.extend(styled_line);
                lines.push(border);
            }
        }

        lines
    }

    fn render_list(&self, list: Node<'_>, data: &comrak::nodes::NodeList, columns: i64) -> Lines {
        let mut lines: Lines = Vec::new();
        let is_ordered = data.list_type == ListType::Ordered;
        let mut index = if is_ordered { data.start } else { 1 };
        let list_bullet_style = self.resolve_element("list-bullet");

        for item in list.children() {
            let task = match &item.data.borrow().value {
                NodeValue::Item(_) => None,
                NodeValue::TaskItem(task) => Some(task.symbol.is_some()),
                _ => continue,
            };

            // The marker is not always two columns wide: an ordered list
            // reaching 10 needs four, and the content has to be wrapped and
            // indented to whatever this item's marker actually takes.
            let mut marker = if is_ordered {
                format!("{index}. ").into_bytes()
            } else {
                "• ".as_bytes().to_vec()
            };
            if let Some(checked) = task {
                detach_task_list_item_marker(item);
                marker.extend_from_slice(if checked { b"[x] " } else { b"[ ] " });
            }
            let marker_width = AnsiUtils::visible_width(&marker);
            let mut bullet = list_bullet_style.apply(&marker);
            bullet.extend_from_slice(&self.restore_context.borrow());
            let continuation = vec![b' '; marker_width];

            if !lines.is_empty() && !data.tight {
                lines.push(Vec::new());
            }

            let marker_columns = i64::try_from(marker_width).unwrap_or(i64::MAX);
            let mut content =
                self.render_list_item_content(item, (columns - marker_columns).max(1), data.tight);
            if content.is_empty() {
                content.push(Vec::new());
            }
            for (i, line) in content.into_iter().enumerate() {
                let mut prefixed = if i == 0 {
                    bullet.clone()
                } else {
                    continuation.clone()
                };
                prefixed.extend(line);
                lines.push(prefixed);
            }

            index += 1;
        }

        lines
    }

    fn render_list_item_content(&self, item: Node<'_>, columns: i64, is_tight: bool) -> Lines {
        let mut parts = Vec::new();

        for child in item.children() {
            if !parts.is_empty() && !is_tight {
                parts.push(Vec::new());
            }

            let child_lines = if matches!(child.data.borrow().value, NodeValue::Paragraph) {
                let text = self.render_inline_nodes(child);
                TextWrapper::wrap_text_with_ansi(&text, columns)
            } else {
                self.render_node(child, columns)
            };
            parts.extend(child_lines);
        }

        parts
    }

    fn render_table(&self, table: Node<'_>, columns: i64) -> Lines {
        let mut headers = Vec::new();
        let mut rows = Vec::new();

        for row in table.children() {
            let NodeValue::TableRow(row_data) = row.data.borrow().value.clone() else {
                continue;
            };

            let mut cells = Vec::new();
            for cell in row.children() {
                if matches!(cell.data.borrow().value, NodeValue::TableCell) {
                    cells.push(self.render_inline_nodes(cell));
                }
            }

            if row_data.header {
                headers = cells;
            } else {
                rows.push(cells);
            }
        }

        if headers.is_empty() && rows.is_empty() {
            return Vec::new();
        }

        self.format_table(&headers, &rows, columns)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one method upstream, ported as it is"
    )]
    fn format_table(
        &self,
        headers: &[Vec<u8>],
        rows: &[Vec<Vec<u8>>],
        available_columns: i64,
    ) -> Lines {
        let num_cols = rows
            .iter()
            .map(Vec::len)
            .chain([headers.len()])
            .max()
            .unwrap_or(0);
        if num_cols == 0 {
            return Vec::new();
        }

        let available_for_cells =
            available_columns - (3 * i64::try_from(num_cols).unwrap_or(i64::MAX) + 1);
        let all_rows = || std::iter::once(headers).chain(rows.iter().map(Vec::as_slice));

        // What each column needs to show its content unwrapped
        let mut natural_widths = vec![1_usize; num_cols];
        let mut word_widths = vec![1_usize; num_cols];
        let mut min_widths = vec![1_usize; num_cols];
        for row in all_rows() {
            for (i, cell) in row.iter().enumerate() {
                natural_widths[i] = natural_widths[i].max(AnsiUtils::visible_width(cell));
            }
        }

        let fits = |widths: &[usize]| {
            i64::try_from(widths.iter().sum::<usize>()).unwrap_or(i64::MAX) <= available_for_cells
        };

        // When it does not fit, what each column needs without cutting a word, and without losing a wide character
        if !fits(&natural_widths) {
            for row in all_rows() {
                for (i, cell) in row.iter().enumerate() {
                    let (word_width, character_width) = measure_words(cell);
                    word_widths[i] = word_widths[i].max(word_width.min(MAX_UNBROKEN_WORD_WIDTH));
                    min_widths[i] = min_widths[i].max(character_width);
                }
            }
        }

        if !fits(&min_widths) {
            // Fall back to simple text rendering
            let mut lines = Vec::new();
            if !headers.is_empty() {
                lines.push(headers.join(&b" | "[..]));
            }
            for row in rows {
                lines.push(row.join(&b" | "[..]));
            }

            return lines;
        }

        let available = usize::try_from(available_for_cells).unwrap_or(0);
        let column_widths = if fits(&natural_widths) {
            natural_widths
        } else if fits(&word_widths) {
            grow_columns(word_widths, &natural_widths, available)
        } else {
            shrink_columns(word_widths, &min_widths, available)
        };

        let border = |left: &str, middle: &str, right: &str| {
            let cells: Vec<String> = column_widths.iter().map(|&w| "─".repeat(w)).collect();
            format!("{left}─{}─{right}", cells.join(&format!("─{middle}─"))).into_bytes()
        };
        let pad = |text: &[u8], width: usize| {
            let mut padded = text.to_vec();
            padded.resize(
                text.len() + width.saturating_sub(AnsiUtils::visible_width(text)),
                b' ',
            );
            padded
        };
        let join_row = |parts: Vec<Vec<u8>>| {
            let mut line = "│ ".as_bytes().to_vec();
            line.extend(parts.join(" │ ".as_bytes()));
            line.extend_from_slice(" │".as_bytes());
            line
        };
        let empty = Vec::new();

        let mut lines = Vec::new();

        // Top border
        lines.push(border("┌", "┬", "┐"));

        // Header row
        if !headers.is_empty() {
            let header_cell_lines: Vec<Lines> = (0..num_cols)
                .map(|i| self.wrap_cell_text(headers.get(i).unwrap_or(&empty), column_widths[i]))
                .collect();

            let header_line_count = header_cell_lines.iter().map(Vec::len).max().unwrap_or(0);

            for line_idx in 0..header_line_count {
                let row_parts = (0..num_cols)
                    .map(|col_idx| {
                        let text = header_cell_lines[col_idx].get(line_idx).unwrap_or(&empty);
                        self.resolve_element("bold")
                            .apply(&pad(text, column_widths[col_idx]))
                    })
                    .collect();
                lines.push(join_row(row_parts));
            }

            // Separator
            lines.push(border("├", "┼", "┤"));
        }

        // Data rows
        for row in rows {
            let row_cell_lines: Vec<Lines> = (0..num_cols)
                .map(|i| self.wrap_cell_text(row.get(i).unwrap_or(&empty), column_widths[i]))
                .collect();

            let row_line_count = row_cell_lines.iter().map(Vec::len).max().unwrap_or(0);
            for line_idx in 0..row_line_count {
                let row_parts = (0..num_cols)
                    .map(|col_idx| {
                        let text = row_cell_lines[col_idx].get(line_idx).unwrap_or(&empty);
                        pad(text, column_widths[col_idx])
                    })
                    .collect();
                lines.push(join_row(row_parts));
            }
        }

        // Bottom border
        lines.push(border("└", "┴", "┘"));

        lines
    }

    fn wrap_cell_text(&self, text: &[u8], max_width: usize) -> Lines {
        let mut lines = TextWrapper::wrap_text_with_ansi(
            text,
            i64::try_from(max_width.max(1)).unwrap_or(i64::MAX),
        );
        let last = lines.len().saturating_sub(1);

        // A style that wraps onto the next line of the cell is still open at the end of this one: close it before the padding and the border
        for (i, line) in lines.iter_mut().enumerate() {
            if i < last && line.contains(&0x1b) {
                line.extend_from_slice(b"\x1b[22;23;24;25;27;28;29;39;49m");
                line.extend_from_slice(&self.restore_context.borrow());
                line.extend_from_slice(&self.restore_block.borrow());
            }
        }

        lines
    }

    fn render_generic_block(&self, node: Node<'_>, columns: i64) -> Lines {
        let text = self.render_inline_nodes(node);
        if text.is_empty() {
            return Vec::new();
        }

        TextWrapper::wrap_text_with_ansi(&text, columns)
    }

    /// Render all inline nodes within a container to a single styled
    /// string.
    fn render_inline_nodes(&self, container: Node<'_>) -> Vec<u8> {
        let mut result = Vec::new();

        for child in container.children() {
            result.extend(self.render_inline_node(child));
        }

        result
    }

    fn render_inline_node(&self, node: Node<'_>) -> Vec<u8> {
        let mut restore = self.restore_context.borrow().clone();
        restore.extend_from_slice(&self.restore_block.borrow());
        let styled = |element: &str, text: &[u8]| {
            let mut out = self.resolve_element(element).apply(text);
            out.extend_from_slice(&restore);
            out
        };

        let value = node.data.borrow().value.clone();
        match value {
            // The parser decodes entities like &#27;, after the control bytes of the source were stripped
            NodeValue::Text(text) => strip_control_bytes(text.as_bytes()),
            NodeValue::Strong(_) => styled("bold", &self.render_inline_nodes(node)),
            NodeValue::Emph(_) => styled("italic", &self.render_inline_nodes(node)),
            NodeValue::Strikethrough(_) if is_single_tilde(node) => {
                // A single tilde is too common in text ("5~10") to strike it through
                let mut out = b"~".to_vec();
                out.extend(self.render_inline_nodes(node));
                out.push(b'~');
                out
            }
            NodeValue::Strikethrough(_) => styled("strikethrough", &self.render_inline_nodes(node)),
            NodeValue::Code(code) => styled("code", code.literal.as_bytes()),
            NodeValue::HtmlInline(html) => styled("code", html.as_bytes()),
            NodeValue::Link(link) => self.render_link(node, &link.url, &restore),
            NodeValue::SoftBreak | NodeValue::LineBreak => b"\n".to_vec(),
            _ => self.render_inline_nodes(node), // For nested structures
        }
    }

    fn render_link(&self, link: Node<'_>, url: &str, restore: &[u8]) -> Vec<u8> {
        let mut result = self
            .resolve_element("link")
            .apply(&self.render_inline_nodes(link));
        result.extend_from_slice(restore);

        // The text of an autolink is already its URL, without "mailto:" for an email
        let text = child_text(link);
        let without_mailto = if url.len() >= 7 && url[..7].eq_ignore_ascii_case("mailto:") {
            &url[7..]
        } else {
            url
        };
        if text == url || text == without_mailto {
            return result;
        }

        result.push(b' ');
        result.extend(
            self.resolve_element("link-url")
                .apply(format!("({url})").as_bytes()),
        );
        result.extend_from_slice(restore);
        result
    }
}

impl Widget for MarkdownWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        if trim(&self.text.borrow()).is_empty() {
            return Ok(Vec::new());
        }

        Ok(self.render_markdown(context))
    }
}

/// The highlighter of `new MarkdownWidget($text)`: `new
/// Highlighter(new DarkTerminalTheme())`.
fn default_highlighter() -> Rc<dyn Highlighter> {
    Rc::new(SyntaxHighlighter::<DarkTerminalTheme>::default())
}

/// The parser of `new MarkdownWidget($text)`: `CommonMarkCoreExtension`
/// and `GithubFlavoredMarkdownExtension`.
fn parser_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.autolink = true;
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.tasklist = true;
    options
}

/// What league/commonmark's tree holds where comrak's differs: an HTML
/// block's literal has no line break at its end.
fn prepare(document: Node<'_>) {
    for node in document.descendants() {
        if let NodeValue::HtmlBlock(html) = &mut node.data.borrow_mut().value
            && html.literal.ends_with('\n')
        {
            html.literal.pop();
        }
    }
}

/// `Strikethrough::getOpeningDelimiter()` is `~`: the node's source
/// starts with one tilde, not two.
fn is_single_tilde(node: Node<'_>) -> bool {
    let ast = node.data.borrow();
    let start = ast.sourcepos.start;
    let end = ast.sourcepos.end;
    // A strikethrough of one tilde spans its text and two delimiters;
    // its first child starts one column after it.
    node.first_child().map_or_else(
        || start.line == end.line && end.column == start.column + 1,
        |child| {
            let child_start = child.data.borrow().sourcepos.start;
            child_start.line == start.line && child_start.column == start.column + 1
        },
    )
}

/// `StringContainerHelper::getChildText($link)`: the literals of the
/// node's text, code and inline HTML.
fn child_text(node: Node<'_>) -> String {
    let mut text = String::new();
    for descendant in node.descendants() {
        match &descendant.data.borrow().value {
            NodeValue::Text(literal) => text.push_str(literal),
            NodeValue::Code(code) => text.push_str(&code.literal),
            NodeValue::HtmlInline(literal) => text.push_str(literal),
            _ => {}
        }
    }
    text
}

/// `str_repeat($s, $columns)`.
fn repeat(s: &str, columns: i64) -> Vec<u8> {
    s.repeat(usize::try_from(columns).unwrap_or(0)).into_bytes()
}

/// `rtrim($s, "\n")`.
fn rtrim_newlines(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&b| b != b'\n').map_or(0, |p| p + 1);
    &s[..end]
}

/// `ltrim($s, $characters)`.
fn ltrim_chars<'s>(s: &'s str, characters: &[char]) -> &'s str {
    s.trim_start_matches(characters)
}

/// Share the available width between columns, in proportion to what each
/// one misses to reach its wanted width.
///
/// `widths` are the least width of each column, which fit in `available`
/// together; `wanted` the wanted width of each column, which don't.
fn grow_columns(mut widths: Vec<usize>, wanted: &[usize], available: usize) -> Vec<usize> {
    let extra = available - widths.iter().sum::<usize>();
    let missing = wanted.iter().sum::<usize>() - widths.iter().sum::<usize>();

    for (i, width) in widths.iter_mut().enumerate() {
        *width += (wanted[i] - *width) * extra / missing;
    }

    // Rounding down leaves less than one column of text per table column
    let mut remaining = available - widths.iter().sum::<usize>();
    for (i, width) in widths.iter_mut().enumerate() {
        if remaining > 0 && *width < wanted[i] {
            *width += 1;
            remaining -= 1;
        }
    }

    widths
}

/// Share the available width equally between columns whose words don't
/// fit in it together.
///
/// A column that needs less than its share leaves the rest to the others,
/// so only the longest words are cut. `widths` are the width of the
/// longest word of each column; `min_widths` the least width of each
/// column, which fit in `available` together.
fn shrink_columns(
    mut widths: Vec<usize>,
    min_widths: &[usize],
    mut available: usize,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..widths.len()).collect();
    // usort() is stable since PHP 8.0
    order.sort_by_key(|&i| widths[i]);

    let mut left = order.len();
    for i in order {
        widths[i] = min_widths[i].max(widths[i].min(available / left));
        left -= 1;
        available = available.saturating_sub(widths[i]);
    }

    widths
}

/// The width of the longest word, and the width of the widest character.
fn measure_words(text: &[u8]) -> (usize, usize) {
    let text = AnsiUtils::strip_ansi_codes(text);
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n');

    if text.is_ascii() {
        let longest = text.split(is_space).map(<[u8]>::len).max().unwrap_or(0);
        return (longest, 1);
    }

    // A line can break next to any character of these scripts, as in TextWrapper
    let mut longest = 0;
    for piece in text.split(is_space) {
        let mut word_start = 0;
        let mut at = 0;
        while at < piece.len() {
            let len = utf8_len(piece[at]).min(piece.len() - at);
            if starts_with_cjk(&piece[at..at + len]) {
                longest = longest.max(AnsiUtils::visible_width(&piece[word_start..at]));
                longest = longest.max(AnsiUtils::visible_width(&piece[at..at + len]));
                word_start = at + len;
            }
            at += len;
        }
        longest = longest.max(AnsiUtils::visible_width(&piece[word_start..]));
    }

    let spaced: Vec<u8> = text
        .iter()
        .map(|&b| if b == b'\t' { b' ' } else { b })
        .collect();
    let widest = grapheme_str_split(&spaced)
        .into_iter()
        .map(AnsiUtils::grapheme_width)
        .fold(1, usize::max);

    (longest, widest)
}

/// The length of the UTF-8 sequence that starts with `byte`.
const fn utf8_len(byte: u8) -> usize {
    match byte {
        0xf0.. => 4,
        0xe0.. => 3,
        0xc0.. => 2,
        _ => 1,
    }
}

/// Drop the start of a closing fence from a code block that the text ends
/// in.
///
/// While the text is streamed, the closing fence arrives one character at
/// a time: until it is complete, it would be shown as a line of code, and
/// the block would shrink once it is.
fn trim_partial_closing_fence(document: Node<'_>, text: &[u8]) {
    let mut node = document.last_child();
    while let Some(current) = node
        && matches!(
            current.data.borrow().value,
            NodeValue::List(_)
                | NodeValue::Item(_)
                | NodeValue::TaskItem(_)
                | NodeValue::BlockQuote
        )
    {
        node = current.last_child();
    }

    let Some(node) = node else {
        return;
    };
    let mut ast = node.data.borrow_mut();
    let NodeValue::CodeBlock(code) = &mut ast.value else {
        return;
    };
    if !code.fenced {
        return;
    }

    let literal = rtrim_newlines(code.literal.as_bytes());
    let last_line = &literal[literal
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |p| p + 1)..];
    let trailing = text
        .iter()
        .rev()
        .take_while(|&&b| b == code.fence_char)
        .count();

    // The text must end with that line: a closing fence or a line break after it means it is code
    if !last_line.is_empty()
        && last_line.len() < code.fence_length
        && last_line.iter().all(|&b| b == code.fence_char)
        && last_line.len() == trailing
    {
        let kept = literal.len() - last_line.len();
        code.literal.truncate(kept);
    }
}

/// `preg_replace($pattern, '', $html)` for `/<!--.*?-->/s`, or with
/// `to_end` for `/<!--.*?(?:-->|\z)/s`.
fn strip_comments(html: &str, to_end: bool) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<!--") {
        let after = &rest[start + 4..];
        match after.find("-->") {
            Some(end) => {
                out.push_str(&rest[..start]);
                rest = &after[end + 3..];
            }
            None if to_end => {
                out.push_str(&rest[..start]);
                rest = "";
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// Remove HTML comments, which are not meant to be shown.
///
/// A block holding only comments is detached, so it leaves no blank line.
/// Other HTML is kept as text, without its comments.
fn remove_html_comments<'a>(document: Node<'a>, text: &[u8]) {
    if !text.windows(4).any(|w| w == b"<!--") {
        return;
    }

    let nodes: Vec<Node<'a>> = document
        .descendants()
        .filter(|node| match &node.data.borrow().value {
            NodeValue::HtmlBlock(html) => {
                html.block_type != HTML_BLOCK_TYPE_1_CODE_CONTAINER && html.literal.contains("<!--")
            }
            NodeValue::HtmlInline(html) => html.starts_with("<!--"),
            _ => false,
        })
        .collect();

    for node in nodes {
        let block = match &mut node.data.borrow_mut().value {
            NodeValue::HtmlBlock(html) => {
                // Only a block that starts with a comment runs to its end when the comment is unclosed, as in CommonMark, so a streamed comment stays hidden
                let stripped =
                    strip_comments(&html.literal, html.block_type == HTML_BLOCK_TYPE_2_COMMENT);
                let stripped = stripped.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b']);
                if !stripped.is_empty() {
                    stripped.clone_into(&mut html.literal);

                    continue;
                }
                true
            }
            _ => false,
        };

        if block {
            // A container left empty would render as an extra blank line or list marker
            let mut parent = node.parent();
            node.detach();
            while let Some(container) = parent
                && matches!(
                    container.data.borrow().value,
                    NodeValue::BlockQuote
                        | NodeValue::Item(_)
                        | NodeValue::TaskItem(_)
                        | NodeValue::List(_)
                )
                && container.first_child().is_none()
            {
                parent = container.parent();
                container.detach();
            }

            continue;
        }

        // Drop the space after the comment when there is one before it, so "a <!-- c --> b" renders as "a b"
        let mut previous = node.previous_sibling();
        while let Some(sibling) = previous
            && matches!(&sibling.data.borrow().value, NodeValue::Text(text) if text.is_empty())
        {
            previous = sibling.previous_sibling();
        }
        let next = node.next_sibling();
        node.detach();
        let Some(next) = next else {
            continue;
        };
        let space_before = previous.is_none_or(|previous| {
            matches!(&previous.data.borrow().value, NodeValue::Text(text) if text.ends_with([' ', '\t']))
        });
        if space_before && let NodeValue::Text(text) = &mut next.data.borrow_mut().value {
            let trimmed = ltrim_chars(text, &[' ', '\t']).to_owned();
            *text = trimmed.into();
        }
    }
}

/// Take the checkbox of a task list item out of its text, to render it
/// with the list marker: comrak keeps it in the item, so only the spaces
/// after it are left in the text.
fn detach_task_list_item_marker(item: Node<'_>) {
    let Some(paragraph) = item.first_child() else {
        return;
    };
    if !matches!(paragraph.data.borrow().value, NodeValue::Paragraph) {
        return;
    }
    if let Some(text) = paragraph.first_child()
        && let NodeValue::Text(literal) = &mut text.data.borrow_mut().value
    {
        let trimmed = ltrim_chars(literal, &[' ']).to_owned();
        *literal = trimmed.into();
    }
}

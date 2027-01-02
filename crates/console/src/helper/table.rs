//! Port of Symfony\Component\Console\Helper\Table.php and
//! TableRows.php.
//!
//! The algorithm is upstream's, step by step. PHP's row and cell arrays
//! are `Arr`s: ordered maps with integer keys, so `isset()`, `$a[] =`,
//! `array_splice()` (which renumbers) and `array_replace_recursive()` keep
//! their meaning. A row is cells, a `TableSeparator`, or the divider that
//! `render()` puts between the headers and the rows (`$divider === $row`).
//!
//! The style registry (`setStyleDefinition()`) is per thread, as the
//! crate's other PHP statics are.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/Table.php Helper/TableRows.php

use std::cell::RefCell;
use std::collections::HashMap;

use fancy_regex::Regex;
use php2rs_compatibility_tools::value::Value;

use super::helper::Helper;
use super::table_cell::{Cell, TableCell};
use super::table_style::{PadType, StyleKind, TableStyle};
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::{self, OutputFormatter};
use crate::output::output::{OUTPUT_RAW, OutputInterface, VERBOSITY_NORMAL};
use crate::php::{http_build_query, mb_substr, sprintf_s, str_pad};

/// A PHP array with integer keys, in insertion order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arr<T>(Vec<(i64, T)>);

impl<T> Default for Arr<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: Clone> Arr<T> {
    /// A list: keys 0, 1, 2...
    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    pub fn list(values: Vec<T>) -> Self {
        Self(
            values
                .into_iter()
                .enumerate()
                .map(|(i, v)| (i as i64, v))
                .collect(),
        )
    }

    /// Entries with the given keys, in order.
    pub fn keyed(entries: Vec<(i64, T)>) -> Self {
        Self(entries)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, key: i64) -> Option<&T> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    fn get_mut(&mut self, key: i64) -> Option<&mut T> {
        self.0.iter_mut().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    pub fn contains_key(&self, key: i64) -> bool {
        self.get(key).is_some()
    }

    /// `$a[$key] = $value`: an existing key keeps its place.
    pub fn set(&mut self, key: i64, value: T) {
        match self.get_mut(key) {
            Some(slot) => *slot = value,
            None => self.0.push((key, value)),
        }
    }

    /// `$a[] = $value`: the next key is one more than the largest.
    pub fn push(&mut self, value: T) {
        let key = self.0.iter().map(|(k, _)| k + 1).max().unwrap_or(0).max(0);
        self.0.push((key, value));
    }

    /// `array_splice($a, $offset, 0, [$value])`: inserted at a position,
    /// then the keys renumbered.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn splice_insert(&mut self, offset: i64, value: T) {
        let at = (offset.max(0) as usize).min(self.0.len());
        self.0.insert(at, (0, value));
        self.renumber();
    }

    /// `array_splice($a, $offset, 1, [$value])`: the entry at a position
    /// replaced, then the keys renumbered.
    fn splice_replace(&mut self, offset: usize, value: T) {
        match self.0.get_mut(offset) {
            Some(entry) => entry.1 = value,
            None => self.0.push((0, value)),
        }
        self.renumber();
    }

    /// `array_values($a)`.
    #[expect(clippy::cast_possible_wrap, reason = "a list is far below i64::MAX")]
    fn renumber(&mut self) {
        for (i, entry) in self.0.iter_mut().enumerate() {
            entry.0 = i as i64;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (i64, &T)> {
        self.0.iter().map(|(k, v)| (*k, v))
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.0.iter().map(|(_, v)| v)
    }
}

/// A row's cells.
pub type Cells = Arr<Cell>;

/// A table row.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Cells(Cells),
    /// A `TableSeparator` given as a row.
    Separator(TableCell),
    /// `render()`'s divider between the headers and the rows.
    Divider,
}

impl Row {
    /// A row of cells (keys 0, 1, 2...).
    pub fn cells<C: Into<Cell>>(cells: impl IntoIterator<Item = C>) -> Self {
        Self::Cells(Arr::list(cells.into_iter().map(Into::into).collect()))
    }

    /// `new TableSeparator()` as a row.
    pub fn separator() -> Self {
        Self::Separator(TableCell::new("").into_separator())
    }

    /// A row of cells with keys 0, 1, 2... (`array_values()`).
    fn renumbered(mut self) -> Self {
        if let Self::Cells(cells) = &mut self {
            cells.renumber();
        }
        self
    }
}

impl TableCell {
    fn into_separator(self) -> Self {
        // TableSeparator::__construct([]) cannot fail
        Self::separator(&[]).unwrap_or(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orientation {
    Default,
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Separator {
    Top,
    TopBottom,
    Mid,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Border {
    Outside,
    Inside,
}

thread_local! {
    static STYLES: RefCell<Option<HashMap<String, TableStyle>>> = const { RefCell::new(None) };
}

fn with_styles<R>(f: impl FnOnce(&mut HashMap<String, TableStyle>) -> R) -> R {
    STYLES.with(|styles| f(styles.borrow_mut().get_or_insert_with(init_styles)))
}

/// `Table`.
pub struct Table<'a> {
    output: &'a mut dyn OutputInterface,
    /// The string keys that `setRow()` was given.
    row_names: Vec<String>,
    header_title: Option<String>,
    footer_title: Option<String>,
    headers: Vec<Row>,
    rows: Arr<Row>,
    effective_column_widths: Vec<i64>,
    number_of_columns: i64,
    style: TableStyle,
    column_styles: HashMap<i64, TableStyle>,
    column_widths: HashMap<i64, i64>,
    configured_column_widths: HashMap<i64, i64>,
    column_max_widths: HashMap<i64, i64>,
    /// `$renderedLines`.
    rendered_lines: Vec<String>,
    /// `$tagStyles`: the codes of each tag's style, `None` for a tag that is
    /// not a style.
    tag_styles: HashMap<String, Option<String>>,
    /// The `BufferedOutput` of `renderLines()`, while it runs.
    buffer: Option<String>,
    orientation: Orientation,
}

impl<'a> Table<'a> {
    /// `new Table($output)`.
    pub fn new(output: &'a mut dyn OutputInterface) -> Self {
        Self {
            output,
            row_names: Vec::new(),
            header_title: None,
            footer_title: None,
            headers: Vec::new(),
            rows: Arr::default(),
            effective_column_widths: Vec::new(),
            number_of_columns: 0,
            style: with_styles(|s| s.get("default").cloned()).unwrap_or_default(),
            column_styles: HashMap::new(),
            column_widths: HashMap::new(),
            configured_column_widths: HashMap::new(),
            column_max_widths: HashMap::new(),
            rendered_lines: Vec::new(),
            tag_styles: HashMap::new(),
            buffer: None,
            orientation: Orientation::Default,
        }
    }

    /// `Table::setStyleDefinition($name, $style)`.
    pub fn set_style_definition(name: &str, mut style: TableStyle) {
        style.kind = if name == "markdown" {
            StyleKind::Markdown
        } else {
            StyleKind::Other
        };
        with_styles(|s| s.insert(name.to_owned(), style));
    }

    /// `Table::getStyleDefinition($name)`.
    pub fn get_style_definition(name: &str) -> Result<TableStyle> {
        with_styles(|s| s.get(name).cloned()).ok_or_else(|| {
            ConsoleError::InvalidArgument(format!("Style \"{name}\" is not defined."))
        })
    }

    /// `setStyle($name)` with a style name.
    pub fn set_style(&mut self, name: &str) -> Result<&mut Self> {
        self.style = Self::get_style_definition(name)?;
        Ok(self)
    }

    /// `setStyle($style)` with a `TableStyle`.
    pub fn set_table_style(&mut self, style: TableStyle) -> &mut Self {
        self.style = style;
        self
    }

    /// `getStyle()`.
    pub fn get_style(&self) -> &TableStyle {
        &self.style
    }

    /// `setColumnStyle($columnIndex, $name)` with a style name.
    pub fn set_column_style(&mut self, column_index: i64, name: &str) -> Result<&mut Self> {
        let style = Self::get_style_definition(name)?;
        self.column_styles.insert(column_index, style);
        Ok(self)
    }

    /// `setColumnStyle($columnIndex, $style)` with a `TableStyle`.
    pub fn set_column_table_style(&mut self, column_index: i64, style: TableStyle) -> &mut Self {
        self.column_styles.insert(column_index, style);
        self
    }

    /// `getColumnStyle($columnIndex)`.
    pub fn get_column_style(&self, column_index: i64) -> &TableStyle {
        self.column_styles.get(&column_index).unwrap_or(&self.style)
    }

    /// `setColumnWidth($columnIndex, $width)`.
    pub fn set_column_width(&mut self, column_index: i64, width: i64) -> &mut Self {
        self.column_widths.insert(column_index, width);
        self.configured_column_widths.insert(column_index, width);
        self
    }

    /// `setColumnWidths($widths)`.
    pub fn set_column_widths(&mut self, widths: &[(i64, i64)]) -> &mut Self {
        self.column_widths.clear();
        self.configured_column_widths.clear();
        for (index, width) in widths {
            self.set_column_width(*index, *width);
        }
        self
    }

    /// `setColumnMaxWidth($columnIndex, $width)`. The formatter here is
    /// always wrappable.
    pub fn set_column_max_width(&mut self, column_index: i64, width: i64) -> &mut Self {
        self.column_max_widths.insert(column_index, width);
        self
    }

    /// `setHeaders($headers)` with one row of headers. An empty list sets
    /// no headers.
    pub fn set_headers<C: Into<Cell>>(
        &mut self,
        headers: impl IntoIterator<Item = C>,
    ) -> &mut Self {
        let headers: Vec<Cell> = headers.into_iter().map(Into::into).collect();
        self.headers = if headers.is_empty() {
            Vec::new()
        } else {
            vec![Row::Cells(Arr::list(headers))]
        };
        self
    }

    /// `setHeaders($headers)` with rows of headers (each an array).
    pub fn set_header_rows(&mut self, headers: Vec<Row>) -> &mut Self {
        self.headers = headers.into_iter().map(Row::renumbered).collect();
        self
    }

    /// `setRows($rows)`.
    pub fn set_rows(&mut self, rows: Vec<Row>) -> &mut Self {
        self.rows = Arr::default();
        self.add_rows(rows)
    }

    /// `addRows($rows)`.
    pub fn add_rows(&mut self, rows: Vec<Row>) -> &mut Self {
        for row in rows {
            self.add_row(row);
        }
        self
    }

    /// `addRow($row)`: a row of cells is renumbered (`array_values()`).
    pub fn add_row(&mut self, row: Row) -> &mut Self {
        self.rows.push(row.renumbered());
        self
    }

    /// `appendRow($row)`: on a `ConsoleSectionOutput`, renders the table
    /// again with the row.
    #[expect(
        clippy::cast_possible_wrap,
        reason = "line counts are far below i64::MAX"
    )]
    pub fn append_row(&mut self, row: Row) -> Result<&mut Self> {
        let Some(section) = self.output.as_section() else {
            return Err(ConsoleError::Runtime(
                "Output should be an instance of \"Symfony\\Component\\Console\\Output\\ConsoleSectionOutput\" when calling \"Symfony\\Component\\Console\\Helper\\Table::appendRow\".".to_owned(),
            ));
        };

        if !section.is_decorated() {
            self.add_row(row);
            self.render()?;

            return Ok(self);
        }

        let mut previous = self.rendered_lines.clone();
        if !section.get_content().ends_with(&previous.concat()) {
            // the section was cleared or written to since the table was rendered: keep its content and render the whole table again
            previous.clear();
        }

        self.add_row(row);
        let lines = self.render_lines()?;

        // Only rewrite the lines after the part both renderings have in common.
        // While no column gets wider, that is just the bottom border, so lines that scrolled out of the terminal, which can't be cleared, are not touched.
        let common = previous
            .iter()
            .zip(&lines)
            .take_while(|(previous, line)| previous == line)
            .count();

        if previous.len() > common
            && let Some(section) = self.output.as_section()
        {
            section.clear(Some((previous.len() - common) as i64));
        }
        self.output
            .write_messages(&[&lines[common..].concat()], false, OUTPUT_RAW)?;
        self.rendered_lines = lines;

        Ok(self)
    }

    /// `setRow($column, $row)`: the row is renumbered.
    pub fn set_row(&mut self, column: i64, row: Row) -> &mut Self {
        self.rows.set(column, row.renumbered());
        self
    }

    /// `setRow($column, $row)` with a string key.
    #[expect(clippy::cast_possible_wrap, reason = "a list is far below i64::MAX")]
    pub fn set_named_row(&mut self, name: &str, row: Row) -> &mut Self {
        let position = self.row_names.iter().position(|n| n == name);
        let position = position.unwrap_or_else(|| {
            self.row_names.push(name.to_owned());
            self.row_names.len() - 1
        });
        // `$rows[]` counts from 0 when all the integer keys are negative
        self.set_row(i64::MIN + position as i64, row)
    }

    /// `setHeaderTitle($title)`.
    pub fn set_header_title(&mut self, title: Option<&str>) -> &mut Self {
        self.header_title = title.map(str::to_owned);
        self
    }

    /// `setFooterTitle($title)`.
    pub fn set_footer_title(&mut self, title: Option<&str>) -> &mut Self {
        self.footer_title = title.map(str::to_owned);
        self
    }

    /// `setHorizontal($horizontal)`.
    pub fn set_horizontal(&mut self, horizontal: bool) -> &mut Self {
        self.orientation = if horizontal {
            Orientation::Horizontal
        } else {
            Orientation::Default
        };
        self
    }

    /// `setVertical($vertical)`.
    pub fn set_vertical(&mut self, vertical: bool) -> &mut Self {
        self.orientation = if vertical {
            Orientation::Vertical
        } else {
            Orientation::Default
        };
        self
    }

    fn formatter(&mut self) -> &mut OutputFormatter {
        self.output.get_formatter()
    }

    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn width_of(&mut self, text: &str) -> Result<i64> {
        Ok(Helper::width(&Helper::remove_decoration(self.formatter(), text)?) as i64)
    }

    /// `$this->output->writeln($line)`.
    fn writeln(&mut self, line: &str) -> Result<()> {
        if self.buffer.is_none() {
            return self.output.writeln(line);
        }
        if self.output.get_verbosity() < VERBOSITY_NORMAL {
            return Ok(());
        }
        let line = self.formatter().format(Some(line))?;
        if let Some(buffer) = &mut self.buffer {
            buffer.push_str(&line);
            buffer.push('\n');
        }
        Ok(())
    }

    /// `renderLines()`: the formatted lines of the table.
    fn render_lines(&mut self) -> Result<Vec<String>> {
        self.buffer = Some(String::new());
        let result = self.render_table();
        let buffer = self.buffer.take().unwrap_or_default();
        result?;

        Ok(buffer.split_inclusive('\n').map(str::to_owned).collect())
    }

    /// `render()`.
    pub fn render(&mut self) -> Result<()> {
        if self
            .output
            .as_section()
            .is_some_and(|section| section.is_decorated())
        {
            // remember the lines on screen, so that appendRow() can rewrite only the ones that change
            let lines = self.render_lines()?;
            self.output
                .write_messages(&[&lines.concat()], false, OUTPUT_RAW)?;
            self.rendered_lines = lines;

            return Ok(());
        }

        self.render_table()
    }

    /// `render()` on an output that is not a decorated section.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    fn render_table(&mut self) -> Result<()> {
        let horizontal = self.orientation == Orientation::Horizontal;
        let vertical = self.orientation == Orientation::Vertical;
        let first_headers = match self.headers.first() {
            Some(Row::Cells(cells)) => cells.clone(),
            _ => Arr::default(),
        };

        let mut rows: Arr<Row> = Arr::default();
        if horizontal {
            // A snapshot: `close_styles()` borrows `self` mutably.
            let sources: Vec<Row> = self.rows.values().cloned().collect();
            for (i, header) in first_headers.iter() {
                let mut row = Arr::list(vec![self.close_styles(header)?]);
                for source in &sources {
                    let Row::Cells(source) = source else {
                        continue;
                    };
                    match source.get(i) {
                        Some(cell) if !cell.is_null() => row.push(self.close_styles(cell)?),
                        _ if is_cell_with_colspan(header) => {
                            // Noop, there is a "title"
                        }
                        _ => row.push(Cell::null()),
                    }
                }
                rows.set(i, Row::Cells(row));
            }
        } else if vertical {
            let mut max_header_length = 0;
            let mut headers = Vec::with_capacity(first_headers.len());
            for header in first_headers.values() {
                let header = self.close_styles(header)?.to_php_string()?;
                max_header_length = max_header_length.max(self.width_of(&header)?);
                headers.push(header);
            }
            let divider = Cell::Table(TableCell::new("").into_separator());

            // A snapshot: the loop body borrows `self` mutably.
            let sources: Vec<Row> = self.rows.values().cloned().collect();
            for source in sources {
                let Row::Cells(source) = source else {
                    continue;
                };
                if !rows.is_empty() {
                    rows.push(Row::Cells(Arr::list(vec![divider.clone()])));
                }
                let contains_colspan = source.values().any(is_cell_with_colspan);
                let max_rows = headers.len().max(source.len());
                for i in 0..max_rows {
                    let cell = match source.get(i as i64) {
                        Some(cell) => self.close_styles(cell)?.to_php_string()?,
                        None => String::new(),
                    };
                    for (idx, part) in self.split_cell_lines(&cell)?.iter().enumerate() {
                        if !headers.is_empty() && !contains_colspan {
                            let header = headers.get(i).map_or("", String::as_str);
                            let line = if idx == 0 {
                                let pad = (max_header_length - self.width_of(header)?).max(0);
                                let header = OutputFormatter::escape_trailing_backslash(header);
                                format!("<comment>{}{header}</>: {part}", " ".repeat(pad as usize))
                            } else {
                                format!("{}  {part}", " ".repeat(max_header_length.max(0) as usize))
                            };
                            rows.push(Row::Cells(Arr::list(vec![Cell::from(line)])));
                        } else if !cell.is_empty() {
                            rows.push(Row::Cells(Arr::list(vec![Cell::from(part.as_str())])));
                        }
                    }
                }
            }
        } else {
            let mut merged: Vec<Row> = self.headers.clone();
            merged.push(Row::Divider);
            merged.extend(self.rows.values().cloned());
            for row in &mut merged {
                if let Row::Cells(cells) = row {
                    for (_, cell) in &mut cells.0 {
                        *cell = self.close_styles(cell)?;
                    }
                }
            }
            rows = Arr::list(merged);
        }

        self.calculate_number_of_columns(&rows);

        let row_groups = self.build_table_rows(rows)?;
        self.calculate_columns_width(&row_groups)?;

        let mut is_header = !horizontal;
        let mut is_first_row = horizontal;
        let is_markdown = self.style.kind == StyleKind::Markdown;
        // a title would break the delimiter row of a markdown table
        let mut has_title = self.header_title.as_deref().is_some_and(truthy) && !is_markdown;
        let mut previous_row: Option<Cells> = None;
        let mut pending_separators = 0;
        let headers_present = self
            .headers
            .iter()
            .any(|h| !matches!(h, Row::Cells(c) if c.is_empty()));
        // a markdown table must start with a header row, so one is added when the table has none
        let mut needs_markdown_header = is_markdown && (horizontal || vertical || !headers_present);

        for row_group in &row_groups {
            let mut is_header_separator_rendered = false;

            for row in row_group {
                let cells = match row {
                    Row::Divider => {
                        is_header = false;
                        // the delimiter row of a markdown table is written after its first header row
                        is_first_row = !is_markdown;
                        continue;
                    }
                    Row::Separator(_) => {
                        // defer rendering until the row below is known, to align crossings with it
                        pending_separators += 1;
                        continue;
                    }
                    Row::Cells(cells) if cells.is_empty() => continue,
                    Row::Cells(cells) => cells,
                };

                if needs_markdown_header {
                    let header = vec![Cell::from(""); self.number_of_columns.max(0) as usize];
                    let format = self.style.get_cell_header_format().to_owned();
                    self.render_row(&Arr::list(header), &format, None)?;
                    self.render_row_separator(Separator::TopBottom, None, None, None, None)?;
                    needs_markdown_header = false;
                    is_first_row = false;
                }

                while pending_separators > 0 {
                    self.render_row_separator(
                        Separator::Mid,
                        None,
                        None,
                        previous_row.as_ref(),
                        Some(cells),
                    )?;
                    pending_separators -= 1;
                }

                if is_header && !is_header_separator_rendered && self.style.display_outside_border()
                {
                    let title = if has_title {
                        self.header_title.clone()
                    } else {
                        None
                    };
                    let format = has_title.then(|| self.style.get_header_title_format().to_owned());
                    self.render_row_separator(
                        Separator::Top,
                        title.as_deref(),
                        format.as_deref(),
                        None,
                        Some(cells),
                    )?;
                    has_title = false;
                    is_header_separator_rendered = true;
                }

                if is_first_row {
                    let kind = if horizontal || !headers_present {
                        Separator::Top
                    } else {
                        Separator::TopBottom
                    };
                    let title = if has_title {
                        self.header_title.clone()
                    } else {
                        None
                    };
                    let format = has_title.then(|| self.style.get_header_title_format().to_owned());
                    self.render_row_separator(
                        kind,
                        title.as_deref(),
                        format.as_deref(),
                        previous_row.as_ref(),
                        Some(cells),
                    )?;
                    is_first_row = false;
                    has_title = false;
                }

                if vertical {
                    is_header = false;
                    is_first_row = false;
                }

                if horizontal {
                    let row_format = self.style.get_cell_row_format().to_owned();
                    let header_format = self.style.get_cell_header_format().to_owned();
                    self.render_row(cells, &row_format, Some(&header_format))?;
                } else {
                    let format = if is_header {
                        self.style.get_cell_header_format().to_owned()
                    } else {
                        self.style.get_cell_row_format().to_owned()
                    };
                    self.render_row(cells, &format, None)?;
                }

                if is_markdown && is_header {
                    // a markdown table has a single header row, so the next header rows are rendered as body rows
                    self.render_row_separator(Separator::TopBottom, None, None, None, None)?;
                    is_header = false;
                }

                previous_row = Some(cells.clone());
            }
        }

        while pending_separators > 0 {
            self.render_row_separator(Separator::Mid, None, None, previous_row.as_ref(), None)?;
            pending_separators -= 1;
        }

        if self.style.display_outside_border() {
            let title = self.footer_title.clone();
            let format = self.style.get_footer_title_format().to_owned();
            self.render_row_separator(
                Separator::Bottom,
                title.as_deref(),
                Some(&format),
                previous_row.as_ref(),
                None,
            )?;
        }

        self.cleanup();
        Ok(())
    }

    /// `renderRowSeparator($type, $title, $titleFormat, $rowAbove, $rowBelow)`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn render_row_separator(
        &mut self,
        kind: Separator,
        title: Option<&str>,
        title_format: Option<&str>,
        row_above: Option<&Cells>,
        row_below: Option<&Cells>,
    ) -> Result<()> {
        let count = self.number_of_columns;
        if count == 0 {
            return Ok(());
        }

        let borders: Vec<String> = self
            .style
            .get_border_chars()
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        if !truthy(&borders[0]) && !truthy(&borders[2]) && !truthy(self.style.get_crossing_char()) {
            return Ok(());
        }

        let crossings: Vec<String> = self
            .style
            .get_crossing_chars()
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let (horizontal, left_char, mid_char, right_char) = match kind {
            Separator::Mid => (&borders[2], &crossings[8], &crossings[0], &crossings[4]),
            Separator::Top => (&borders[0], &crossings[1], &crossings[2], &crossings[3]),
            Separator::TopBottom => (&borders[0], &crossings[9], &crossings[10], &crossings[11]),
            Separator::Bottom => (&borders[0], &crossings[7], &crossings[6], &crossings[5]),
        };

        // only draw a crossing where a vertical border meets the separator; a cell
        // spanning several columns has no border on the columns it covers
        let has_line_above = kind != Separator::Top;
        let has_line_below = kind != Separator::Bottom;
        let columns_above = row_above.map(|r| self.get_row_columns(r));
        let columns_below = row_below.map(|r| self.get_row_columns(r));

        let mut markup = left_char.clone();
        for column in 0..count {
            let width = self
                .effective_column_widths
                .get(column as usize)
                .copied()
                .unwrap_or(0);
            markup.push_str(&horizontal.repeat(width.max(0) as usize));
            if column == count - 1 {
                markup.push_str(right_char);
                continue;
            }
            let border_above = has_line_above
                && columns_above
                    .as_ref()
                    .is_none_or(|c| c.contains(&(column + 1)));
            let border_below = has_line_below
                && columns_below
                    .as_ref()
                    .is_none_or(|c| c.contains(&(column + 1)));
            // the one-sided junctions reuse the top/bottom crossing chars; for the "box-double"
            // style these are double-horizontal (╤/╧) while an inner separator is single (─), as
            // that style has no single-line ┬/┴ to fall back to
            markup.push_str(match (border_above, border_below) {
                (true, true) => mid_char,
                (false, true) => &crossings[2],
                (true, false) => &crossings[6],
                (false, false) => horizontal,
            });
        }

        if let Some(title) = title {
            let title_format = title_format.unwrap_or("%s");
            let mut formatted_title = sprintf_s(title_format, &[title])?;
            let mut title_length = self.width_of(&formatted_title)?;
            let markup_length = Helper::width(&markup) as i64;
            let limit = markup_length - 4;
            if title_length > limit {
                let format_length = self.width_of(&sprintf_s(title_format, &[""])?)?;
                let cut = Helper::substr_to_width(title, limit - format_length - 3);
                formatted_title = sprintf_s(title_format, &[&format!("{cut}...")])?;
                title_length = self.width_of(&formatted_title)?;
            }

            let title_start = (markup_length - title_length) / 2;
            let after = (title_start + title_length).max(0) as usize;
            // mb_substr() with a negative length leaves out the last characters
            let before = if title_start < 0 {
                (markup.chars().count() as i64 + title_start).max(0)
            } else {
                title_start
            } as usize;
            markup = format!(
                "{}{formatted_title}{}",
                mb_substr(&markup, 0, Some(before)),
                mb_substr(&markup, after, None)
            );
        }

        let line = sprintf_s(self.style.get_border_format(), &[&markup])?;
        self.writeln(&line)
    }

    /// `renderColumnSeparator($type)`.
    fn render_column_separator(&self, kind: Border) -> Result<String> {
        let borders = self.style.get_border_chars();
        let border = match kind {
            Border::Outside => borders[1],
            Border::Inside => borders[3],
        };
        sprintf_s(self.style.get_border_format(), &[border])
    }

    /// `renderRow($row, $cellFormat, $firstCellFormat)`.
    fn render_row(
        &mut self,
        row: &Cells,
        cell_format: &str,
        first_cell_format: Option<&str>,
    ) -> Result<()> {
        let mut row_content = self.render_column_separator(Border::Outside)?;
        let columns = self.get_row_columns(row);
        let last = columns.last().copied();
        for column in &columns {
            let format = match first_cell_format {
                Some(first) if truthy(first) && *column == 0 => first,
                _ => cell_format,
            };
            row_content.push_str(&self.render_cell(row, *column, format)?);
            row_content.push_str(&self.render_column_separator(if last == Some(*column) {
                Border::Outside
            } else {
                Border::Inside
            })?);
        }
        self.writeln(&row_content)
    }

    /// `renderCell($row, $column, $cellFormat)`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn render_cell(&mut self, row: &Cells, column: i64, cell_format: &str) -> Result<String> {
        let cell = row
            .get(column)
            .filter(|c| !c.is_null())
            .cloned()
            .unwrap_or_else(|| Cell::from(""));
        let text = cell.to_php_string()?;
        let effective = |c: i64| {
            self.effective_column_widths
                .get(c as usize)
                .copied()
                .unwrap_or(0)
        };
        let mut width = effective(column);
        if let Some(table_cell) = cell.as_table_cell()
            && table_cell.get_colspan() > 1
        {
            // add the width of the following columns(numbers of colspan).
            let separator_width = self.get_column_separator_width()?;
            for next_column in (column + 1)..(column + table_cell.get_colspan()) {
                width += separator_width + effective(next_column);
            }
        }

        // str_pad won't work properly with multi-byte strings, we need to fix the padding
        width += text.len() as i64 - self.width_of(&text)?;
        let style = self.get_column_style(column).clone();

        if cell.is_separator() {
            let fill = style.get_border_chars()[2].repeat(width.max(0) as usize);
            return sprintf_s(style.get_border_format(), &[&fill]);
        }

        let content = sprintf_s(style.get_cell_row_content_format(), &[&text])?;

        let mut cell_format = cell_format.to_owned();
        let pad_type = if let Some(cell_style) = cell.as_table_cell().and_then(TableCell::get_style)
        {
            // the lines of a cell split into several rows get the style of the cell, even when a tag wraps them
            if cell.as_table_cell().is_some_and(TableCell::is_line) || !styled_by_tag(&text)? {
                cell_format = if let Some(format) = cell_style.get_cell_format() {
                    format.to_owned()
                } else {
                    let tag = http_build_query(&cell_style.get_tag_options(), ";");
                    format!("<{tag}>%s</>")
                };
            }

            cell_style.get_pad_by_align()
        } else {
            style.get_pad_type()
        };

        let padded = str_pad(&content, width, style.get_padding_char(), pad_type);
        sprintf_s(
            &cell_format,
            &[&OutputFormatter::escape_trailing_backslash(&padded)],
        )
    }

    /// `calculateNumberOfColumns($rows)`.
    fn calculate_number_of_columns(&mut self, rows: &Arr<Row>) {
        self.number_of_columns = rows
            .values()
            .filter_map(|row| match row {
                Row::Cells(cells) => Some(number_of_columns(cells)),
                _ => None,
            })
            .fold(0, i64::max);
    }

    /// `buildTableRows($rows)`: each row with the extra lines its
    /// multi-line cells add.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    fn build_table_rows(&mut self, rows: Arr<Row>) -> Result<Vec<Vec<Row>>> {
        let mut rows = rows;
        let mut unmerged_rows: Arr<Arr<Cells>> = Arr::default();
        let is_markdown = self.style.kind == StyleKind::Markdown;
        let mut row_key = 0i64;
        while (row_key as usize) < rows.len() {
            rows = self.fill_next_rows(rows, row_key)?;

            // Remove any new line breaks and replace it with a new line
            let Some(Row::Cells(snapshot)) = rows.get(row_key).cloned() else {
                row_key += 1;
                continue;
            };
            let mut first_column = 0;
            for (column, cell) in snapshot.iter() {
                let colspan = cell.colspan();
                let columns = first_column..first_column + colspan;
                first_column += colspan;

                let mut min_wrapped_width = 0;
                let mut width_applied: Vec<(bool, i64)> = Vec::new(); // (is max, column)
                let length_column_border = self.get_column_separator_width()?
                    + Helper::width(self.style.get_cell_row_content_format()) as i64
                    - 2;
                for i in columns.clone() {
                    if let Some(max) = self.column_max_widths.get(&i) {
                        min_wrapped_width += max;
                        width_applied.push((true, i));
                    } else if self.column_widths.get(&i).copied().unwrap_or(0) > 0 && colspan > 1 {
                        min_wrapped_width += self.column_widths.get(&i).copied().unwrap_or(0);
                        width_applied.push((false, i));
                    }
                }
                if width_applied.len() == 1 {
                    if colspan > 1 {
                        min_wrapped_width *= colspan; // previous logic
                    }
                } else if width_applied.len() > 1 {
                    min_wrapped_width += (width_applied.len() as i64 - 1) * length_column_border;
                }

                let table_cell = cell.as_table_cell();
                let cell_style = table_cell.and_then(TableCell::get_style);
                let mut text = cell.to_php_string()?;
                let mut cell_width = self.width_of(&text)?;
                let wrapped = min_wrapped_width != 0 && cell_width > min_wrapped_width;
                if wrapped {
                    // the wrapped cell is already formatted and gets formatted again when rendered
                    text = self
                        .formatter()
                        .format_and_wrap(Some(&text), min_wrapped_width.max(0) as usize)?
                        .replace('<', "\\<")
                        .replace('>', "\\>");
                }
                // update minimal columnWidths for spanned columns
                if colspan > 1 && min_wrapped_width > 0 {
                    let mut processed: Vec<i64> = Vec::new();
                    cell_width = cell_width.min(min_wrapped_width);
                    for (is_max, item_column) in &width_applied {
                        let max = self
                            .column_max_widths
                            .get(item_column)
                            .copied()
                            .unwrap_or(0);
                        let configured = self
                            .configured_column_widths
                            .get(item_column)
                            .copied()
                            .unwrap_or(0);
                        if *is_max && cell_width >= max {
                            self.column_widths.insert(*item_column, max);
                            processed.push(*item_column);
                            cell_width -= max + length_column_border;
                        } else if !*is_max && configured > 0 {
                            // this column already covers part of the cell, so share only the rest
                            processed.push(*item_column);
                            cell_width -= configured + length_column_border;
                        }
                    }
                    for i in columns {
                        if processed.contains(&i) {
                            continue;
                        }
                        // a width set through setColumnWidth() is a minimum, unlike one computed for an earlier row
                        let configured =
                            self.configured_column_widths.get(&i).copied().unwrap_or(0);
                        self.column_widths
                            .insert(i, configured.max(cell_width + length_column_border));
                    }
                }

                if is_markdown && !cell.is_separator() {
                    let escaped = escape_markdown(&text);
                    let cell = if table_cell.is_some() && !wrapped
                        || colspan > 1
                        || cell_style.is_some()
                    {
                        Cell::Table(TableCell::spanning(escaped, colspan, cell_style))
                    } else {
                        Cell::from(escaped)
                    };
                    if let Some(Row::Cells(cells)) = rows.get_mut(row_key) {
                        cells.set(column, cell);
                    }

                    continue;
                }
                if !wrapped && !text.contains('\n') {
                    continue;
                }
                text = text.replace("\r\n", "\n");
                if !wrapped {
                    text = self.close_line_styles(text, Some("\n"))?;
                }
                let last = text.matches('\n').count();
                for (line_key, line) in text.split('\n').enumerate() {
                    let mut line = OutputFormatter::escape_trailing_backslash(line);
                    if line_key != last {
                        line.push_str("<fg=default;bg=default></>");
                    }
                    let line_key = line_key as i64;
                    let line = if colspan > 1 || cell_style.is_some() {
                        Cell::Table(TableCell::spanning(line, colspan, cell_style).into_line())
                    } else {
                        Cell::from(line)
                    };
                    if line_key == 0 {
                        if let Some(Row::Cells(cells)) = rows.get_mut(row_key) {
                            cells.set(column, line);
                        }
                    } else {
                        let exists = unmerged_rows
                            .get(row_key)
                            .is_some_and(|lines| lines.contains_key(line_key));
                        if !exists {
                            let copy = copy_row(&rows, row_key);
                            if !unmerged_rows.contains_key(row_key) {
                                unmerged_rows.set(row_key, Arr::default());
                            }
                            if let Some(lines) = unmerged_rows.get_mut(row_key) {
                                lines.set(line_key, copy);
                            }
                        }
                        if let Some(lines) = unmerged_rows.get_mut(row_key)
                            && let Some(copy) = lines.get_mut(line_key)
                        {
                            copy.set(column, line);
                        }
                    }
                }
            }
            row_key += 1;
        }

        // TableRows: each row and its extra lines
        let mut groups = Vec::with_capacity(rows.len());
        for (row_key, row) in rows.iter() {
            let mut group = vec![self.fill_cells_row(row)];
            if let Some(lines) = unmerged_rows.get(row_key) {
                for line in lines.values() {
                    group.push(Row::Cells(self.fill_cells(line)));
                }
            }
            groups.push(group);
        }
        Ok(groups)
    }

    /// `fillNextRows($rows, $line)`: the cells a rowspan adds to the row
    /// below.
    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn fill_next_rows(&mut self, mut rows: Arr<Row>, line: i64) -> Result<Arr<Row>> {
        let Some(Row::Cells(snapshot)) = rows.get(line).cloned() else {
            return Ok(rows);
        };
        // only fill the next row, the rows below are filled from that row after its own cells that span rows
        let mut unmerged_row: Vec<(i64, Cell)> = Vec::new();
        let mut column = 0;
        for (cell_key, cell) in snapshot.iter() {
            cell.check()?;
            if let Some(table_cell) = cell.as_table_cell().filter(|c| c.get_rowspan() > 1) {
                let mut nb_lines = table_cell.get_rowspan() - 1;
                let (colspan, style) = (table_cell.get_colspan(), table_cell.get_style());
                let text = table_cell.value();
                let value = if text.contains('\n') {
                    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
                    let lines = self.split_cell_lines(text)?;
                    let (first, rest) = lines
                        .split_first()
                        .map_or(("", &[][..]), |(first, rest)| (first.as_str(), rest));
                    nb_lines = nb_lines.max(rest.len() as i64);

                    if let Some(Row::Cells(cells)) = rows.get_mut(line) {
                        let first = TableCell::spanning(first, colspan, style).into_line();
                        cells.set(cell_key, Cell::Table(first));
                    }
                    rest.join(eol)
                } else {
                    String::new()
                };

                let below = TableCell::spanning(value, colspan, style)
                    .with_rowspan(nb_lines)
                    .into_line();
                unmerged_row.push((column, Cell::Table(below)));
            }

            column += cell.colspan();
        }

        if unmerged_row.is_empty() {
            return Ok(rows);
        }

        let unmerged_columns: i64 = unmerged_row.iter().map(|(_, cell)| cell.colspan()).sum();
        // we need to know if the unmerged row will be merged or inserted into the rows
        if let Some(Row::Cells(target)) = rows.get_mut(line + 1)
            && number_of_columns(target) + unmerged_columns <= self.number_of_columns
        {
            for (column, cell) in unmerged_row {
                // insert cell into row at column position
                target.splice_insert(cell_position(target, column) as i64, cell);
            }
        } else {
            let mut row = copy_row(&rows, line);
            for (column, cell) in unmerged_row {
                row.splice_replace(cell_position(&row, column), cell);
            }
            rows.splice_insert(line + 1, Row::Cells(row));
        }

        Ok(rows)
    }

    /// `closeStyles($cell)`: the cell without styles that it leaves open at
    /// its end.
    fn close_styles(&mut self, cell: &Cell) -> Result<Cell> {
        let text = match cell {
            Cell::Table(table_cell) => table_cell.value(),
            Cell::Value(Value::String(text)) => &*text.to_string_lossy(),
            Cell::Value(_) => return Ok(cell.clone()),
        };
        let closed = self.close_line_styles(text.to_owned(), None)?;
        if closed == text {
            return Ok(cell.clone());
        }
        Ok(match cell.as_table_cell() {
            Some(table_cell) => Cell::Table(table_cell.with_value(closed)),
            None => Cell::from(closed),
        })
    }

    /// `splitCellLines($cell)`.
    fn split_cell_lines(&mut self, cell: &str) -> Result<Vec<String>> {
        let cell = self.close_line_styles(cell.replace("\r\n", "\n"), Some("\n"))?;
        Ok(cell.split('\n').map(str::to_owned).collect())
    }

    /// `closeStyles($cell, $eol)` of a text: closes the styles that are left
    /// open at its end, or, with an `eol`, closes the styles that span a line
    /// break at the end of each line, and reopens them on the next line.
    fn close_line_styles(&mut self, value: String, eol: Option<&str>) -> Result<String> {
        if !value.contains('<') || eol.is_some_and(|eol| !value.contains(eol)) {
            return Ok(value);
        }

        let lines: Vec<&str> = match eol {
            Some(eol) => value.split(eol).collect(),
            None => vec![&value],
        };
        // the tags that are open at the start of each line, then at the end of the last one
        let mut open_tags: Vec<Vec<OpenTag<'_>>> = vec![Vec::new()];
        for line in &lines {
            let mut open = open_tags.last().cloned().unwrap_or_default();
            for tag in output_formatter::tags(line) {
                if tag == "</>" {
                    open.pop();
                    continue;
                }
                // the formatter pushes the style of a style tag, and prints any other tag as is
                let Some(style) = self.tag_style(tag[1..].trim_start_matches('/'))? else {
                    continue;
                };
                if !tag.starts_with("</") {
                    // a closing tag cannot contain an escaped "<" or ">"
                    let closing = if tag[1..tag.len() - 1].contains(['<', '>']) {
                        "</>".to_owned()
                    } else {
                        format!("</{}", &tag[1..])
                    };
                    open.push(OpenTag {
                        tag,
                        style,
                        closing,
                    });
                } else if let Some(at) = open.iter().rposition(|tag| tag.style == style) {
                    // like the formatter, close the last tag that has the same style, and the ones opened after it
                    open.truncate(at);
                }
            }
            open_tags.push(open);
        }

        let end = open_tags.len() - usize::from(eol.is_some());
        if open_tags[1..end].iter().all(Vec::is_empty) {
            return Ok(value);
        }

        let lines: Vec<String> = lines
            .iter()
            .zip(open_tags.windows(2))
            .map(|(line, tags)| {
                // closing tags go before the trailing backslashes of the line, which would escape them otherwise
                let text = line.trim_end_matches('\\');
                let opening: String = tags[0].iter().map(|tag| tag.tag).collect();
                let closing: String = tags[1].iter().rev().map(|tag| &*tag.closing).collect();
                format!("{opening}{text}{closing}{}", &line[text.len()..])
            })
            .collect();

        Ok(lines.join(eol.unwrap_or_default()))
    }

    /// `$this->tagStyles[$name]`: the codes of the style of a tag, `None`
    /// for a tag that is not a style.
    fn tag_style(&mut self, name: &str) -> Result<Option<String>> {
        if let Some(style) = self.tag_styles.get(name) {
            return Ok(style.clone());
        }
        let formatter = self.formatter();
        let style = if formatter.format(Some(&format!("<{name}")))?.is_empty() {
            Some(formatter.get_style_stack().pop(None)?.apply(""))
        } else {
            None
        };
        self.tag_styles.insert(name.to_owned(), style.clone());
        Ok(style)
    }

    /// `fillCells($row)` of a row (a separator stays as it is).
    fn fill_cells_row(&self, row: &Row) -> Row {
        match row {
            Row::Cells(cells) => Row::Cells(self.fill_cells(cells)),
            other => other.clone(),
        }
    }

    /// `fillCells($row)`: an empty cell after a colspan cell for each column
    /// it covers.
    fn fill_cells(&self, row: &Cells) -> Cells {
        let mut new_row = Vec::with_capacity(row.len());
        for cell in row.values() {
            match cell.as_table_cell().filter(|cell| cell.get_colspan() > 1) {
                Some(table_cell) => {
                    new_row.push(if self.style.kind == StyleKind::Markdown {
                        // markdown has no colspan and needs one cell per column, so the cell only fills the first column it spans
                        let style = table_cell.get_style();
                        Cell::Table(TableCell::spanning(table_cell.value(), 1, style))
                    } else {
                        cell.clone()
                    });
                    for _ in 1..table_cell.get_colspan() {
                        new_row.push(Cell::from(""));
                    }
                }
                None => new_row.push(cell.clone()),
            }
        }
        if new_row.is_empty() {
            row.clone()
        } else {
            Arr::list(new_row)
        }
    }

    /// `getRowColumns($row)`: the columns a row's cells start, those a
    /// colspan covers left out.
    fn get_row_columns(&self, row: &Cells) -> Vec<i64> {
        // range(0, $n - 1): with no column, PHP's range(0, -1) is [0, -1]
        let mut columns: Vec<i64> = if self.number_of_columns > 0 {
            (0..self.number_of_columns).collect()
        } else {
            vec![0, -1]
        };
        for (cell_key, cell) in row.iter() {
            if let Some(table_cell) = cell.as_table_cell()
                && table_cell.get_colspan() > 1
            {
                // exclude grouped columns.
                let covered = cell_key + 1..=cell_key + table_cell.get_colspan() - 1;
                columns.retain(|c| !covered.contains(c));
            }
        }
        columns
    }

    /// `calculateColumnsWidth($groups)`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn calculate_columns_width(&mut self, groups: &[Vec<Row>]) -> Result<()> {
        let n = self.number_of_columns.max(0) as usize;
        // Initialize max widths for all columns
        let mut max_column_widths = vec![0i64; n];

        // Single pass through all rows to calculate all column widths at once
        for group in groups {
            for row in group {
                let Row::Cells(row) = row else {
                    continue;
                };
                let mut row = row.clone();

                // Process TableCell colspan splitting once per row
                for (i, cell) in row.clone().iter() {
                    if let Some(table_cell) = cell.as_table_cell()
                        && table_cell.get_colspan() > 1
                    {
                        let text_content =
                            Helper::remove_decoration(self.formatter(), table_cell.value())?;
                        let text_length = Helper::width(&text_content) as i64;
                        if text_length > 0 {
                            let chunk = (text_length + table_cell.get_colspan() - 1)
                                / table_cell.get_colspan();
                            // split the width, not the text: a grapheme can have several characters, and a character can take several columns
                            let mut left = text_length;
                            let mut position = i;
                            while left > 0 {
                                let content = " ".repeat(chunk.min(left) as usize);
                                row.set(position, Cell::from(content));
                                left -= chunk;
                                position += 1;
                            }
                        }
                    }
                }

                // Calculate width for each column in this row
                for (column, max) in max_column_widths.iter_mut().enumerate() {
                    let cell_width = self.get_cell_width(&row, column as i64)?;
                    if cell_width > *max {
                        *max = cell_width;
                    }
                }
            }
        }

        self.effective_column_widths = max_column_widths
            .iter()
            .zip(0..)
            .map(|(width, column)| {
                let format = self.get_column_style(column).get_cell_row_content_format();
                width + Helper::width(format) as i64 - 2
            })
            .collect();
        Ok(())
    }

    /// `getColumnSeparatorWidth()`.
    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn get_column_separator_width(&self) -> Result<i64> {
        let border = sprintf_s(
            self.style.get_border_format(),
            &[self.style.get_border_chars()[3]],
        )?;
        Ok(Helper::width(&border) as i64)
    }

    /// `getCellWidth($row, $column, $formatter)`.
    fn get_cell_width(&mut self, row: &Cells, column: i64) -> Result<i64> {
        let mut cell_width = if let Some(cell) = row.get(column).filter(|c| !c.is_null()) {
            let text = cell.to_php_string()?;
            self.width_of(&text)?
        } else {
            0
        };
        let column_width = self.column_widths.get(&column).copied().unwrap_or(0);
        cell_width = cell_width.max(column_width);
        Ok(match self.column_max_widths.get(&column) {
            Some(max) if self.style.kind != StyleKind::Markdown => (*max).min(cell_width),
            _ => cell_width,
        })
    }

    /// `cleanup()`.
    fn cleanup(&mut self) {
        self.effective_column_widths.clear();
        self.tag_styles.clear();
        self.number_of_columns = 0;
    }
}

/// `$cell instanceof TableCell && $cell->getColspan() >= 2`.
fn is_cell_with_colspan(cell: &Cell) -> bool {
    cell.as_table_cell().is_some_and(|c| c.get_colspan() >= 2)
}

/// A string's truthiness: "" and "0" are false.
fn truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

/// `getNumberOfColumns($row)`.
#[expect(
    clippy::cast_possible_wrap,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
fn number_of_columns(row: &Cells) -> i64 {
    row.len() as i64
        + row
            .values()
            .map(|c| c.as_table_cell().map_or(0, |t| t.get_colspan() - 1))
            .sum::<i64>()
}

/// `copyRow($rows, $line)`: the row's cells emptied, colspans kept.
fn copy_row(rows: &Arr<Row>, line: i64) -> Cells {
    let Some(Row::Cells(row)) = rows.get(line) else {
        // a separator row has no cells to copy; a missing one is null,
        // which PHP turns into an empty array when a cell is set
        return Arr::default();
    };
    let mut copy = Arr::default();
    for (key, value) in row.iter() {
        let empty = match value.as_table_cell() {
            Some(cell) => Cell::Table(TableCell::spanning("", cell.get_colspan(), None)),
            None => Cell::from(""),
        };
        copy.set(key, empty);
    }
    copy
}

/// `getCellPosition($row, $column)`: the position in the row of the cell
/// that starts at the column.
fn cell_position(row: &Cells, column: i64) -> usize {
    let mut column = column;
    row.values()
        .take_while(|cell| {
            let before = column > 0;
            column -= cell.colspan();
            before
        })
        .count()
}

/// A tag that is open at the end of a line of a cell.
#[derive(Debug, Clone)]
struct OpenTag<'t> {
    tag: &'t str,
    style: String,
    closing: String,
}

/// A cell of a markdown table: `|` escaped and line breaks as `<br>`. The
/// backslashes before a `<br>` are doubled so that markdown does not escape
/// it, and one is added that the output formatter removes.
fn escape_markdown(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut escaped = String::with_capacity(text.len());
    let mut lines = text.split('\n').peekable();
    while let Some(line) = lines.next() {
        let line = line.replace('|', "\\|");
        escaped.push_str(&line);
        if lines.peek().is_some() {
            let backslashes = &line[line.trim_end_matches('\\').len()..];
            if !backslashes.is_empty() {
                escaped.push_str(backslashes);
                escaped.push('\\');
            }
            escaped.push_str("<br>");
        }
    }
    escaped
}

/// `preg_match('/^<(\w+|(\w+=[\w,]+;?)*)>.+<\/(\w+|(\w+=\w+;?)*)?>$/', $cell)`.
fn styled_by_tag(cell: &str) -> Result<bool> {
    thread_local! {
        static PATTERN: Option<Regex> = Regex::new(
            r"^<([A-Za-z0-9_]+|([A-Za-z0-9_]+=[A-Za-z0-9_,]+;?)*)>.+</([A-Za-z0-9_]+|([A-Za-z0-9_]+=[A-Za-z0-9_]+;?)*)?>\n?\z",
        )
        .ok();
    }
    PATTERN.with(|p| match p {
        Some(regex) => regex
            .is_match(cell)
            .map_err(|e| ConsoleError::Runtime(format!("Table: {e}"))),
        None => Err(ConsoleError::Logic(
            "Table: invalid cell style pattern".to_owned(),
        )),
    })
}

/// `initStyles()`.
fn init_styles() -> HashMap<String, TableStyle> {
    let mut markdown = TableStyle::new();
    markdown.kind = StyleKind::Markdown;
    markdown
        .set_default_crossing_char("|")
        .set_display_outside_border(false);

    let mut borderless = TableStyle::new();
    borderless
        .set_horizontal_border_chars("=", None)
        .set_vertical_border_chars(" ", None)
        .set_default_crossing_char(" ");

    let mut compact = TableStyle::new();
    compact
        .set_horizontal_border_chars("", None)
        .set_vertical_border_chars("", None)
        .set_default_crossing_char("")
        .set_cell_row_content_format("%s ");

    let mut style_guide = TableStyle::new();
    style_guide
        .set_horizontal_border_chars("-", None)
        .set_vertical_border_chars(" ", None)
        .set_default_crossing_char(" ")
        .set_cell_header_format("%s");

    let mut boxed = TableStyle::new();
    boxed
        .set_horizontal_border_chars("─", None)
        .set_vertical_border_chars("│", None)
        .set_crossing_chars(
            "┼", "┌", "┬", "┐", "┤", "┘", "┴", "└", "├", None, None, None,
        );

    let mut box_double = TableStyle::new();
    box_double
        .set_horizontal_border_chars("═", Some("─"))
        .set_vertical_border_chars("║", Some("│"))
        .set_crossing_chars(
            "┼",
            "╔",
            "╤",
            "╗",
            "╢",
            "╝",
            "╧",
            "╚",
            "╟",
            Some("╠"),
            Some("╪"),
            Some("╣"),
        );

    HashMap::from([
        ("default".to_owned(), TableStyle::new()),
        ("markdown".to_owned(), markdown),
        ("borderless".to_owned(), borderless),
        ("compact".to_owned(), compact),
        ("symfony-style-guide".to_owned(), style_guide),
        ("box".to_owned(), boxed),
        ("box-double".to_owned(), box_double),
    ])
}

/// `STR_PAD_*` as PHP constants, for callers that hold them as ints.
pub fn pad_type(value: i64) -> Option<PadType> {
    PadType::from_value(value)
}

//! `TableTest`, `TableStyleTest` and `TableCellStyleTest`, with upstream's
//! names and assertions. The data providers are replayed from
//! `tests/data/table_test.json`, recorded on the oracle
//! (`scripts/record.sh console`); `TableCell`, `TableSeparator` and
//! `TableCellStyle` objects arrive with their options.
//!
//! Upstream: symfony/console Tests/Helper/TableTest.php Tests/Helper/TableStyleTest.php Tests/Helper/TableCellStyleTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::{Arc, Mutex};

use common::{rows, set_headers, text};
use php2rs_compatibility_tools::value::vectors::decode;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::helper::Helper;
use php2rs_rustfony_console::helper::table::{Arr, Row, Table};
use php2rs_rustfony_console::helper::table_cell::{Cell, CellOption, TableCell, TableCellStyle};
use php2rs_rustfony_console::helper::table_style::{PadType, TableStyle};
use php2rs_rustfony_console::output::console_section_output::{
    ConsoleSectionOutput, Sections, SharedStream,
};
use php2rs_rustfony_console::output::output::{OutputInterface, StreamOutput, VERBOSITY_NORMAL};
use php2rs_rustfony_console::output::test_output::MemoryStream;
use rstest::rstest;

use crate::common;

type R = Result<(), ConsoleError>;

/// `getOutputStream($decorated)`.
fn output_stream(decorated: bool) -> StreamOutput<Vec<u8>> {
    StreamOutput::new(Vec::new(), false, VERBOSITY_NORMAL, Some(decorated), None)
}

/// `getOutputContent($output)`.
fn output_content(output: &mut StreamOutput<Vec<u8>>) -> String {
    String::from_utf8_lossy(output.get_stream()).into_owned()
}

fn colspan(value: &str, n: i64) -> Cell {
    Cell::Table(TableCell::with_options(value, &[("colspan", CellOption::Int(n))]).expect("cell"))
}

fn rowspan(value: &str, n: i64) -> Cell {
    Cell::Table(TableCell::with_options(value, &[("rowspan", CellOption::Int(n))]).expect("cell"))
}

fn styled(value: &str, style: &TableCellStyle) -> Cell {
    let style = CellOption::Style(style.clone());
    Cell::Table(TableCell::with_options(value, &[("style", style)]).expect("cell"))
}

/// What a table renders on `getOutputStream($decorated)` once `build` has
/// filled it.
fn render(
    decorated: bool,
    build: impl FnOnce(&mut Table<'_>) -> R,
) -> Result<String, ConsoleError> {
    let mut output = output_stream(decorated);
    let mut table = Table::new(&mut output);
    build(&mut table)?;
    table.render()?;
    Ok(output_content(&mut output))
}

fn boxed() -> TableStyle {
    let mut style = TableStyle::new();
    style
        .set_horizontal_border_chars("─", None)
        .set_vertical_border_chars("│", None)
        .set_crossing_chars(
            "┼", "┌", "┬", "┐", "┤", "┘", "┴", "└", "├", None, None, None,
        );
    style
}

fn row(cells: &[&str]) -> Row {
    Row::cells(cells.iter().copied())
}

// Recorded providers

struct Provider {
    args: Vec<Value>,
    name: String,
}

fn provider(test: &str) -> Vec<Provider> {
    let json: serde_json::Value =
        serde_json::from_str(include_str!("data/table_test.json")).expect("provider JSON");
    json[test]["rows"]
        .as_array()
        .expect("provider rows")
        .iter()
        .map(|row| Provider {
            name: row[0].as_str().unwrap_or_default().to_owned(),
            args: row[1]
                .as_array()
                .expect("arguments")
                .iter()
                .map(|arg| decode(arg).expect("typed value"))
                .collect(),
        })
        .collect()
}

fn render_rows(mode: &str) -> R {
    for p in provider("testRender") {
        let (headers, given, style, expected) =
            (&p.args[0], &p.args[1], text(&p.args[2]), text(&p.args[3]));
        let decorated = matches!(p.args.get(4), Some(Value::Bool(true)));
        let mut output = output_stream(decorated);
        {
            let mut table = Table::new(&mut output);
            set_headers(&mut table, headers);
            match mode {
                "set" => {
                    table.set_rows(rows(given));
                }
                "add" => {
                    table.add_rows(rows(given));
                }
                _ => {}
            }
            table.set_style(&style)?;
            if mode == "one" {
                for row in rows(given) {
                    table.add_row(row);
                }
            }
            table.render()?;
        }
        assert_eq!(expected, output_content(&mut output), "row {}", p.name);
    }
    Ok(())
}

#[test]
fn testRender() -> R {
    render_rows("set")
}

#[test]
fn testRenderAddRows() -> R {
    render_rows("add")
}

#[test]
fn testRenderAddRowsOneByOne() -> R {
    render_rows("one")
}

#[test]
fn testRenderMultiByte() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["■■"])
        .set_rows(vec![Row::cells([1234])])
        .set_style("default")?
        .render()?;
    assert_eq!(
        "+------+\n| ■■   |\n+------+\n| 1234 |\n+------+\n",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testTableCellWithNumericIntValue() -> R {
    let mut output = output_stream(false);
    // new TableCell(12345): the int is coerced to "12345"
    Table::new(&mut output)
        .set_rows(vec![Row::cells([TableCell::new(12345.to_string())])])
        .render()?;
    assert_eq!(
        "+-------+\n| 12345 |\n+-------+\n",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testTableCellWithNumericFloatValue() -> R {
    let mut output = output_stream(false);
    // new TableCell(12345.01): the float is coerced to "12345.01"
    let value = php2rs_compatibility_tools::value::numeric::float_to_string(12345.01);
    Table::new(&mut output)
        .set_rows(vec![Row::cells([TableCell::new(value)])])
        .render()?;
    assert_eq!(
        "+----------+\n| 12345.01 |\n+----------+\n",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testStyle() -> R {
    let mut style = TableStyle::new();
    style
        .set_horizontal_border_chars(".", None)
        .set_vertical_border_chars(".", None)
        .set_default_crossing_char(".");
    Table::set_style_definition("dotfull", style);

    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["Foo"])
        .set_rows(vec![row(&["Bar"])])
        .set_style("dotfull")?
        .render()?;
    assert_eq!(
        ".......\n. Foo .\n.......\n. Bar .\n.......\n",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testRowSeparator() -> R {
    let mut output = output_stream(false);
    {
        let mut table = Table::new(&mut output);
        table.set_headers(["Foo"]).set_rows(vec![
            row(&["Bar1"]),
            Row::separator(),
            row(&["Bar2"]),
            Row::separator(),
            row(&["Bar3"]),
        ]);
        table.render()?;
        let ret: *const Table<'_> = table.add_row(Row::separator());
        assert!(
            std::ptr::eq(ret, &raw const table),
            "fluent interface on addRow() with a single TableSeparator() works"
        );
    }
    assert_eq!(
        "+------+\n| Foo  |\n+------+\n| Bar1 |\n+------+\n| Bar2 |\n+------+\n| Bar3 |\n+------+\n",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testRenderMultiCalls() -> R {
    let mut output = output_stream(false);
    {
        let mut table = Table::new(&mut output);
        table.set_rows(vec![Row::cells([colspan("foo", 2)])]);
        table.render()?;
        table.render()?;
        table.render()?;
    }
    assert_eq!(
        "+--------+\n| foo    |\n+--------+\n+--------+\n| foo    |\n+--------+\n+--------+\n| foo    |\n+--------+\n",
        output_content(&mut output)
    );
    Ok(())
}

fn books_with_price() -> Vec<Row> {
    vec![
        row(&["99921-58-10-7", "Divine Comedy", "Dante Alighieri", "9.95"]),
        row(&[
            "9971-5-0210-0",
            "A Tale of Two Cities",
            "Charles Dickens",
            "139.25",
        ]),
    ]
}

fn pad_left() -> Result<TableStyle, ConsoleError> {
    let mut style = TableStyle::new();
    style.set_pad_type(0)?; // STR_PAD_LEFT
    Ok(style)
}

#[test]
fn testColumnStyle() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["ISBN", "Title", "Author", "Price"])
        .set_rows(books_with_price())
        .set_column_table_style(3, pad_left()?)
        .render()?;
    assert_eq!(
        "+---------------+----------------------+-----------------+--------+
| ISBN          | Title                | Author          |  Price |
+---------------+----------------------+-----------------+--------+
| 99921-58-10-7 | Divine Comedy        | Dante Alighieri |   9.95 |
| 9971-5-0210-0 | A Tale of Two Cities | Charles Dickens | 139.25 |
+---------------+----------------------+-----------------+--------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testThrowsWhenTheCellInAnArray() {
    let mut output = output_stream(false);
    let error = Table::new(&mut output)
        .set_headers(["ISBN", "Title", "Author", "Price"])
        .set_rows(vec![Row::cells([
            Cell::from("99921-58-10-7"),
            Cell::Value(Value::Array(PhpArray::new())),
            Cell::from("Dante Alighieri"),
            Cell::from("9.95"),
        ])])
        .render()
        .expect_err("InvalidArgumentException");
    assert!(matches!(error, ConsoleError::InvalidArgument(_)));
    assert_eq!(
        "A cell must be a TableCell, a scalar or an object implementing \"__toString()\", \"array\" given.",
        error.message()
    );
}

const COLUMN_WIDTH_EXPECTED: &str =
    "+-----------------+----------------------+-----------------+------------+
| ISBN            | Title                | Author          |      Price |
+-----------------+----------------------+-----------------+------------+
| 99921-58-10-7   | Divine Comedy        | Dante Alighieri |       9.95 |
| 9971-5-0210-0   | A Tale of Two Cities | Charles Dickens |     139.25 |
+-----------------+----------------------+-----------------+------------+
";

#[test]
fn testColumnWidth() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["ISBN", "Title", "Author", "Price"])
        .set_rows(books_with_price())
        .set_column_width(0, 15)
        .set_column_width(3, 10)
        .set_column_table_style(3, pad_left()?)
        .render()?;
    assert_eq!(COLUMN_WIDTH_EXPECTED, output_content(&mut output));
    Ok(())
}

#[test]
fn testColumnWidths() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["ISBN", "Title", "Author", "Price"])
        .set_rows(books_with_price())
        .set_column_widths(&[(0, 15), (1, 0), (2, -1), (3, 10)])
        .set_column_table_style(3, pad_left()?)
        .render()?;
    assert_eq!(COLUMN_WIDTH_EXPECTED, output_content(&mut output));
    Ok(())
}

#[test]
fn testColumnWidthIsKeptWhenARowSpansColumns() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["ISBN", "Author"])
        .set_rows(vec![
            row(&["9971-5-0210-0", "Dante Alighieri"]),
            Row::cells([colspan("span", 2)]),
        ])
        .set_column_width(0, 20)
        .render()?;
    assert_eq!(
        "+----------------------+-----------------+
| ISBN                 | Author          |
+----------------------+-----------------+
| 9971-5-0210-0        | Dante Alighieri |
| span                                   |
+----------------------------------------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testColumnMinWidthDoesNotInflateSiblingColumns() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["A", "B"])
        .set_rows(vec![
            row(&["x", "y"]),
            Row::cells([colspan("short span", 2)]),
        ])
        .set_column_width(0, 20)
        .render()?;
    assert_eq!(
        "+----------------------+-------+
| A                    | B     |
+----------------------+-------+
| x                    | y     |
| short span                   |
+------------------------------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testColumnWidthComputedForASpanningRowIsNotReusedByTheNextOne() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_headers(["H0", "H1"])
        .set_rows(vec![
            row(&["value0", "value1"]),
            Row::cells([colspan("zzzzz", 2)]),
            Row::cells([colspan("qq", 2)]),
        ])
        .set_column_max_width(1, 6)
        .render()?;
    assert_eq!(
        "+--------+--------+
| H0     | H1     |
+--------+--------+
| value0 | value1 |
| zzzzz           |
| qq              |
+-----------------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testAppendRowWithoutSectionOutput() {
    let mut output = output_stream(false);
    let error = Table::new(&mut output)
        .append_row(row(&[
            "9971-5-0210-0",
            "A Tale of Two Cities",
            "Charles Dickens",
            "139.25",
        ]))
        .map(|_| ())
        .expect_err("RuntimeException");
    assert!(matches!(error, ConsoleError::Runtime(_)));
    assert_eq!(
        "Output should be an instance of \"Symfony\\Component\\Console\\Output\\ConsoleSectionOutput\" when calling \"Symfony\\Component\\Console\\Helper\\Table::appendRow\".",
        error.message()
    );
}

#[test]
fn testIsNotDefinedStyleException() {
    let mut output = output_stream(false);
    let error = Table::new(&mut output)
        .set_style("absent")
        .map(|_| ())
        .expect_err("InvalidArgumentException");
    assert!(matches!(error, ConsoleError::InvalidArgument(_)));
    assert_eq!("Style \"absent\" is not defined.", error.message());
}

#[test]
fn testGetStyleDefinition() {
    let error = Table::get_style_definition("absent").expect_err("InvalidArgumentException");
    assert!(matches!(error, ConsoleError::InvalidArgument(_)));
    assert_eq!("Style \"absent\" is not defined.", error.message());
}

#[test]
fn testSetTitle() -> R {
    for p in provider("testSetTitle") {
        let header_title = (!p.args[0].is_null()).then(|| text(&p.args[0]));
        let footer_title = (!p.args[1].is_null()).then(|| text(&p.args[1]));
        let mut output = output_stream(false);
        Table::new(&mut output)
            .set_header_title(header_title.as_deref())
            .set_footer_title(footer_title.as_deref())
            .set_headers(["ISBN", "Title", "Author"])
            .set_rows(vec![
                row(&["99921-58-10-7", "Divine Comedy", "Dante Alighieri"]),
                row(&["9971-5-0210-0", "A Tale of Two Cities", "Charles Dickens"]),
                row(&["960-425-059-0", "The Lord of the Rings", "J. R. R. Tolkien"]),
                row(&[
                    "80-902734-1-6",
                    "And Then There Were None",
                    "Agatha Christie",
                ]),
            ])
            .set_style(&text(&p.args[2]))?
            .render()?;
        assert_eq!(
            text(&p.args[3]),
            output_content(&mut output),
            "row {}",
            p.name
        );
    }
    Ok(())
}

#[test]
fn testSetTitleWithoutHeaders() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_header_title(Some("Reproducer"))
        .set_rows(vec![
            row(&["Value", "123-456"]),
            row(&["Some other value", "789-0"]),
        ])
        .render()?;
    assert_eq!(
        "+-------- Reproducer --------+
| Value            | 123-456 |
| Some other value | 789-0   |
+------------------+---------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testColumnMaxWidths() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_rows(vec![row(&[
            "Divine Comedy",
            "A Tale of Two Cities",
            "The Lord of the Rings",
            "And Then There Were None",
        ])])
        .set_column_max_width(1, 5)
        .set_column_max_width(2, 10)
        .set_column_max_width(3, 15)
        .render()?;
    assert_eq!(
        "+---------------+-------+----------+----------------+
| Divine Comedy | A     | The Lord | And Then There |
|               | Tale  | of the   | Were None      |
|               | of    | Rings    |                |
|               | Two   |          |                |
|               | Citie |          |                |
|               | s     |          |                |
+---------------+-------+----------+----------------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthsHeaders() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_header_rows(vec![row(&[
            "Publication",
            "Very long header with a lot of information",
        ])])
        .set_rows(vec![row(&[
            "1954",
            "The Lord of the Rings, by J.R.R. Tolkien",
        ])])
        .set_column_max_width(1, 30)
        .render()?;
    assert_eq!(
        "+-------------+--------------------------------+
| Publication | Very long header with a lot of |
|             | information                    |
+-------------+--------------------------------+
| 1954        | The Lord of the Rings, by      |
|             | J.R.R. Tolkien                 |
+-------------+--------------------------------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthsWithTrailingBackslash() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_column_max_width(0, 5)
        .set_rows(vec![row(&["1234\\6"])])
        .render()?;
    assert_eq!(
        "+-------+\n| 1234\\ |\n| 6     |\n+-------+\n",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testBoxedStyleWithColspan() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_table_style(boxed())
        .set_headers(["ISBN", "Title", "Author"])
        .set_rows(vec![
            row(&["99921-58-10-7", "Divine Comedy", "Dante Alighieri"]),
            Row::separator(),
            Row::cells([colspan("This value spans 3 columns.", 3)]),
        ])
        .render()?;
    assert_eq!(
        "┌───────────────┬───────────────┬─────────────────┐
│ ISBN          │ Title         │ Author          │
├───────────────┼───────────────┼─────────────────┤
│ 99921-58-10-7 │ Divine Comedy │ Dante Alighieri │
├───────────────┴───────────────┴─────────────────┤
│ This value spans 3 columns.                     │
└─────────────────────────────────────────────────┘
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testRenderHorizontal() -> R {
    for p in provider("testRenderHorizontal") {
        let mut output = output_stream(false);
        {
            let mut table = Table::new(&mut output);
            set_headers(&mut table, &p.args[0]);
            table.set_rows(rows(&p.args[1])).set_horizontal(true);
            table.render()?;
        }
        assert_eq!(
            text(&p.args[2]),
            output_content(&mut output),
            "row {}",
            p.name
        );
    }
    Ok(())
}

#[test]
fn testWithColspanAndMaxWith() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_column_max_width(0, 15)
        .set_column_max_width(1, 15)
        .set_column_max_width(2, 15)
        .set_rows(vec![
            Row::cells([colspan("Lorem ipsum dolor sit amet, <fg=white;bg=green>consectetur</> adipiscing elit, <fg=white;bg=red>sed</> do <fg=white;bg=red>eiusmod</> tempor", 3)]),
            Row::separator(),
            Row::cells([colspan("Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor", 3)]),
            Row::separator(),
            Row::cells([colspan("Lorem ipsum <fg=white;bg=red>dolor</> sit amet, consectetur ", 2), Cell::from("hello world")]),
            Row::separator(),
            Row::cells([Cell::from("hello <fg=white;bg=green>world</>"), colspan("Lorem ipsum dolor sit amet, <fg=white;bg=green>consectetur</> adipiscing elit", 2)]),
            Row::separator(),
            Row::cells([Cell::from("hello "), colspan("world", 1), Cell::from("Lorem ipsum dolor sit amet, consectetur")]),
            Row::separator(),
            Row::cells([Cell::from("Symfony "), colspan("Test", 1), Cell::from("Lorem <fg=white;bg=green>ipsum</> dolor sit amet, consectetur")]),
        ])
        .render()?;
    assert_eq!(
        "+-----------------------------------------------------+
| Lorem ipsum dolor sit amet, consectetur adipiscing  |
| elit, sed do eiusmod tempor                         |
+-----------------------------------------------------+
| Lorem ipsum dolor sit amet, consectetur adipiscing  |
| elit, sed do eiusmod tempor                         |
+-----------------------------------+-----------------+
| Lorem ipsum dolor sit amet, conse | hello world     |
| ctetur                            |                 |
+-----------------+-----------------+-----------------+
| hello world     | Lorem ipsum dolor sit amet, conse |
|                 | ctetur adipiscing elit            |
+-----------------+-----------------+-----------------+
| hello           | world           | Lorem ipsum     |
|                 |                 | dolor sit amet, |
|                 |                 | consectetur     |
+-----------------+-----------------+-----------------+
| Symfony         | Test            | Lorem ipsum dol |
|                 |                 | or sit amet,    |
|                 |                 | consectetur     |
+-----------------+-----------------+-----------------+
",
        output_content(&mut output)
    );
    Ok(())
}

#[test]
fn testVerticalRender() -> R {
    for p in provider("testVerticalRender") {
        let style = p.args.get(3).map_or_else(|| "default".to_owned(), text);
        let header_title = p.args.get(4).map_or_default(text);
        let footer_title = p.args.get(5).map_or_default(text);
        let mut output = output_stream(false);
        {
            let mut table = Table::new(&mut output);
            set_headers(&mut table, &p.args[1]);
            table.set_rows(rows(&p.args[2])).set_vertical(true);
            table.set_style(&style)?;
            if !header_title.is_empty() {
                table.set_header_title(Some(&header_title));
            }
            if !footer_title.is_empty() {
                table.set_footer_title(Some(&footer_title));
            }
            table.render()?;
        }
        assert_eq!(
            text(&p.args[0]),
            output_content(&mut output),
            "row {}",
            p.name
        );
    }
    Ok(())
}

#[test]
fn testWithHyperlinkAndMaxWidth() -> R {
    let mut output = output_stream(true);
    Table::new(&mut output)
        .set_rows(vec![row(&["<href=Lorem>Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor</>"])])
        .set_column_max_width(0, 20)
        .render()?;
    assert_eq!(
        "+----------------------+
| \x1b]8;;Lorem\x1b\\Lorem ipsum dolor\x1b]8;;\x1b\\    |
| \x1b]8;;Lorem\x1b\\sit amet,\x1b]8;;\x1b\\            |
| \x1b]8;;Lorem\x1b\\consectetur\x1b]8;;\x1b\\          |
| \x1b]8;;Lorem\x1b\\adipiscing elit, sed\x1b]8;;\x1b\\ |
| \x1b]8;;Lorem\x1b\\do eiusmod tempor\x1b]8;;\x1b\\    |
+----------------------+
",
        output_content(&mut output)
    );
    Ok(())
}

fn hello_world(horizontal: bool) -> Result<String, ConsoleError> {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_table_style(boxed())
        .set_header_title(Some("Title"))
        .set_headers(["Hello", "World"])
        .set_rows(vec![Row::cells([1, 2]), Row::cells([3, 4])])
        .set_horizontal(horizontal)
        .render()?;
    Ok(output_content(&mut output))
}

#[test]
fn testGithubIssue52101HorizontalTrue() -> R {
    assert_eq!(
        "┌──── Title ┬───┐\n│ Hello │ 1 │ 3 │\n│ World │ 2 │ 4 │\n└───────┴───┴───┘\n",
        hello_world(true)?
    );
    Ok(())
}

#[test]
fn testGithubIssue52101HorizontalFalse() -> R {
    assert_eq!(
        "┌──── Title ────┐\n│ Hello │ World │\n├───────┼───────┤\n│ 1     │ 2     │\n│ 3     │ 4     │\n└───────┴───────┘\n",
        hello_world(false)?
    );
    Ok(())
}

#[test]
fn testGithubIssue60038WidthOfCellWithEmoji() -> R {
    let mut output = output_stream(false);
    Table::new(&mut output)
        .set_header_title(Some("Test Title"))
        .set_headers(["Title", "Author"])
        .set_rows(vec![
            row(&["🎭 💫 ☯ Divine Comedy", "Dante Alighieri"]),
            // the snowflake in text style (e2 9d 84 ef b8 8e) has a variant selector
            row(&["❄︎❄︎❄︎ snowflake in text style ❄︎❄︎❄︎", ""]),
            row(&[
                "And a very long line to show difference in previous lines",
                "",
            ]),
        ])
        .render()?;
    assert_eq!(
        "+-------------------------------- Test Title ---------------+-----------------+
| Title                                                     | Author          |
+-----------------------------------------------------------+-----------------+
| 🎭 💫 ☯ Divine Comedy                                     | Dante Alighieri |
| ❄︎❄︎❄︎ snowflake in text style ❄︎❄︎❄︎                           |                 |
| And a very long line to show difference in previous lines |                 |
+-----------------------------------------------------------+-----------------+
",
        output_content(&mut output)
    );
    Ok(())
}

// TableStyleTest

#[test]
fn testSetPadTypeWithInvalidType() {
    let error = TableStyle::new()
        .set_pad_type(31)
        .map(|_| ())
        .expect_err("InvalidArgumentException");
    assert!(error.is_invalid_argument());
    assert_eq!(
        "Invalid padding type. Expected one of (STR_PAD_LEFT, STR_PAD_RIGHT, STR_PAD_BOTH).",
        error.message()
    );
}

// TableCellStyleTest

#[test]
fn testCreateTableCellStyle() -> R {
    let table_cell_style = TableCellStyle::new(&[("fg", Some("red"))])?;
    assert_eq!(
        Some("red"),
        table_cell_style
            .get_options()
            .iter()
            .find(|(k, _)| *k == "fg")
            .and_then(|(_, v)| *v)
    );
    let error = TableCellStyle::new(&[("wrong_key", None)]).expect_err("InvalidArgumentException");
    assert!(matches!(error, ConsoleError::InvalidArgument(_)));
    Ok(())
}

/// `new ConsoleSectionOutput($stream->getStream(), $sections,
/// $stream->getVerbosity(), $stream->isDecorated(), new OutputFormatter())`
/// on a `php://memory` stream, and that stream.
fn section_output(decorated: bool) -> (ConsoleSectionOutput, MemoryStream) {
    let memory = MemoryStream::default();
    let stream: SharedStream = Arc::new(Mutex::new(memory.clone()));
    let output = ConsoleSectionOutput::new(
        stream,
        &Sections::default(),
        VERBOSITY_NORMAL,
        decorated,
        OutputFormatter::new(false, vec![]),
    );
    (output, memory)
}

fn memory_content(memory: &MemoryStream) -> String {
    String::from_utf8_lossy(&memory.contents()).into_owned()
}

fn divine_comedy_table(output: &mut ConsoleSectionOutput) -> Table<'_> {
    let mut table = Table::new(output);
    table
        .set_headers(["ISBN", "Title", "Author", "Price"])
        .set_rows(vec![row(&[
            "99921-58-10-7",
            "Divine Comedy",
            "Dante Alighieri",
            "9.95",
        ])]);
    table
}

fn tale_of_two_cities() -> Row {
    row(&[
        "9971-5-0210-0",
        "A Tale of Two Cities",
        "Charles Dickens",
        "139.25",
    ])
}

#[test]
fn testSectionOutput() {
    let (mut output, memory) = section_output(true);
    let mut table = divine_comedy_table(&mut output);

    table.render().expect("render");

    table.append_row(tale_of_two_cities()).expect("append_row");

    let expected = concat!(
        "+---------------+---------------+-----------------+-------+\n",
        "|\x1b[32m ISBN          \x1b[39m|\x1b[32m Title         \x1b[39m|\x1b[32m Author          \x1b[39m|\x1b[32m Price \x1b[39m|\n",
        "+---------------+---------------+-----------------+-------+\n",
        "| 99921-58-10-7 | Divine Comedy | Dante Alighieri | 9.95  |\n",
        "+---------------+---------------+-----------------+-------+\n",
        "\x1b[5A\x1b[0J+---------------+----------------------+-----------------+--------+\n",
        "|\x1b[32m ISBN          \x1b[39m|\x1b[32m Title                \x1b[39m|\x1b[32m Author          \x1b[39m|\x1b[32m Price  \x1b[39m|\n",
        "+---------------+----------------------+-----------------+--------+\n",
        "| 99921-58-10-7 | Divine Comedy        | Dante Alighieri | 9.95   |\n",
        "| 9971-5-0210-0 | A Tale of Two Cities | Charles Dickens | 139.25 |\n",
        "+---------------+----------------------+-----------------+--------+\n",
    );

    assert_eq!(expected, memory_content(&memory));
}

#[test]
fn testSectionOutputDoesntClearIfTableIsntRendered() {
    let (mut output, memory) = section_output(true);
    let mut table = divine_comedy_table(&mut output);

    table.append_row(tale_of_two_cities()).expect("append_row");

    let expected = concat!(
        "+---------------+----------------------+-----------------+--------+\n",
        "|\x1b[32m ISBN          \x1b[39m|\x1b[32m Title                \x1b[39m|\x1b[32m Author          \x1b[39m|\x1b[32m Price  \x1b[39m|\n",
        "+---------------+----------------------+-----------------+--------+\n",
        "| 99921-58-10-7 | Divine Comedy        | Dante Alighieri | 9.95   |\n",
        "| 9971-5-0210-0 | A Tale of Two Cities | Charles Dickens | 139.25 |\n",
        "+---------------+----------------------+-----------------+--------+\n",
    );

    assert_eq!(expected, memory_content(&memory));
}

#[test]
fn testSectionOutputWithoutDecoration() {
    let (mut output, memory) = section_output(false);
    let mut table = divine_comedy_table(&mut output);

    table.render().expect("render");

    table.append_row(tale_of_two_cities()).expect("append_row");

    let expected = concat!(
        "+---------------+---------------+-----------------+-------+\n",
        "| ISBN          | Title         | Author          | Price |\n",
        "+---------------+---------------+-----------------+-------+\n",
        "| 99921-58-10-7 | Divine Comedy | Dante Alighieri | 9.95  |\n",
        "+---------------+---------------+-----------------+-------+\n",
        "+---------------+----------------------+-----------------+--------+\n",
        "| ISBN          | Title                | Author          | Price  |\n",
        "+---------------+----------------------+-----------------+--------+\n",
        "| 99921-58-10-7 | Divine Comedy        | Dante Alighieri | 9.95   |\n",
        "| 9971-5-0210-0 | A Tale of Two Cities | Charles Dickens | 139.25 |\n",
        "+---------------+----------------------+-----------------+--------+\n",
    );

    assert_eq!(expected, memory_content(&memory));
}

#[test]
fn testSectionOutputHandlesZeroRowsAfterRender() {
    let (mut output, memory) = section_output(true);
    output.writeln("My Table").expect("writeln");
    let mut table = Table::new(&mut output);
    table
        .set_headers(["ISBN", "Title", "Author", "Price"])
        .set_rows(vec![]);

    table.render().expect("render");

    table.append_row(tale_of_two_cities()).expect("append_row");

    let expected = concat!(
        "My Table\n",
        "+------+-------+--------+-------+\n",
        "|\x1b[32m ISBN \x1b[39m|\x1b[32m Title \x1b[39m|\x1b[32m Author \x1b[39m|\x1b[32m Price \x1b[39m|\n",
        "+------+-------+--------+-------+\n",
        "\x1b[3A\x1b[0J+---------------+----------------------+-----------------+--------+\n",
        "|\x1b[32m ISBN          \x1b[39m|\x1b[32m Title                \x1b[39m|\x1b[32m Author          \x1b[39m|\x1b[32m Price  \x1b[39m|\n",
        "+---------------+----------------------+-----------------+--------+\n",
        "| 9971-5-0210-0 | A Tale of Two Cities | Charles Dickens | 139.25 |\n",
        "+---------------+----------------------+-----------------+--------+\n",
    );

    assert_eq!(expected, memory_content(&memory));
}

// 8.1.10 to 8.1.15

#[test]
fn testRenderWithZeroPadding() -> R {
    let content = render(false, |table| {
        let mut style = TableStyle::new();
        style
            .set_cell_row_content_format("%s")
            .set_padding_char("0")?
            .set_pad_type(PadType::Left.value())?;
        table
            .set_table_style(style)
            .set_rows(vec![row(&["7"]), row(&["123"])]);
        Ok(())
    })?;

    assert_eq!("+---+\n|007|\n|123|\n+---+\n", content);
    Ok(())
}

#[test]
fn testStyleWithoutPaddingAfterACellEndingWithABackslash() -> R {
    let content = render(false, |table| {
        let mut style = TableStyle::new();
        style
            .set_horizontal_border_chars("", None)
            .set_vertical_border_chars("", None)
            .set_default_crossing_char("")
            .set_cell_row_content_format("%s")
            .set_pad_type(PadType::Left.value())?;
        table
            .set_headers(["C:\\", "D:\\"])
            .set_rows(vec![row(&["abcd", "ef"])])
            .set_table_style(style);
        Ok(())
    })?;

    assert_eq!(" C:\\D:\\\nabcd ef\n", content);
    Ok(())
}

#[test]
fn testRenderHeaderCellWithRowspanWithNonListKeys() -> R {
    let content = render(false, |table| {
        table
            .set_header_rows(vec![Row::Cells(Arr::keyed(vec![
                (1, "ISBN".into()),
                (2, rowspan("Title\n(original)", 2)),
                (3, "Author".into()),
            ]))])
            .set_rows(vec![row(&[
                "9971-5-0210-0",
                "Divine Comedy",
                "Dante Alighieri",
            ])]);
        Ok(())
    })?;

    assert_eq!(
        "+---------------+---------------+-----------------+\n| ISBN          | Title         | Author          |\n+---------------+---------------+-----------------+\n|               | (original)    |                 |\n+---------------+---------------+-----------------+\n| 9971-5-0210-0 | Divine Comedy | Dante Alighieri |\n+---------------+---------------+-----------------+\n",
        content
    );
    Ok(())
}

#[test]
fn testRenderHeaderCellWithColspanWithNamedKeys() -> R {
    let content = render(false, |table| {
        // a row holds no string keys: they are positions, as array_values() makes them
        table
            .set_header_rows(vec![
                Row::cells([colspan("Book", 2)]),
                row(&["ISBN", "Title"]),
            ])
            .set_rows(vec![row(&["9971-5-0210-0", "Divine Comedy"])]);
        Ok(())
    })?;

    assert_eq!(
        "+-------------------------------+\n| Book                          |\n+---------------+---------------+\n| ISBN          | Title         |\n+---------------+---------------+\n| 9971-5-0210-0 | Divine Comedy |\n+---------------+---------------+\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnStyleWithAnotherCellRowContentFormat() -> R {
    let content = render(false, |table| {
        table
            .set_headers(["Name", "Value"])
            .set_rows(vec![row(&["a", "c"])]);
        let mut style = TableStyle::new();
        style.set_cell_row_content_format("  %s  ");
        table.set_column_table_style(1, style);
        Ok(())
    })?;

    assert_eq!(
        "+------+---------+\n| Name |  Value  |\n+------+---------+\n| a    |  c      |\n+------+---------+\n",
        content
    );
    Ok(())
}

#[test]
fn testStyledCellKeepsItsAlignmentAcrossLines() -> R {
    let content = render(false, |table| {
        let style = TableCellStyle::new(&[("align", Some("right"))])?;
        table
            .set_headers(["Name", "Amount"])
            .set_column_max_width(1, 6)
            .add_row(Row::cells([Cell::from("A"), styled("42\n7", &style)]))
            .add_row(Row::cells([Cell::from("B"), styled("12 34 56", &style)]));
        Ok(())
    })?;

    assert_eq!(
        "+------+--------+\n| Name | Amount |\n+------+--------+\n| A    |     42 |\n|      |      7 |\n| B    |  12 34 |\n|      |     56 |\n+------+--------+\n",
        content
    );
    Ok(())
}

#[test]
fn testRenderWithNamedRows() -> R {
    let content = render(false, |table| {
        table
            .set_headers(["City", "Store"])
            .set_named_row("first", row(&["London", "A"]))
            .set_named_row("second", row(&["Paris", "B"]))
            .set_named_row("first", row(&["Oslo", "A\nC"]));
        Ok(())
    })?;

    assert_eq!(
        "+-------+-------+\n| City  | Store |\n+-------+-------+\n| Oslo  | A     |\n|       | C     |\n| Paris | B     |\n+-------+-------+\n",
        content
    );
    Ok(())
}

#[test]
fn testSetRowWithStringKeys() -> R {
    let content = render(false, |table| {
        // a row holds no string keys: they are positions, as array_values() makes them
        table
            .set_headers(["ISBN", "Title"])
            .set_row(0, row(&["9971-5-0210-0", "Divine Comedy"]));
        Ok(())
    })?;

    assert_eq!(
        "+---------------+---------------+\n| ISBN          | Title         |\n+---------------+---------------+\n| 9971-5-0210-0 | Divine Comedy |\n+---------------+---------------+\n",
        content
    );
    Ok(())
}

#[test]
fn testAppendRowOnlyRewritesTheLinesThatChanged() -> R {
    let (mut output, memory) = section_output(true);

    let mut table = Table::new(&mut output);
    table.set_headers(["ISBN", "Title"]);

    table.append_row(row(&["1", "aa"]))?;
    table.append_row(row(&["2", "bb"]))?;

    assert_eq!(
        "+------+-------+\n|\u{1b}[32m ISBN \u{1b}[39m|\u{1b}[32m Title \u{1b}[39m|\n+------+-------+\n| 1    | aa    |\n+------+-------+\n\u{1b}[1A\u{1b}[0J| 2    | bb    |\n+------+-------+\n",
        memory_content(&memory)
    );
    Ok(())
}

#[test]
fn testAppendRowRewritesTheTableWhenAColumnGetsWider() -> R {
    let (mut output, memory) = section_output(true);

    let mut table = Table::new(&mut output);
    table.set_headers(["ISBN", "Title"]);

    table.append_row(row(&["1", "aa"]))?;
    table.append_row(row(&["2", "bbbbbb"]))?;

    assert_eq!(
        "+------+-------+\n|\u{1b}[32m ISBN \u{1b}[39m|\u{1b}[32m Title \u{1b}[39m|\n+------+-------+\n| 1    | aa    |\n+------+-------+\n\u{1b}[5A\u{1b}[0J+------+--------+\n|\u{1b}[32m ISBN \u{1b}[39m|\u{1b}[32m Title  \u{1b}[39m|\n+------+--------+\n| 1    | aa     |\n| 2    | bbbbbb |\n+------+--------+\n",
        memory_content(&memory)
    );
    Ok(())
}

#[test]
fn testAppendRowAfterRenderOnlyRewritesTheLinesThatChanged() -> R {
    let (mut output, memory) = section_output(true);

    let mut table = Table::new(&mut output);
    table
        .set_headers(["ISBN", "Title"])
        .set_rows(vec![row(&["0", "zz"])]);

    table.render()?;
    table.append_row(row(&["1", "aa"]))?;
    table.append_row(row(&["2", "bb"]))?;

    assert_eq!(
        "+------+-------+\n|\u{1b}[32m ISBN \u{1b}[39m|\u{1b}[32m Title \u{1b}[39m|\n+------+-------+\n| 0    | zz    |\n+------+-------+\n\u{1b}[1A\u{1b}[0J| 1    | aa    |\n+------+-------+\n\u{1b}[1A\u{1b}[0J| 2    | bb    |\n+------+-------+\n",
        memory_content(&memory)
    );
    Ok(())
}

#[test]
fn testAppendRowAfterRenderingAgainUpdatesTheLastRendering() -> R {
    let (mut output, memory) = section_output(true);

    let mut table = Table::new(&mut output);
    table.set_headers(["ID"]);

    table.append_row(row(&["1"]))?;
    table.render()?;
    table.append_row(row(&["2"]))?;

    assert_eq!(
        "+----+\n|\u{1b}[32m ID \u{1b}[39m|\n+----+\n| 1  |\n+----+\n+----+\n|\u{1b}[32m ID \u{1b}[39m|\n+----+\n| 1  |\n+----+\n\u{1b}[1A\u{1b}[0J| 2  |\n+----+\n",
        memory_content(&memory)
    );
    Ok(())
}

#[test]
fn testAppendRowKeepsWhatIsAboveTheTable() -> R {
    let (mut output, _) = section_output(true);
    output.writeln("My Table")?;
    let mut table = Table::new(&mut output);
    table.set_headers(["ID"]);

    table.append_row(row(&["1"]))?;
    table.append_row(row(&["2"]))?;

    assert_eq!(
        "My Table\n+----+\n|\u{1b}[32m ID \u{1b}[39m|\n+----+\n| 1  |\n| 2  |\n+----+\n",
        output.get_content()
    );
    Ok(())
}

#[test]
fn testAppendRowKeepsTheSectionContentInSync() -> R {
    let (mut output, _) = section_output(true);
    output.set_max_height(3);
    let mut table = Table::new(&mut output);
    table.set_headers(["ID"]);

    for id in ["1", "2", "3", "4", "5"] {
        table.append_row(row(&[id]))?;
    }

    assert_eq!(
        "+----+\n|\u{1b}[32m ID \u{1b}[39m|\n+----+\n| 1  |\n| 2  |\n| 3  |\n| 4  |\n| 5  |\n+----+\n",
        output.get_content()
    );
    Ok(())
}

#[test]
fn testAppendRowAfterTheSectionWasClearedRendersTheWholeTable() -> R {
    let (mut output, memory) = section_output(true);
    let mut handle = output.handle();
    let mut table = Table::new(&mut output);
    table.set_headers(["ID"]);

    table.append_row(row(&["1"]))?;
    handle.clear(None);
    table.append_row(row(&["2"]))?;

    assert_eq!(
        "+----+\n|\u{1b}[32m ID \u{1b}[39m|\n+----+\n| 1  |\n+----+\n\u{1b}[5A\u{1b}[0J+----+\n|\u{1b}[32m ID \u{1b}[39m|\n+----+\n| 1  |\n| 2  |\n+----+\n",
        memory_content(&memory)
    );
    Ok(())
}

#[test]
fn testAppendRowAfterRenderWithARowspan() -> R {
    let (mut output, _) = section_output(true);

    let mut table = Table::new(&mut output);
    table.set_rows(vec![Row::cells([rowspan("a", 2), "b".into()]), row(&["c"])]);

    table.render()?;
    table.append_row(row(&["d", "e"]))?;

    assert_eq!(
        "+---+---+\n| a | b |\n|   | c |\n| d | e |\n+---+---+\n",
        output.get_content()
    );
    Ok(())
}

#[test]
fn testAppendRowAfterRenderKeepsWhatIsAboveAVerticalTable() -> R {
    let (mut output, _) = section_output(true);
    output.writeln("My Table")?;
    let mut table = Table::new(&mut output);
    table
        .set_vertical(true)
        .set_headers(["ID", "Name"])
        .set_rows(vec![row(&["1", "one"])]);

    table.render()?;
    table.append_row(row(&["2", "two"]))?;

    assert_eq!(
        "My Table\n+-----------+\n| \u{1b}[33m  ID\u{1b}[39m: 1   |\n| \u{1b}[33mName\u{1b}[39m: one |\n|-----------|\n| \u{1b}[33m  ID\u{1b}[39m: 2   |\n| \u{1b}[33mName\u{1b}[39m: two |\n+-----------+\n",
        output.get_content()
    );
    Ok(())
}

#[test]
fn testAppendRowAfterRenderKeepsWhatIsAboveTheTableWhenRowsWereAddedInBetween() -> R {
    let (mut output, _) = section_output(true);
    output.writeln("My Table")?;
    let mut table = Table::new(&mut output);
    table.set_headers(["ID"]).set_rows(vec![row(&["1"])]);

    table.render()?;
    table.add_row(row(&["2"]));
    table.append_row(row(&["3"]))?;

    assert_eq!(
        "My Table\n+----+\n|\u{1b}[32m ID \u{1b}[39m|\n+----+\n| 1  |\n| 2  |\n| 3  |\n+----+\n",
        output.get_content()
    );
    Ok(())
}

#[test]
fn testEscapedCharacters() -> R {
    let content = render(false, |table| {
        table.set_rows(vec![
            row(&[&OutputFormatter::escape("a->b")]),
            row(&["abcd"]),
        ]);
        Ok(())
    })?;

    assert_eq!("+------+\n| a->b |\n| abcd |\n+------+\n", content);
    Ok(())
}

#[test]
fn testColumnMaxWidthsWithWindowsLineEndings() -> R {
    let content = render(false, |table| {
        table.set_column_max_width(0, 5).set_rows(vec![
            row(&["Lorem ipsum\r\ndolor sit amet", "x"]),
            row(&["foo\r\nbar\nbaz", "y"]),
            row(&["<info>ab</info>cde\r\nfgh", "z"]),
            row(&["abcde \r\n", "w"]),
        ]);
        Ok(())
    })?;

    assert_eq!(
        "+-------+---+\n| Lorem | x |\n| ipsum |   |\n| dolor |   |\n| sit   |   |\n| amet  |   |\n| foo   | y |\n| bar   |   |\n| baz   |   |\n| abcde | z |\n| fgh   |   |\n| abcde | w |\n|       |   |\n+-------+---+\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthsWithWideCharacters() -> R {
    let content = render(false, |table| {
        table.set_column_max_width(0, 4).set_rows(vec![
            row(&["字字字字字", "x"]),
            row(&["ab 字字 c", "y"]),
            row(&["a字\\<字", "z"]),
        ]);
        Ok(())
    })?;

    assert_eq!(
        "+------+---+\n| 字字 | x |\n| 字字 |   |\n| 字   |   |\n| ab   | y |\n| 字字 |   |\n| c    |   |\n| a字< | z |\n| 字   |   |\n+------+---+\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthsWithControlCharacters() -> R {
    let content = render(false, |table| {
        table.set_column_max_width(0, 5).set_rows(vec![
            row(&["abcdefg\n\u{1b}[32m\t\u{1b}[39m", "x"]),
            row(&["12\\\n34567\n1\\\\", "y"]),
        ]);
        Ok(())
    })?;

    assert_eq!(
        "+-------+---+\n| abcde | x |\n| fg    |   |\n| \u{1b}[32m\t\u{1b}[39m     |   |\n| 12\\   | y |\n| 34567 |   |\n| 1\\\\   |   |\n+-------+---+\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthsWithTrailingWhitespace() -> R {
    let content = render(false, |table| {
        table
            .set_column_max_width(0, 6)
            .set_rows(vec![row(&["abcdef ", "x"])]);
        Ok(())
    })?;

    assert_eq!("+--------+---+\n| abcdef | x |\n+--------+---+\n", content);
    Ok(())
}

#[test]
fn testColumnMaxWidthsWithStyledLineFollowedByWhitespace() -> R {
    let content = render(false, |table| {
        table
            .set_column_max_width(0, 6)
            .set_rows(vec![row(&["<info>abcdef</info> ", "x"])]);
        Ok(())
    })?;

    assert_eq!(
        "+--------+---+\n| abcdef | x |\n|        |   |\n+--------+---+\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthsWithMarkdownStyle() -> R {
    let content = render(false, |table| {
        let right = TableCellStyle::new(&[("align", Some("right"))])?;
        table
            .set_style("markdown")?
            .set_headers(["Name", "Value"])
            .set_column_max_width(1, 5)
            .set_rows(vec![
                row(&["pipe", "abcd|efgh"]),
                row(&["newline", "abc\ndefgh"]),
                Row::cells(["styled".into(), styled("ab cdefg", &right)]),
            ]);
        Ok(())
    })?;

    assert_eq!(
        "| Name    | Value          |\n|---------|----------------|\n| pipe    | abcd\\|<br>efgh |\n| newline | abc<br>defgh   |\n| styled  |    ab<br>cdefg |\n",
        content
    );
    Ok(())
}

#[test]
fn testRenderHorizontalWithMarkdownStyle() -> R {
    let content = render(false, |table| {
        table
            .set_style("markdown")?
            .set_headers(["foo", "bar", "baz"])
            .set_rows(vec![row(&["one", "two", "tree"]), row(&["1", "2", "3"])])
            .set_horizontal(true);
        Ok(())
    })?;

    assert_eq!(
        "|     |      |   |\n|-----|------|---|\n| foo | one  | 1 |\n| bar | two  | 2 |\n| baz | tree | 3 |\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthOfCellAfterColspan() -> R {
    let content = render(false, |table| {
        table
            .set_headers(["ISBN", "Title", "Author"])
            .set_rows(vec![Row::cells([
                colspan("Divine Comedy", 2),
                "Dante Alighieri".into(),
            ])])
            .set_column_max_width(2, 9);
        Ok(())
    })?;

    assert_eq!(
        "+---------+--------+-----------+\n| ISBN    | Title  | Author    |\n+---------+--------+-----------+\n| Divine Comedy    | Dante     |\n|                  | Alighieri |\n+------------------+-----------+\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthOfCellWithColspanAfterColspan() -> R {
    let content = render(false, |table| {
        table
            .set_headers(["ISBN", "Title", "Author", "Year"])
            .set_rows(vec![Row::cells([
                colspan("Divine Comedy", 2),
                colspan("Dante Alighieri, 1265-1321", 2),
            ])])
            .set_column_max_width(2, 8);
        Ok(())
    })?;

    assert_eq!(
        "+---------+--------+----------+----------+\n| ISBN    | Title  | Author   | Year     |\n+---------+--------+----------+----------+\n| Divine Comedy    | Dante Alighieri,    |\n|                  | 1265-1321           |\n+------------------+---------------------+\n",
        content
    );
    Ok(())
}

#[test]
fn testWithHyperlinkAndEscapedLessThanAndMaxWidth() -> R {
    let content = render(true, |table| {
        table
            .set_rows(vec![row(&["<href=Lorem>abcd\\<x</>"])])
            .set_column_max_width(0, 4);
        Ok(())
    })?;

    assert_eq!(
        "+------+\n| \u{1b}]8;;Lorem\u{1b}\\abcd\u{1b}]8;;\u{1b}\\ |\n| \u{1b}]8;;Lorem\u{1b}\\<x\u{1b}]8;;\u{1b}\\   |\n+------+\n",
        content
    );
    Ok(())
}

#[test]
fn testColumnMaxWidthPreservesAnsiSequences() -> R {
    let result = render(true, |table| {
        table
            .set_column_max_width(0, 5)
            .set_rows(vec![row(&["\u{1b}[0;38;5;208mhello world\u{1b}[m"])]);
        Ok(())
    })?;

    assert!(result.contains("\u{1b}[0;38;5;208m"), "{result}");
    assert_eq!(
        "+-------+\n| hello |\n| world |\n+-------+\n",
        Helper::remove_decoration(&mut OutputFormatter::new(true, vec![]), &result)?
    );
    Ok(())
}

#[test]
fn testCellStyles() -> R {
    for p in provider("testCellStyles") {
        let mut output = output_stream(matches!(p.args[3], Value::Bool(true)));
        let mut table = Table::new(&mut output);
        set_headers(&mut table, &p.args[1]);
        table.set_rows(rows(&p.args[2]));
        match p.args.get(4).map(text).as_deref() {
            Some("vertical") => {
                table.set_vertical(true);
            }
            Some("horizontal") => {
                table.set_horizontal(true);
            }
            _ => {}
        }
        if let Some(Value::Int(max_width)) = p.args.get(5)
            && *max_width != 0
        {
            table.set_column_max_width(0, *max_width);
        }

        table.render()?;

        assert_eq!(
            text(&p.args[0]),
            output_content(&mut output),
            "row {}",
            p.name
        );
    }
    Ok(())
}

#[test]
fn testClosingTagDoesNotCloseStyleOfAnotherCell() -> R {
    let red = TableCellStyle::new(&[("fg", Some("red"))])?;
    let error = render(false, |table| {
        // the style of the second cell is open around its content
        table.set_rows(vec![Row::cells([
            "<comment>a".into(),
            styled("</comment>b", &red),
        ])]);
        Ok(())
    })
    .expect_err("InvalidArgumentException");

    assert!(error.is_invalid_argument());
    assert_eq!("Incorrectly nested style tag found.", error.message());
    Ok(())
}

#[test]
fn testDefaultColorsOpenedInStyledCellSpanningRows() -> R {
    let blue = TableCellStyle::new(&[("bg", Some("blue"))])?;
    render(false, |table| {
        let cell = TableCell::with_options(
            "<fg=default;bg=default>a\nb",
            &[
                ("rowspan", CellOption::Int(2)),
                ("style", CellOption::Style(blue)),
            ],
        )?;
        table.set_rows(vec![
            Row::cells([Cell::Table(cell), "x".into()]),
            row(&["y"]),
        ]);
        Ok(())
    })?;
    Ok(())
}

#[test]
fn testStyleOpenedAfterLongRunsOfEscapedTagDelimitersIsClosed() -> R {
    let content = render(true, |table| {
        let long = OutputFormatter::escape(&"array<int> ".repeat(10_000));
        table.set_rows(vec![row(&[&format!("{long}<info>foo"), "bar"])]);
        Ok(())
    })?;

    assert!(content.contains("\u{1b}[32mfoo\u{1b}[39m | bar |\n"));
    Ok(())
}

// TableStyleTest

#[test]
fn testSetEmptyPaddingChar() {
    let mut style = TableStyle::new();
    let error = style
        .set_padding_char("")
        .map(|_| ())
        .expect_err("LogicException");
    assert_eq!("The padding char must not be empty.", error.message());
}

#[test]
fn testSetZeroPaddingChar() -> R {
    let mut style = TableStyle::new();
    assert_eq!("0", style.set_padding_char("0")?.get_padding_char());
    Ok(())
}

#[test]
fn testMixedLineEndingsInTableCell() -> R {
    let cell = || {
        Cell::Table(
            TableCell::with_options("a\nb\r\nc", &[("rowspan", CellOption::Int(3))]).expect("cell"),
        )
    };
    let horizontal = render(false, |table| {
        table.set_rows(vec![
            Row::cells([cell(), Cell::from("x")]),
            row(&["y"]),
            row(&["z"]),
        ]);
        Ok(())
    })?;
    assert_eq!(
        "+---+---+\n| a | x |\n| b | y |\n| c | z |\n+---+---+\n",
        horizontal
    );

    let vertical = render(false, |table| {
        table
            .set_vertical(true)
            .set_headers(["Name"])
            .set_rows(vec![Row::cells([cell()])]);
        Ok(())
    })?;
    assert_eq!(
        "+---------+\n| Name: a |\n|       b |\n|       c |\n+---------+\n",
        vertical
    );
    Ok(())
}

#[rstest]
#[case::decomposed_accents(
    "re\u{301}sume\u{301}.pdf",
    "rowspan",
    2,
    &["a"],
    &["b"],
    "+------------+---+\n| re\u{301}sume\u{301}.pdf | a |\n|            | b |\n+------------+---+\n"
)]
#[case::wide_characters_in_a_cell_that_spans_columns(
    "日本語日本語日本語",
    "colspan",
    3,
    &[],
    &["a", "b", "c"],
    "+--------------------------+\n| 日本語日本語日本語       |\n| a      | b      | c      |\n+--------+--------+--------+\n"
)]
fn testWidthOfTableCellWithGraphemes(
    #[case] text: &str,
    #[case] option: &str,
    #[case] span: i64,
    #[case] first_row: &[&str],
    #[case] second_row: &[&str],
    #[case] expected: &str,
) -> R {
    let content = render(false, |table| {
        let cell = TableCell::with_options(text, &[(option, CellOption::Int(span))])?;
        let mut first = vec![Cell::Table(cell)];
        first.extend(first_row.iter().map(|text| Cell::from(*text)));
        table.set_rows(vec![Row::cells(first), row(second_row)]);
        Ok(())
    })?;
    assert_eq!(expected, content);
    Ok(())
}

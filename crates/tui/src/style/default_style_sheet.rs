//! `Symfony\Component\Tui\Style\DefaultStyleSheet`: the styles of the
//! bundled widgets, under the application's style sheets.
//!
//! Upstream: symfony/tui Style/DefaultStyleSheet.php

use super::{CursorShape, Direction, Style, StyleSheet};

const CANCELLABLE_LOADER_WIDGET: &str = "Symfony\\Component\\Tui\\Widget\\CancellableLoaderWidget";
const LOADER_WIDGET: &str = "Symfony\\Component\\Tui\\Widget\\LoaderWidget";
const INPUT_WIDGET: &str = "Symfony\\Component\\Tui\\Widget\\InputWidget";
const EDITOR_WIDGET: &str = "Symfony\\Component\\Tui\\Widget\\EditorWidget";
const SELECT_LIST_WIDGET: &str = "Symfony\\Component\\Tui\\Widget\\SelectListWidget";
const SETTINGS_LIST_WIDGET: &str = "Symfony\\Component\\Tui\\Widget\\SettingsListWidget";
const MARKDOWN_WIDGET: &str = "Symfony\\Component\\Tui\\Widget\\MarkdownWidget";

/// `DefaultStyleSheet`.
#[derive(Debug, Clone, Copy)]
pub struct DefaultStyleSheet;

impl DefaultStyleSheet {
    /// `DefaultStyleSheet::create()`.
    #[must_use]
    pub fn create() -> StyleSheet {
        let bold = || Style::new().with_bold(true);

        StyleSheet::new(vec![
            // Heading classes (used by <h1>–<h6> tag aliases)
            (".h1".to_owned(), colored(bold(), "cyan")),
            (".h2".to_owned(), colored(bold(), "blue")),
            (".h3".to_owned(), bold()),
            (".h4".to_owned(), bold().with_dim(true)),
            (".h5".to_owned(), Style::new().with_dim(true)),
            (
                ".h6".to_owned(),
                Style::new().with_dim(true).with_italic(true),
            ),
            (".hr".to_owned(), color("gray")),
            (".p".to_owned(), Style::new()),
            // Layout aliases (used by <columns>/<column> tag aliases)
            (
                ".columns".to_owned(),
                Style::new()
                    .with_direction(Direction::Horizontal)
                    .with_gap(2),
            ),
            (".column".to_owned(), Style::new()),
            // CancellableLoaderWidget
            (format!("{CANCELLABLE_LOADER_WIDGET}:focus"), bold()),
            // LoaderWidget
            (format!("{LOADER_WIDGET}::spinner"), color("cyan")),
            (format!("{LOADER_WIDGET}::message"), color("gray")),
            // InputWidget
            (
                format!("{INPUT_WIDGET}::cursor"),
                Style::new().with_cursor_shape(CursorShape::Block),
            ),
            // EditorWidget
            (
                format!("{EDITOR_WIDGET}::cursor"),
                Style::new().with_cursor_shape(CursorShape::Block),
            ),
            (format!("{EDITOR_WIDGET}::frame"), color("gray")),
            // SelectListWidget
            (format!("{SELECT_LIST_WIDGET}::selected"), bold()),
            (format!("{SELECT_LIST_WIDGET}::selected:focus"), bold()),
            (format!("{SELECT_LIST_WIDGET}::description"), color("gray")),
            (format!("{SELECT_LIST_WIDGET}::scroll-info"), color("gray")),
            (format!("{SELECT_LIST_WIDGET}::no-match"), color("yellow")),
            // SettingsListWidget
            (format!("{SETTINGS_LIST_WIDGET}::label-selected"), bold()),
            (
                format!("{SETTINGS_LIST_WIDGET}::label-selected:focus"),
                bold(),
            ),
            (format!("{SETTINGS_LIST_WIDGET}::value"), color("gray")),
            (
                format!("{SETTINGS_LIST_WIDGET}::value-selected"),
                color("cyan"),
            ),
            (
                format!("{SETTINGS_LIST_WIDGET}::value-selected:focus"),
                color("cyan"),
            ),
            (
                format!("{SETTINGS_LIST_WIDGET}::description"),
                color("gray"),
            ),
            (format!("{SETTINGS_LIST_WIDGET}::hint"), color("gray")),
            // MarkdownWidget
            (
                format!("{MARKDOWN_WIDGET}::heading"),
                colored(bold(), "cyan"),
            ),
            (
                format!("{MARKDOWN_WIDGET}::link"),
                colored(Style::new().with_underline(true), "blue"),
            ),
            (format!("{MARKDOWN_WIDGET}::link-url"), color("gray")),
            (format!("{MARKDOWN_WIDGET}::code"), color("yellow")),
            (
                format!("{MARKDOWN_WIDGET}::code-block-border"),
                color("gray"),
            ),
            (
                format!("{MARKDOWN_WIDGET}::quote"),
                Style::new().with_italic(true),
            ),
            (format!("{MARKDOWN_WIDGET}::quote-border"), color("gray")),
            (format!("{MARKDOWN_WIDGET}::hr"), color("gray")),
            (format!("{MARKDOWN_WIDGET}::list-bullet"), color("cyan")),
            (format!("{MARKDOWN_WIDGET}::bold"), bold()),
            (
                format!("{MARKDOWN_WIDGET}::italic"),
                Style::new().with_italic(true),
            ),
            (
                format!("{MARKDOWN_WIDGET}::strikethrough"),
                Style::new().with_strikethrough(true),
            ),
        ])
    }
}

/// `new Style()->withColor($name)`.
fn color(name: &str) -> Style {
    colored(Style::new(), name)
}

/// `$style->withColor($name)`, for the named colors above, which are all
/// valid: `withColor()` only fails for an unknown name.
fn colored(style: Style, name: &str) -> Style {
    style.with_color(name).unwrap_or(style)
}

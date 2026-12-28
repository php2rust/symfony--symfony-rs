//! Port of Symfony\Component\VarDumper\Dumper\CliDumper.php: dumps a
//! cloned [`Data`] as text for the command line, with ANSI colors when
//! the output supports them.
//!
//! `$defaultOutput` is always standard output (`php://stdout`). The
//! Windows 16-color styles are not set: on Windows 10 1703 and later
//! (`10.0.15063`, the only Windows Rust supports) `isWindowsTrueColor()`
//! is always true. The `fileLinkFormat` display option is a format string
//! (`%f` and `%l`) or a formatter. Its default is a new
//! `FileLinkFormatter` when one is installed
//! ([`set_file_link_formatter_class`]: symfony-error-handler's), else
//! `file://%f#L%l` (there is no `xdebug.file_link_format` ini setting). A stream resource is a terminal
//! only for `php://stdout` and `php://stderr` (php-value streams cannot
//! say `stream_isatty()`).
//!
//! Upstream: symfony/var-dumper Dumper/CliDumper.php

use std::env;
use std::io::{self, IsTerminal};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::numeric::float_to_string;
use php2rs_compatibility_tools::value::stream::stream_get_meta_data;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, vars};

use super::abstract_dumper::{AbstractDumper, DataDumperInterface, Output};
use super::html_dumper::{FileLinkFormatter, HtmlState, esc};
use crate::cloner::cursor::Cursor;
use crate::cloner::data::Data;
use crate::cloner::dumper_interface::DumperInterface;
use crate::cloner::stub::Stub;

/// `CliDumper::$defaultColors`: unset until the first dump to standard
/// output looks at the terminal.
static DEFAULT_COLORS: Mutex<Option<bool>> = Mutex::new(None);

/// `class_exists(FileLinkFormatter::class)`: how to make a new
/// `FileLinkFormatter`, once a crate installed one.
type FileLinkFormatterClass = Arc<dyn Fn() -> FileLinkFormatter + Send + Sync>;

static FILE_LINK_FORMATTER_CLASS: Mutex<Option<FileLinkFormatterClass>> = Mutex::new(None);

/// Installs `Symfony\Component\ErrorHandler\ErrorRenderer\FileLinkFormatter`:
/// each new `CliDumper` then takes `new_formatter()` as its
/// `fileLinkFormat`. `None` uninstalls it.
pub fn set_file_link_formatter_class(new_formatter: Option<FileLinkFormatterClass>) {
    *FILE_LINK_FORMATTER_CLASS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = new_formatter;
}

/// The `fileLinkFormat` display option.
#[derive(Clone)]
enum LinkFormat {
    /// A format with `%f` and `%l`.
    Format(String),
    /// A `FileLinkFormatter`.
    Formatter(FileLinkFormatter),
}

impl std::fmt::Debug for LinkFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format(format) => f.debug_tuple("Format").field(format).finish(),
            Self::Formatter(_) => f.write_str("Formatter"),
        }
    }
}

/// The default `$styles`.
const STYLES: [(&str, &str); 13] = [
    ("default", "0;38;5;208"),
    ("num", "1;38;5;38"),
    ("const", "1;38;5;208"),
    ("virtual", "3"),
    ("str", "1;38;5;113"),
    ("note", "38;5;38"),
    ("ref", "38;5;247"),
    ("public", "39"),
    ("protected", "39"),
    ("private", "39"),
    ("meta", "38;5;170"),
    ("key", "38;5;113"),
    ("index", "38;5;38"),
];

/// `$unicodeCharsRx`: the invisible characters shown as `\u{...}`.
const UNICODE_CHARS: [(u32, u32); 20] = [
    (0x80, 0x9f),
    (0xa0, 0xa0),
    (0xad, 0xad),
    (0x34f, 0x34f),
    (0x61c, 0x61c),
    (0x115f, 0x1160),
    (0x17b4, 0x17b5),
    (0x180e, 0x180e),
    (0x2000, 0x200f),
    (0x202f, 0x202f),
    (0x205f, 0x205f),
    (0x2060, 0x2064),
    (0x206a, 0x206f),
    (0x3000, 0x3000),
    (0x2800, 0x2800),
    (0x3164, 0x3164),
    (0xfeff, 0xfeff),
    (0xffa0, 0xffa0),
    (0x1d159, 0x1d159),
    (0x1d173, 0x1d17a),
];

/// `CliDumper`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "CliDumper.php's $collapseNextHash and $expandNextHash"
)]
#[derive(Debug)]
pub struct CliDumper {
    pub(super) base: AbstractDumper,
    colors: Option<bool>,
    max_string_width: i64,
    pub(super) styles: Styles,
    collapse_next_hash: bool,
    pub(super) expand_next_hash: bool,
    file_link_format: Option<LinkFormat>,
    handles_href_gracefully: Option<bool>,
    /// The first error of an output write; `dump()` returns it.
    pub(super) error: Option<Thrown>,
    /// What `HtmlDumper` adds, when this is one.
    pub(super) html: Option<Box<HtmlState>>,
}

/// `$styles`: the style of each name, in the order of the PHP array.
#[derive(Debug, Clone, Default)]
pub(super) struct Styles(pub(super) Vec<(String, String)>);

impl Styles {
    pub(super) fn from_pairs(pairs: &[(&str, &str)]) -> Self {
        Self(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }

    pub(super) fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// `$styles[$name] = $style`.
    fn insert(&mut self, name: &str, style: &str) {
        if let Some(entry) = self.0.iter_mut().find(|(k, _)| k == name) {
            style.clone_into(&mut entry.1);
        } else {
            self.0.push((name.to_owned(), style.to_owned()));
        }
    }

    /// `$styles + $this->styles`: the given styles first.
    pub(super) fn merge<'a>(&mut self, styles: impl IntoIterator<Item = (&'a str, &'a str)>) {
        let mut merged = Self::default();
        for (name, style) in styles {
            if !merged.contains_key(name) {
                merged.insert(name, style);
            }
        }
        for (name, style) in std::mem::take(&mut self.0) {
            if !merged.contains_key(&name) {
                merged.0.push((name, style));
            }
        }
        *self = merged;
    }
}

impl Default for CliDumper {
    fn default() -> Self {
        Self::new(None, None, 0)
    }
}

impl CliDumper {
    pub const DUMP_LIGHT_ARRAY: i64 = AbstractDumper::DUMP_LIGHT_ARRAY;
    pub const DUMP_STRING_LENGTH: i64 = AbstractDumper::DUMP_STRING_LENGTH;
    pub const DUMP_COMMA_SEPARATOR: i64 = AbstractDumper::DUMP_COMMA_SEPARATOR;
    pub const DUMP_TRAILING_COMMA: i64 = AbstractDumper::DUMP_TRAILING_COMMA;

    /// `__construct($output, $charset, $flags)`: `None` is standard output.
    pub fn new(output: Option<Output>, charset: Option<&str>, flags: i64) -> Self {
        Self {
            base: AbstractDumper::new(output.unwrap_or(Output::Stdout), charset, flags),
            colors: None,
            max_string_width: 0,
            styles: Styles::from_pairs(&STYLES),
            collapse_next_hash: false,
            expand_next_hash: false,
            file_link_format: Some(
                FILE_LINK_FORMATTER_CLASS
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                    .map_or_else(
                        || LinkFormat::Format("file://%f#L%l".to_owned()),
                        |new_formatter| LinkFormat::Formatter(new_formatter()),
                    ),
            ),
            handles_href_gracefully: None,
            error: None,
            html: None,
        }
    }

    /// `CliDumper::$defaultColors = ...`; `None` unsets it.
    pub fn set_default_colors(colors: Option<bool>) {
        *DEFAULT_COLORS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = colors;
    }

    /// The shared state of `AbstractDumper`.
    pub fn base(&mut self) -> &mut AbstractDumper {
        &mut self.base
    }

    /// `setOutput()`: the previous output.
    pub fn set_output(&mut self, output: Output) -> Output {
        self.base.set_output(output)
    }

    /// `setCharset()`: the previous charset.
    pub fn set_charset(&mut self, charset: &str) -> String {
        self.base.set_charset(charset)
    }

    /// `setIndentPad()`: the previous pad.
    pub fn set_indent_pad(&mut self, pad: &[u8]) -> Vec<u8> {
        self.base.set_indent_pad(pad)
    }

    /// `setColors()`.
    pub const fn set_colors(&mut self, colors: bool) {
        self.colors = Some(colors);
    }

    /// `setMaxStringWidth()`.
    pub const fn set_max_string_width(&mut self, max_string_width: i64) {
        self.max_string_width = max_string_width;
    }

    /// `setStyles()`: the given styles replace the ones with their names.
    pub fn set_styles<'a>(&mut self, styles: impl IntoIterator<Item = (&'a str, &'a str)>) {
        self.styles.merge(styles);
    }

    /// `setDisplayOptions(['fileLinkFormat' => ...])`: `None` (or `""`)
    /// gives no source links.
    pub fn set_file_link_format(&mut self, format: Option<&str>) {
        self.file_link_format = format
            .filter(|f| !f.is_empty())
            .map(|f| LinkFormat::Format(f.to_owned()));
    }

    /// `setDisplayOptions(['fileLinkFormat' => $formatter])` with a
    /// `FileLinkFormatter`; `None` gives no source links.
    pub fn set_file_link_formatter(&mut self, formatter: Option<FileLinkFormatter>) {
        self.file_link_format = formatter.map(LinkFormat::Formatter);
    }

    /// `$this->style($style, $value)` (protected upstream, reached by
    /// closures bound to the dumper, as `DumpDataCollector` does).
    pub fn style_text(&mut self, style: &str, value: &[u8]) -> Vec<u8> {
        self.style(style, value, &PhpArray::new())
    }

    /// `$this->line = $line; $this->dumpLine($depth);` (protected
    /// upstream, as [`Self::style_text`]).
    ///
    /// # Errors
    ///
    /// What the output threw.
    pub fn write_line(&mut self, line: Vec<u8>, depth: i64) -> Result<(), Thrown> {
        self.base.line = line;
        self.dump_line(depth);
        self.error.take().map_or(Ok(()), Err)
    }

    /// Whether this is an `HtmlDumper`'s (`$this instanceof HtmlDumper`).
    pub const fn is_html(&self) -> bool {
        self.html.is_some()
    }

    fn style_of(&self, name: &str) -> &str {
        self.styles.get(name).unwrap_or("")
    }

    fn colors(&mut self) -> bool {
        if let Some(colors) = self.colors {
            return colors;
        }
        let colors = self.supports_colors();
        self.colors = Some(colors);
        colors
    }

    fn fail(&mut self, result: Result<(), Thrown>) {
        if let Err(e) = result
            && self.error.is_none()
        {
            self.error = Some(e);
        }
    }

    /// `dumpEllipsis()`.
    pub(super) fn dump_ellipsis(&mut self, cursor: &Cursor, has_child: bool, cut: i64) {
        if cut != 0 {
            self.base.line.extend_from_slice(" …".as_bytes());
            if cut > 0 {
                self.base.line.extend_from_slice(cut.to_string().as_bytes());
            }
            if has_child {
                self.dump_line(cursor.depth + 1);
            }
        }
    }

    /// `dumpKey()`.
    #[expect(
        clippy::too_many_lines,
        reason = "one method, as dumpKey() is upstream"
    )]
    pub(super) fn dump_key(&mut self, cursor: &Cursor) {
        let key = match &cursor.hash_key {
            Value::Null => return,
            Value::Int(i) if !cursor.hash_key_is_binary => HashKey::Int(*i),
            other => {
                let bytes = crate::string(other).as_bytes().to_vec();
                HashKey::Str(if cursor.hash_key_is_binary {
                    self.base.utf8_encode(&bytes).into_bytes()
                } else {
                    bytes
                })
            }
        };
        let mut attr = PhpArray::new();
        attr.insert("binary", Value::Bool(cursor.hash_key_is_binary));
        attr.insert(
            "virtual",
            cursor
                .attr
                .get(&Key::from("virtual"))
                .cloned()
                .unwrap_or(Value::Bool(false)),
        );
        let mut bin: Vec<u8> = if cursor.hash_key_is_binary {
            b"b".to_vec()
        } else {
            Vec::new()
        };
        let light = AbstractDumper::DUMP_LIGHT_ARRAY & self.base.flags != 0;
        match cursor.hash_type {
            Cursor::HASH_ASSOC => self.dump_array_key("key", &key, &bin),
            Cursor::HASH_RESOURCE | Cursor::HASH_OBJECT => {
                let mut key = key.into_bytes();
                if cursor.hash_type == Cursor::HASH_RESOURCE {
                    let mut prefixed = b"\0~\0".to_vec();
                    prefixed.extend_from_slice(&key);
                    key = prefixed;
                }
                if key.first() != Some(&0) {
                    let mut line = b"+".to_vec();
                    line.extend_from_slice(&bin);
                    line.extend(self.style("public", &key, &attr));
                    line.extend_from_slice(b": ");
                    self.base.line.extend(line);
                } else if let Some(end) = key.iter().skip(1).position(|b| *b == 0) {
                    let k0 = key.get(1..=end).unwrap_or_default().to_vec();
                    let k1 = key.get(end + 2..).unwrap_or_default().to_vec();
                    let style;
                    match k0.first() {
                        Some(b'+') => {
                            attr.insert("dynamic", Value::Bool(true));
                            let mut line = b"+".to_vec();
                            line.extend_from_slice(&bin);
                            line.push(b'"');
                            line.extend(self.style("public", &k1, &attr));
                            line.extend_from_slice(b"\": ");
                            self.base.line.extend(line);
                            self.dump_hard_ref(cursor);
                            return;
                        }
                        Some(b'~') => {
                            style = "meta";
                            if k0.len() > 1 {
                                attr = vars::parse_str(k0.get(1..).unwrap_or_default());
                                if !attr.contains_key(&Key::from("binary")) {
                                    attr.insert("binary", Value::Bool(cursor.hash_key_is_binary));
                                }
                            }
                        }
                        Some(b'*') => {
                            style = "protected";
                            bin.insert(0, b'#');
                        }
                        _ => {
                            attr.insert("class", Value::string(k0.clone()));
                            style = "private";
                            bin.insert(0, b'-');
                        }
                    }
                    match attr.get(&Key::from("collapse")) {
                        None | Some(Value::Null) => {}
                        Some(v) if v.is_truthy() => self.collapse_next_hash = true,
                        Some(_) => self.expand_next_hash = true,
                    }
                    let separator = match attr.get(&Key::from("separator")) {
                        None | Some(Value::Null) => b": ".to_vec(),
                        Some(v) => crate::string(v).as_bytes().to_vec(),
                    };
                    let separator = if self.is_html() {
                        esc(&separator)
                    } else {
                        separator
                    };
                    let mut line = bin;
                    line.extend(self.style(style, &k1, &attr));
                    line.extend(separator);
                    self.base.line.extend(line);
                } else {
                    // This case should not happen
                    let mut class = PhpArray::new();
                    class.insert("class", Value::string(""));
                    let mut line = b"-".to_vec();
                    line.extend_from_slice(&bin);
                    line.push(b'"');
                    line.extend(self.style("private", &key, &class));
                    line.extend_from_slice(b"\": ");
                    self.base.line.extend(line);
                }
            }
            _ if light => {}
            _ => self.dump_array_key("index", &key, &bin),
        }
        self.dump_hard_ref(cursor);
    }

    fn dump_array_key(&mut self, style: &str, key: &HashKey, bin: &[u8]) {
        let mut line = Vec::new();
        match key {
            HashKey::Int(i) => {
                line.extend(self.style(style, i.to_string().as_bytes(), &PhpArray::new()));
            }
            HashKey::Str(s) => {
                line.extend_from_slice(bin);
                line.push(b'"');
                line.extend(self.style(style, s, &PhpArray::new()));
                line.push(b'"');
            }
        }
        line.extend_from_slice(b" => ");
        self.base.line.extend(line);
    }

    fn dump_hard_ref(&mut self, cursor: &Cursor) {
        if cursor.hard_ref_to != 0 {
            let mut text = b"&".to_vec();
            if cursor.hard_ref_count != 0 {
                text.extend_from_slice(cursor.hard_ref_to.to_string().as_bytes());
            }
            let mut attr = PhpArray::new();
            attr.insert("count", Value::Int(cursor.hard_ref_count));
            let mut line = self.style("ref", &text, &attr);
            line.push(b' ');
            self.base.line.extend(line);
        }
    }

    /// `style()`: decorates a value with a style.
    #[expect(clippy::too_many_lines, reason = "one method, as style() is upstream")]
    pub(super) fn style(&mut self, style: &str, value: &[u8], attr: &PhpArray) -> Vec<u8> {
        if self.html.is_some() {
            return self.html_style(style, value, attr);
        }
        let colors = self.colors();
        let handles_href = *self.handles_href_gracefully.get_or_insert_with(|| {
            env::var_os("TERMINAL_EMULATOR").is_none_or(|t| t != "JetBrains-JediTerm")
                && env::var("KONSOLE_VERSION")
                    .ok()
                    .filter(|v| !v.is_empty() && v != "0")
                    .is_none_or(|v| php_int(&v) > 201_100)
                && env::var_os("IDEA_INITIAL_DIRECTORY").is_none()
        });
        let ellipsis = attr.get(&Key::from("ellipsis")).filter(|v| !v.is_null());
        let ellipsis_type = attr
            .get(&Key::from("ellipsis-type"))
            .filter(|v| !v.is_null());
        let mut value = if let (Some(ellipsis), Some(ellipsis_type)) = (ellipsis, ellipsis_type) {
            let e = php2rs_compatibility_tools::value::ops::to_int(ellipsis);
            let mut prefix = substr(value, 0, Some(-e));
            if crate::string(ellipsis_type).as_bytes() == b"path"
                && let Some(pwd) = env::var_os("PWD")
            {
                let pwd = pwd.into_encoded_bytes();
                if prefix.starts_with(&pwd) {
                    let mut relative = b".".to_vec();
                    relative.extend_from_slice(prefix.get(pwd.len()..).unwrap_or_default());
                    prefix = relative;
                }
            }
            let tail = attr
                .get(&Key::from("ellipsis-tail"))
                .filter(|v| v.is_truthy())
                .map(php2rs_compatibility_tools::value::ops::to_int);
            let rest = if let Some(tail) = tail {
                prefix.extend(substr(value, -e, Some(tail)));
                substr(value, -e + tail, None)
            } else {
                substr(value, -e, None)
            };
            let mut styled = self.style("default", &prefix, &PhpArray::new());
            styled.extend(self.style(style, &rest, &PhpArray::new()));
            styled
        } else {
            let (start_cchr, end_cchr) = if colors {
                (
                    format!("\x1b[m\x1b[{}m", self.style_of("default")).into_bytes(),
                    format!("\x1b[m\x1b[{}m", self.style_of(style)).into_bytes(),
                )
            } else {
                (Vec::new(), Vec::new())
            };
            let (mut value, mut cchr_count) = escape_control_chars(value, &start_cchr, &end_cchr);
            if !attr.get(&Key::from("binary")).is_some_and(Value::is_truthy) {
                let (escaped, count) = escape_unicode_chars(&value, &start_cchr, &end_cchr);
                value = escaped;
                cchr_count += count;
            }
            if colors && !value.is_empty() {
                if cchr_count != 0 && value.first() == Some(&0x1b) {
                    value = value.split_off(start_cchr.len().min(value.len()));
                } else {
                    let mut styled = format!("\x1b[{}m", self.style_of(style)).into_bytes();
                    styled.extend(value);
                    value = styled;
                }
                if cchr_count != 0 && value.ends_with(&end_cchr) {
                    value.truncate(value.len() - end_cchr.len());
                } else {
                    value.extend(format!("\x1b[{}m", self.style_of("default")).into_bytes());
                }
            }
            value
        };

        // href:
        if colors && handles_href {
            let mut href = attr
                .get(&Key::from("href"))
                .filter(|v| !v.is_null())
                .map(|v| crate::string(v).as_bytes().to_vec());
            if let Some(file) = attr.get(&Key::from("file")).filter(|v| !v.is_null()) {
                let line = attr
                    .get(&Key::from("line"))
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
                if let Some(link) = self.get_source_link(crate::string(file).as_bytes(), line) {
                    if style == "note" {
                        value.extend_from_slice(b"\x1b]8;;");
                        value.extend_from_slice(&link);
                        value.extend_from_slice(b"\x1b\\^\x1b]8;;\x1b\\");
                    } else {
                        href = Some(link);
                    }
                }
            }
            if let Some(href) = href {
                if style == "label" {
                    value.push(b'^');
                }
                let mut linked = b"\x1b]8;;".to_vec();
                linked.extend(href);
                linked.extend_from_slice(b"\x1b\\");
                linked.extend(value);
                linked.extend_from_slice(b"\x1b]8;;\x1b\\");
                value = linked;
            }
        }

        if style == "label" && !value.is_empty() {
            value.push(b' ');
        }
        if colors
            && attr
                .get(&Key::from("virtual"))
                .is_some_and(Value::is_truthy)
        {
            let mut styled = format!("\x1b[{}m", self.style_of("virtual")).into_bytes();
            styled.extend(value);
            value = styled;
        }
        value
    }

    /// `supportsColors()`.
    fn supports_colors(&self) -> bool {
        if !matches!(self.base.output, Output::Stdout) {
            return has_color_support(self.output_is_tty());
        }
        let mut default = DEFAULT_COLORS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(colors) = *default {
            return colors;
        }
        let argv: Vec<_> = env::args_os().collect();
        for arg in argv.iter().skip(1).rev() {
            if arg.len() > 5 {
                match arg.to_str() {
                    Some(
                        "--ansi" | "--color" | "--color=yes" | "--color=force" | "--color=always"
                        | "--colors=always",
                    ) => {
                        *default = Some(true);
                        return true;
                    }
                    Some(
                        "--no-ansi" | "--color=no" | "--color=none" | "--color=never"
                        | "--colors=never",
                    ) => {
                        *default = Some(false);
                        return false;
                    }
                    _ => {}
                }
            }
        }
        let colors = has_color_support(Some(io::stdout().is_terminal()));
        *default = Some(colors);
        colors
    }

    /// Whether the output is a terminal; `None` when it is not a stream.
    fn output_is_tty(&self) -> Option<bool> {
        match &self.base.output {
            Output::Stdout => Some(io::stdout().is_terminal()),
            // `dump($data, true)` writes to `php://memory`
            Output::Buffer(_) => Some(false),
            Output::Callable(_) => None,
            Output::Stream(resource) => {
                if resource.resource_type() != "stream" {
                    return None;
                }
                let uri = stream_get_meta_data(resource)
                    .ok()
                    .and_then(|meta| meta.get(&Key::from("uri")).map(crate::string))
                    .unwrap_or_default();
                Some(match uri.as_bytes() {
                    b"php://stdout" | b"php://output" => io::stdout().is_terminal(),
                    b"php://stderr" => io::stderr().is_terminal(),
                    _ => false,
                })
            }
        }
    }

    /// `dumpLine()`: the line in the default style when colored.
    pub(super) fn dump_line(&mut self, depth: i64) {
        if self.html.is_some() {
            self.html_dump_line(depth);
            return;
        }
        if self.colors() {
            let mut line = format!("\x1b[{}m", self.style_of("default")).into_bytes();
            line.append(&mut self.base.line);
            line.extend_from_slice(b"\x1b[m");
            self.base.line = line;
        }
        let result = self.base.dump_line(depth);
        self.fail(result);
    }

    /// `endValue()`.
    pub(super) fn end_value(&mut self, cursor: &Cursor) {
        if cursor.hash_type == -1 {
            return;
        }
        if cursor.hash_type == Stub::ARRAY_INDEXED || cursor.hash_type == Stub::ARRAY_ASSOC {
            let trailing =
                AbstractDumper::DUMP_TRAILING_COMMA & self.base.flags != 0 && cursor.depth > 0;
            let separator = AbstractDumper::DUMP_COMMA_SEPARATOR & self.base.flags != 0
                && cursor.hash_length - cursor.hash_index > 1;
            if trailing || separator {
                self.base.line.push(b',');
            }
        }
        self.dump_line(cursor.depth);
    }

    /// `getSourceLink()`.
    fn get_source_link(&self, file: &[u8], line: i64) -> Option<Vec<u8>> {
        let format = match self.file_link_format.as_ref()? {
            LinkFormat::Format(format) => format,
            LinkFormat::Formatter(formatter) => return formatter(file, line),
        };
        let mut href = Vec::new();
        let mut rest = format.as_bytes();
        while let Some(first) = rest.first() {
            if rest.starts_with(b"%f") {
                href.extend_from_slice(file);
                rest = rest.get(2..).unwrap_or_default();
            } else if rest.starts_with(b"%l") {
                href.extend_from_slice(line.to_string().as_bytes());
                rest = rest.get(2..).unwrap_or_default();
            } else {
                href.push(*first);
                rest = rest.get(1..).unwrap_or_default();
            }
        }
        Some(href)
    }
}

impl DumperInterface for CliDumper {
    fn dump_scalar(&mut self, cursor: &mut Cursor, r#type: &str, value: &Value) {
        self.dump_key(cursor);
        self.collapse_next_hash = false;
        self.expand_next_hash = false;

        let mut style = "const";
        let mut attr = cursor.attr.clone();
        let text: Vec<u8> = match r#type {
            "default" => {
                style = "default";
                crate::string(value).as_bytes().to_vec()
            }
            "label" => {
                if !self.styles.contains_key("label") {
                    let default = self.style_of("default").to_owned();
                    self.styles.insert("label", &default);
                }
                style = "label";
                crate::string(value).as_bytes().to_vec()
            }
            "integer" => {
                style = if self.styles.contains_key("integer") {
                    "integer"
                } else {
                    "num"
                };
                crate::string(value).as_bytes().to_vec()
            }
            "double" => {
                style = if self.styles.contains_key("float") {
                    "float"
                } else {
                    "num"
                };
                let f = php2rs_compatibility_tools::value::ops::to_float(value);
                if f.is_nan() {
                    b"NAN".to_vec()
                } else if f.is_infinite() {
                    if f > 0.0 {
                        b"INF".to_vec()
                    } else {
                        b"-INF".to_vec()
                    }
                } else {
                    let mut s = float_to_string(f);
                    if !s.contains(self.base.decimal_point.as_str()) {
                        s.push_str(&self.base.decimal_point);
                        s.push('0');
                    }
                    s.into_bytes()
                }
            }
            "NULL" => b"null".to_vec(),
            "boolean" => {
                if value.is_truthy() {
                    b"true".to_vec()
                } else {
                    b"false".to_vec()
                }
            }
            other => {
                if !attr.contains_key(&Key::from("value")) {
                    let encoded = self.base.utf8_encode(crate::string(value).as_bytes());
                    attr.insert("value", Value::string(encoded));
                }
                self.base.utf8_encode(other.as_bytes()).into_bytes()
            }
        };

        let styled = self.style(style, &text, &attr);
        self.base.line.extend(styled);
        self.end_value(cursor);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one method, as dumpString() is upstream"
    )]
    fn dump_string(&mut self, cursor: &mut Cursor, str: &PhpString, bin: bool, cut: i64) {
        if self.html.is_some() && self.html_dump_image(cursor, str) {
            return;
        }
        self.dump_key(cursor);
        self.collapse_next_hash = false;
        self.expand_next_hash = false;
        let mut attr = cursor.attr.clone();

        let str: Vec<u8> = if bin {
            self.base.utf8_encode(str.as_bytes()).into_bytes()
        } else {
            str.as_bytes().to_vec()
        };
        if str.is_empty() {
            self.base.line.extend_from_slice(b"\"\"");
            if cut != 0 {
                self.base
                    .line
                    .extend_from_slice(format!("…{cut}").as_bytes());
            }
            self.end_value(cursor);
            return;
        }
        if !attr.contains_key(&Key::from("length")) {
            let length = if cut >= 0 {
                i64::try_from(mb_strlen(&str)).unwrap_or(i64::MAX) + cut
            } else {
                0
            };
            attr.insert("length", Value::Int(length));
        }
        if !attr.contains_key(&Key::from("binary")) {
            attr.insert("binary", Value::Bool(bin));
        }
        let mut lines: Vec<Vec<u8>> = if bin && str.contains(&0) {
            vec![str]
        } else {
            str.split(|b| *b == b'\n').map(<[u8]>::to_vec).collect()
        };
        if lines.len() == 2 && lines.get(1).is_some_and(Vec::is_empty) {
            lines.pop();
            if let Some(first) = lines.first_mut() {
                first.push(b'\n');
            }
        }
        let m = lines.len() - 1;
        let mut line_cut: i64 = 0;

        if AbstractDumper::DUMP_STRING_LENGTH & self.base.flags != 0 {
            let length = attr
                .get(&Key::from("length"))
                .map_or_else(PhpString::default, crate::string);
            self.base.line.push(b'(');
            self.base.line.extend_from_slice(length.as_bytes());
            self.base.line.extend_from_slice(b") ");
        }
        if bin {
            self.base.line.push(b'b');
        }

        if m > 0 {
            self.base.line.extend_from_slice(b"\"\"\"");
            self.dump_line(cursor.depth);
        } else {
            self.base.line.push(b'"');
        }

        for (i, mut str) in lines.into_iter().enumerate() {
            if i < m {
                str.push(b'\n');
            }
            if self.max_string_width > 0 {
                let len = i64::try_from(mb_strlen(&str)).unwrap_or(i64::MAX);
                if self.max_string_width < len {
                    str = mb_substr(&str, usize::try_from(self.max_string_width).unwrap_or(0));
                    line_cut = len - self.max_string_width;
                }
            }
            if m > 0 && cursor.depth > 0 {
                let pad = self.base.indent_pad.clone();
                self.base.line.extend(pad);
            }
            if !str.is_empty() {
                let styled = self.style("str", &str, &attr);
                self.base.line.extend(styled);
            }
            if i == m {
                if m > 0 {
                    if !str.is_empty() {
                        self.dump_line(cursor.depth);
                        if cursor.depth > 0 {
                            let pad = self.base.indent_pad.clone();
                            self.base.line.extend(pad);
                        }
                    }
                    self.base.line.extend_from_slice(b"\"\"\"");
                } else {
                    self.base.line.push(b'"');
                }
                if cut < 0 {
                    self.base.line.extend_from_slice("…".as_bytes());
                    line_cut = 0;
                } else if cut != 0 {
                    line_cut += cut;
                }
            }
            if line_cut != 0 {
                self.base
                    .line
                    .extend_from_slice(format!("…{line_cut}").as_bytes());
                line_cut = 0;
            }

            if i + 1 > m {
                self.end_value(cursor);
            } else {
                self.dump_line(cursor.depth);
            }
        }
    }

    fn enter_hash(&mut self, cursor: &mut Cursor, r#type: i64, class: &Value, has_child: bool) {
        if self.html.is_some() {
            self.html_enter_hash(cursor, r#type, class, has_child);
            return;
        }
        if self.enter_hash_prefix(cursor, r#type, class, has_child) {
            self.dump_line(cursor.depth);
        }
    }

    fn leave_hash(
        &mut self,
        cursor: &mut Cursor,
        r#type: i64,
        class: &Value,
        has_child: bool,
        cut: i64,
    ) {
        if self.html.is_some() {
            self.dump_ellipsis(cursor, has_child, cut);
            if has_child {
                self.base.line.extend_from_slice(b"</samp>");
            }
            self.leave_hash_suffix(cursor, r#type, class, has_child, 0);
            return;
        }
        self.leave_hash_suffix(cursor, r#type, class, has_child, cut);
    }
}

impl CliDumper {
    /// `CliDumper::enterHash()` up to its line end: whether the hash has
    /// children (`$hasChild` after `collapseNextHash`).
    pub(super) fn enter_hash_prefix(
        &mut self,
        cursor: &mut Cursor,
        r#type: i64,
        class: &Value,
        has_child: bool,
    ) -> bool {
        self.colors();
        self.dump_key(cursor);
        self.expand_next_hash = false;
        let attr = cursor.attr.clone();
        let has_child = if self.collapse_next_hash {
            cursor.skip_children = true;
            self.collapse_next_hash = false;
            false
        } else {
            has_child
        };

        let class: Vec<u8> = if class.is_null() {
            Vec::new()
        } else {
            self.base
                .utf8_encode(crate::string(class).as_bytes())
                .into_bytes()
        };
        let class_truthy = !class.is_empty() && class != b"0";
        let cut_hash = attr
            .get(&Key::from("cut_hash"))
            .is_some_and(Value::is_truthy);
        let mut prefix: Vec<u8> = if r#type == Cursor::HASH_OBJECT {
            if class_truthy && class != b"stdClass" {
                let mut prefix = self.style("note", &class, &attr);
                if !cut_hash {
                    prefix.extend_from_slice(b" {");
                }
                prefix
            } else {
                b"{".to_vec()
            }
        } else if r#type == Cursor::HASH_RESOURCE {
            let mut name = class.clone();
            name.extend_from_slice(b" resource");
            let mut prefix = self.style("note", &name, &attr);
            prefix.extend_from_slice(if has_child { b" {" } else { b" " });
            prefix
        } else if class_truthy && AbstractDumper::DUMP_LIGHT_ARRAY & self.base.flags == 0 {
            let mut name = b"array:".to_vec();
            name.extend_from_slice(&class);
            let mut prefix = self.style("note", &name, &PhpArray::new());
            prefix.extend_from_slice(b" [");
            prefix
        } else {
            b"[".to_vec()
        };

        if (cursor.soft_ref_count != 0 || cursor.soft_ref_handle > 0) && !cut_hash {
            let mut text = if r#type == Cursor::HASH_RESOURCE {
                b"@".to_vec()
            } else {
                b"#".to_vec()
            };
            let to = if cursor.soft_ref_handle > 0 {
                cursor.soft_ref_handle
            } else {
                cursor.soft_ref_to
            };
            text.extend_from_slice(to.to_string().as_bytes());
            let mut count = PhpArray::new();
            count.insert("count", Value::Int(cursor.soft_ref_count));
            prefix.extend(self.style("ref", &text, &count));
        } else if cursor.hard_ref_to != 0 && cursor.ref_index == 0 && class_truthy {
            let text = format!("&{}", cursor.hard_ref_to).into_bytes();
            let mut count = PhpArray::new();
            count.insert("count", Value::Int(cursor.hard_ref_count));
            prefix.extend(self.style("ref", &text, &count));
        } else if !has_child && r#type == Cursor::HASH_RESOURCE {
            prefix.pop();
        }

        self.base.line.extend(prefix);
        has_child
    }

    /// `CliDumper::leaveHash()`.
    fn leave_hash_suffix(
        &mut self,
        cursor: &mut Cursor,
        r#type: i64,
        _class: &Value,
        has_child: bool,
        cut: i64,
    ) {
        if !cursor
            .attr
            .get(&Key::from("cut_hash"))
            .is_some_and(Value::is_truthy)
        {
            self.dump_ellipsis(cursor, has_child, cut);
            if r#type == Cursor::HASH_OBJECT {
                self.base.line.push(b'}');
            } else if r#type != Cursor::HASH_RESOURCE {
                self.base.line.push(b']');
            } else if has_child {
                self.base.line.push(b'}');
            }
        }
        self.end_value(cursor);
    }
}

impl DataDumperInterface for CliDumper {
    fn dump(&mut self, data: &Data, return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        let result = self.dump_data(data, return_dump);
        if let Some(html) = &mut self.html {
            html.dump_id = super::html_dumper::new_dump_id();
        }
        result
    }
}

impl CliDumper {
    /// `AbstractDumper::dump()`.
    fn dump_data(&mut self, data: &Data, return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        let previous = return_dump.then(|| self.base.set_output(Output::Buffer(Vec::new())));
        self.error = None;
        let result = data.dump(self);
        self.dump_line(-1);
        let output = match previous {
            Some(previous) => match self.base.set_output(previous) {
                Output::Buffer(buffer) => Some(PhpString::from(buffer)),
                _ => None,
            },
            None => None,
        };
        result?;
        if let Some(e) = self.error.take() {
            return Err(e);
        }
        Ok(output)
    }
}

/// A hash key: `string|int`.
enum HashKey {
    Int(i64),
    Str(Vec<u8>),
}

impl HashKey {
    fn into_bytes(self) -> Vec<u8> {
        match self {
            Self::Int(i) => i.to_string().into_bytes(),
            Self::Str(s) => s,
        }
    }
}

/// `hasColorSupport()`: `is_tty` is `None` when the output is not a
/// stream resource.
fn has_color_support(is_tty: Option<bool>) -> bool {
    let Some(is_tty) = is_tty else {
        return false;
    };
    let var = |name: &str| env::var(name).ok();
    // Follow https://no-color.org/
    if var("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return false;
    }
    // Follow https://force-color.org/
    if var("FORCE_COLOR").is_some_and(|v| !v.is_empty()) {
        return true;
    }
    let msystem = var("MSYSTEM").unwrap_or_default().to_ascii_uppercase();
    if !is_tty && msystem != "MINGW32" && msystem != "MINGW64" {
        return false;
    }
    if cfg!(windows) {
        // sapi_windows_vt100_support() on a console that has it
        return true;
    }
    if var("TERM_PROGRAM").as_deref() == Some("Hyper")
        || var("COLORTERM").is_some()
        || var("ANSICON").is_some()
        || var("ConEmuANSI").as_deref() == Some("ON")
    {
        return true;
    }
    let term = var("TERM").unwrap_or_default();
    if term == "dumb" {
        return false;
    }
    term_has_colors(&term)
}

/// `/^((screen|xterm|vt100|vt220|putty|rxvt|ansi|cygwin|linux).*)|(.*-256(color)?(-bce)?)$/`.
fn term_has_colors(term: &str) -> bool {
    const PREFIXES: [&str; 9] = [
        "screen", "xterm", "vt100", "vt220", "putty", "rxvt", "ansi", "cygwin", "linux",
    ];
    PREFIXES.iter().any(|p| term.starts_with(p))
        || ["-256", "-256color", "-256-bce", "-256color-bce"]
            .iter()
            .any(|s| term.ends_with(s))
}

/// `(int) $string`.
fn php_int(s: &str) -> i64 {
    php2rs_compatibility_tools::value::ops::to_int(&Value::string(s))
}

/// `preg_replace_callback($controlCharsRx, ...)`: each run of control
/// characters escaped, and the number of runs.
fn escape_control_chars(value: &[u8], start: &[u8], end: &[u8]) -> (Vec<u8>, usize) {
    let mut out = Vec::with_capacity(value.len());
    let mut count = 0;
    let mut in_run = false;
    for b in value {
        let control = *b < 0x20 || *b == 0x7f;
        if control && !in_run {
            out.extend_from_slice(start);
            count += 1;
        } else if !control && in_run {
            out.extend_from_slice(end);
        }
        in_run = control;
        if control {
            match b {
                b'\t' => out.extend_from_slice(b"\\t"),
                b'\n' => out.extend_from_slice(b"\\n"),
                0x0b => out.extend_from_slice(b"\\v"),
                0x0c => out.extend_from_slice(b"\\f"),
                b'\r' => out.extend_from_slice(b"\\r"),
                0x1b => out.extend_from_slice(b"\\e"),
                other => out.extend_from_slice(format!("\\x{other:02X}").as_bytes()),
            }
        } else {
            out.push(*b);
        }
    }
    if in_run {
        out.extend_from_slice(end);
    }
    (out, count)
}

/// `preg_replace_callback($unicodeCharsRx, ...)`: each invisible
/// character as `\u{...}`, and their number. A string that is not UTF-8
/// gives `""`, as `preg_replace_callback()` with `/u` returns `null`.
/// Whether `$unicodeCharsRx` matches the character.
pub(super) fn is_invisible(c: char) -> bool {
    let code = u32::from(c);
    UNICODE_CHARS
        .iter()
        .any(|(from, to)| (*from..=*to).contains(&code))
}

fn escape_unicode_chars(value: &[u8], start: &[u8], end: &[u8]) -> (Vec<u8>, usize) {
    let Ok(text) = str::from_utf8(value) else {
        return (Vec::new(), 0);
    };
    let mut out = Vec::with_capacity(value.len());
    let mut count = 0;
    for c in text.chars() {
        if is_invisible(c) {
            let code = u32::from(c);
            count += 1;
            out.extend_from_slice(start);
            out.extend_from_slice(format!("\\u{{{code:X}}}").as_bytes());
            out.extend_from_slice(end);
        } else {
            let mut buf = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    (out, count)
}

/// `mb_strlen($s, 'UTF-8')`: an invalid byte counts as one character.
fn mb_strlen(s: &[u8]) -> usize {
    s.utf8_chunks()
        .map(|chunk| chunk.valid().chars().count() + chunk.invalid().len())
        .sum()
}

/// `mb_substr($s, 0, $length, 'UTF-8')`.
fn mb_substr(s: &[u8], length: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut left = length;
    for chunk in s.utf8_chunks() {
        for c in chunk.valid().chars() {
            if left == 0 {
                return out;
            }
            let mut buf = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            left -= 1;
        }
        for b in chunk.invalid() {
            if left == 0 {
                return out;
            }
            out.push(*b);
            left -= 1;
        }
    }
    out
}

/// `substr($s, $offset, $length)`.
pub(super) fn substr(s: &[u8], offset: i64, length: Option<i64>) -> Vec<u8> {
    let len = i64::try_from(s.len()).unwrap_or(i64::MAX);
    let start = if offset < 0 {
        (len + offset).max(0)
    } else {
        offset.min(len)
    };
    let end = match length {
        None => len,
        Some(l) if l < 0 => (len + l).max(start),
        Some(l) => (start + l).min(len),
    };
    let start = usize::try_from(start).unwrap_or(0);
    let end = usize::try_from(end).unwrap_or(0);
    s.get(start..end).unwrap_or_default().to_vec()
}

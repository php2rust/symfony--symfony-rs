//! Port of Symfony\Component\VarDumper\Dumper\HtmlDumper.php: dumps a
//! cloned [`Data`] as HTML, with the JavaScript and CSS header that makes
//! the dump browsable.
//!
//! `HtmlDumper` extends `CliDumper` upstream; here an [`HtmlDumper`] holds
//! a [`CliDumper`] whose HTML state makes it take `HtmlDumper`'s
//! overrides (`style()`, `dumpLine()`, `dumpString()`, `enterHash()`,
//! `leaveHash()`). `$defaultOutput` is standard output (`php://output`).
//! The `fileLinkFormat` display option is `false` by default (no
//! `xdebug.file_link_format`), a format string (`%f` and `%l`), or a
//! [`FileLinkFormatter`] callback (`FileLinkFormatter::format()`), which
//! the header's JSON shows as `{}`, as `json_encode()` shows an object
//! without public properties. The dump id is `sf-dump-` and a random
//! number, as with `mt_rand()`. The header template is
//! `resources/html_dumper_header.html` (upstream's heredoc).
//!
//! Upstream: symfony/var-dumper Dumper/HtmlDumper.php

use std::fmt;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::html::htmlspecialchars;
use php2rs_compatibility_tools::value::json::{JSON_FORCE_OBJECT, encode};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use super::abstract_dumper::{DataDumperInterface, Output, OutputKey};
use super::cli_dumper::{CliDumper, Styles, is_invisible, substr};
use crate::cloner::cursor::Cursor;
use crate::cloner::data::Data;

/// The class name in exception messages (`static::class`).
const CLASS: &str = "Symfony\\Component\\VarDumper\\Dumper\\HtmlDumper";

/// The `getDumpHeader()` template.
const HEADER: &str = include_str!("resources/html_dumper_header.html");

/// `HtmlDumper::$themes['dark']`.
const DARK: [(&str, &str); 15] = [
    (
        "default",
        "background-color:#18171B; color:#FF8400; line-height:1.2em; font:12px Menlo, Monaco, Consolas, monospace; word-wrap: break-word; white-space: pre-wrap; position:relative; z-index:99999; word-break: break-all",
    ),
    ("num", "font-weight:bold; color:#1299DA"),
    ("const", "font-weight:bold"),
    ("virtual", "font-style:italic"),
    ("str", "font-weight:bold; color:#56DB3A"),
    ("note", "color:#1299DA"),
    ("ref", "color:#A0A0A0"),
    ("public", "color:#FFFFFF"),
    ("protected", "color:#FFFFFF"),
    ("private", "color:#FFFFFF"),
    ("meta", "color:#B729D9"),
    ("key", "color:#56DB3A"),
    ("index", "color:#1299DA"),
    ("ellipsis", "color:#FF8400"),
    ("ns", "user-select:none;"),
];

/// `HtmlDumper::$themes['light']`.
const LIGHT: [(&str, &str); 15] = [
    (
        "default",
        "background:none; color:#CC7832; line-height:1.2em; font:12px Menlo, Monaco, Consolas, monospace; word-wrap: break-word; white-space: pre-wrap; position:relative; z-index:99999; word-break: break-all",
    ),
    ("num", "font-weight:bold; color:#1299DA"),
    ("const", "font-weight:bold"),
    ("virtual", "font-style:italic"),
    ("str", "font-weight:bold; color:#629755;"),
    ("note", "color:#6897BB"),
    ("ref", "color:#6E6E6E"),
    ("public", "color:#262626"),
    ("protected", "color:#262626"),
    ("private", "color:#262626"),
    ("meta", "color:#B729D9"),
    ("key", "color:#789339"),
    ("index", "color:#1299DA"),
    ("ellipsis", "color:#CC7832"),
    ("ns", "user-select:none;"),
];

/// `FileLinkFormatter::format($file, $line)`: the link, or `None` for
/// `false`.
pub type FileLinkFormatter = Arc<dyn Fn(&[u8], i64) -> Option<Vec<u8>> + Send + Sync>;

/// A nonce closure: what it returns must be a string or null.
pub type NonceClosure = Arc<dyn Fn() -> Value + Send + Sync>;

/// `string|\Closure`: a nonce for `<script>` or `<style>` tags.
#[derive(Clone)]
pub enum Nonce {
    /// A static nonce.
    Static(String),
    /// A closure called on each dump.
    Closure(NonceClosure),
}

impl fmt::Debug for Nonce {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Static(nonce) => f.debug_tuple("Static").field(nonce).finish(),
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

impl From<&str> for Nonce {
    fn from(nonce: &str) -> Self {
        Self::Static(nonce.to_owned())
    }
}

/// What `HtmlDumper` adds to `CliDumper`.
pub(crate) struct HtmlState {
    dump_header: Option<Vec<u8>>,
    dump_prefix: Vec<u8>,
    dump_suffix: Vec<u8>,
    pub(crate) dump_id: String,
    /// `$headerIsDumped`: the output the header was written to.
    header_is_dumped: Option<OutputKey>,
    last_depth: i64,
    display_options: PhpArray,
    extra_display_options: PhpArray,
    file_link_formatter: Option<FileLinkFormatter>,
    nonce: Option<Nonce>,
    style_nonce: Option<Nonce>,
}

impl fmt::Debug for HtmlState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HtmlState")
            .field("dump_id", &self.dump_id)
            .field("last_depth", &self.last_depth)
            .field("nonce", &self.nonce)
            .field("style_nonce", &self.style_nonce)
            .finish_non_exhaustive()
    }
}

/// `'sf-dump-'.mt_rand()`.
pub(crate) fn new_dump_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let random = RandomState::new().hash_one(COUNTER.fetch_add(1, Ordering::Relaxed));
    format!("sf-dump-{}", random & 0x7fff_ffff)
}

/// `esc()`: `htmlspecialchars($str, ENT_QUOTES, 'UTF-8')`.
pub(super) fn esc(s: &[u8]) -> Vec<u8> {
    htmlspecialchars(s)
}

/// `sprintf()` with `%s`, `%N$s` and `%%` only.
fn sprintf(format: &[u8], args: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut next = 0;
    let mut i = 0;
    while let Some(&b) = format.get(i) {
        if b != b'%' {
            out.push(b);
            i += 1;
            continue;
        }
        if format.get(i + 1) == Some(&b'%') {
            out.push(b'%');
            i += 2;
            continue;
        }
        let digits = format
            .get(i + 1..)
            .unwrap_or_default()
            .iter()
            .take_while(|d| d.is_ascii_digit())
            .count();
        let positional = digits > 0 && format.get(i + 1 + digits) == Some(&b'$');
        let (index, rest) = if positional {
            let n: usize = str::from_utf8(format.get(i + 1..=i + digits).unwrap_or_default())
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(1);
            (n.saturating_sub(1), i + digits + 2)
        } else {
            next += 1;
            (next - 1, i + 1)
        };
        if format.get(rest) == Some(&b's') {
            out.extend_from_slice(args.get(index).copied().unwrap_or_default());
            i = rest + 1;
        } else {
            out.push(b);
            i += 1;
        }
    }
    out
}

/// `str_replace($search, $replace, $subject)`.
fn str_replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(at) = rest.windows(search.len()).position(|w| w == search) {
        out.extend_from_slice(rest.get(..at).unwrap_or_default());
        out.extend_from_slice(replace);
        rest = rest.get(at + search.len()..).unwrap_or_default();
    }
    out.extend_from_slice(rest);
    out
}

/// `preg_replace('/\s+/', ' ', $text)`.
fn collapse_whitespace(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut in_space = false;
    for &b in text {
        if matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            if !in_space {
                out.push(b' ');
            }
            in_space = true;
        } else {
            out.push(b);
            in_space = false;
        }
    }
    out
}

/// `mb_encode_numericentity($line, [0x80, 0x10FFFF, 0, 0x1FFFFF],
/// 'UTF-8')`: an invalid byte gives `?`.
fn encode_numeric_entities(line: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    for chunk in line.utf8_chunks() {
        for c in chunk.valid().chars() {
            if c.is_ascii() {
                let mut buf = [0; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            } else {
                out.extend_from_slice(format!("&#{};", u32::from(c)).as_bytes());
            }
        }
        out.extend(chunk.invalid().iter().map(|_| b'?'));
    }
    out
}

/// `$attr[$name]` when it is set (`isset()`).
fn isset<'a>(attr: &'a PhpArray, name: &str) -> Option<&'a Value> {
    attr.get(&Key::from(name)).filter(|v| !v.is_null())
}

fn bytes(value: &Value) -> Vec<u8> {
    crate::string(value).as_bytes().to_vec()
}

/// `HtmlDumper::$controlCharsMap` and the `\x%02X` default.
fn control_char(b: u8) -> Vec<u8> {
    match b {
        b'\t' => b"\\t".to_vec(),
        b'\n' => b"\\n".to_vec(),
        0x0b => b"\\v".to_vec(),
        0x0c => b"\\f".to_vec(),
        b'\r' => b"\\r".to_vec(),
        0x1b => b"\\e".to_vec(),
        other => format!("\\x{other:02X}").into_bytes(),
    }
}

/// `preg_replace_callback(static::$controlCharsRx, ...)` of `style()`:
/// each run of control characters in `sf-dump-default` spans, line
/// breaks in `sf-dump-ns` ones.
fn escape_control_runs(v: &[u8]) -> Vec<u8> {
    const OPEN: &[u8] = b"<span class=\"sf-dump-default";
    let is_control = |b: u8| b < 0x20 || b == 0x7f;
    let is_break = |b: u8| b == b'\r' || b == b'\n';
    let mut out = Vec::with_capacity(v.len());
    let mut i = 0;
    while let Some(&b) = v.get(i) {
        if !is_control(b) {
            out.push(b);
            i += 1;
            continue;
        }
        let run_len = v
            .get(i..)
            .unwrap_or_default()
            .iter()
            .take_while(|c| is_control(**c))
            .count();
        let run = v.get(i..i + run_len).unwrap_or_default();
        let mut ns = is_break(b);
        out.extend_from_slice(OPEN);
        if ns {
            out.extend_from_slice(b" sf-dump-ns");
        }
        out.extend_from_slice(b"\">");
        for &c in run {
            if is_break(c) != ns {
                out.extend_from_slice(b"</span>");
                out.extend_from_slice(OPEN);
                ns = !ns;
                if ns {
                    out.extend_from_slice(b" sf-dump-ns");
                }
                out.extend_from_slice(b"\">");
            }
            out.extend(control_char(c));
        }
        out.extend_from_slice(b"</span>");
        i += run_len;
    }
    out
}

/// `preg_replace_callback(static::$unicodeCharsRx, ...)` of `style()`;
/// a string that is not UTF-8 gives `""` (`/u` fails).
fn escape_invisible_chars(v: &[u8]) -> Vec<u8> {
    let Ok(text) = str::from_utf8(v) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(v.len());
    for c in text.chars() {
        if is_invisible(c) {
            out.extend_from_slice(
                format!(
                    "<span class=sf-dump-default>\\u{{{:X}}}</span>",
                    u32::from(c)
                )
                .as_bytes(),
            );
        } else {
            let mut buf = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    out
}

impl HtmlState {
    fn new() -> Self {
        let mut display_options = PhpArray::new();
        display_options.insert("maxDepth", Value::Int(1));
        display_options.insert("maxStringLength", Value::Int(160));
        display_options.insert("fileLinkFormat", Value::Bool(false));
        Self {
            dump_header: None,
            dump_prefix: b"<pre class=sf-dump id=%s data-indent-pad=\"%s\">".to_vec(),
            dump_suffix: b"</pre><script>Sfdump(%s)</script>".to_vec(),
            dump_id: new_dump_id(),
            header_is_dumped: None,
            last_depth: -1,
            display_options,
            extra_display_options: PhpArray::new(),
            file_link_formatter: None,
            nonce: None,
            style_nonce: None,
        }
    }

    /// `$this->displayOptions['maxDepth']`.
    fn max_depth(&self) -> i64 {
        self.display_options
            .get(&Key::from("maxDepth"))
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
    }

    /// `resolveNonce()`.
    fn resolve_nonce(nonce: Option<&Nonce>) -> Result<Option<String>, Thrown> {
        match nonce {
            None => Ok(None),
            Some(Nonce::Static(nonce)) => Ok(Some(nonce.clone())),
            Some(Nonce::Closure(closure)) => match closure() {
                Value::Null => Ok(None),
                Value::String(s) => Ok(Some(String::from_utf8_lossy(s.as_bytes()).into_owned())),
                other => Err(Thrown::new(
                    "LogicException",
                    format!(
                        "The nonce closure passed to \"{CLASS}::setNonce()\" must return a string or null, \"{}\" returned.",
                        other.debug_type()
                    ),
                    0,
                )),
            },
        }
    }

    /// `applyNonce()`.
    fn apply_nonce(&self, html: &[u8]) -> Result<Vec<u8>, Thrown> {
        let script_nonce = Self::resolve_nonce(self.nonce.as_ref())?;
        let style_nonce = if self.style_nonce.is_some() {
            Self::resolve_nonce(self.style_nonce.as_ref())?
        } else {
            script_nonce.clone()
        };
        let mut html = html.to_vec();
        if let Some(nonce) = script_nonce {
            let mut tag = b"<script nonce=\"".to_vec();
            tag.extend(esc(nonce.as_bytes()));
            tag.extend_from_slice(b"\">");
            html = str_replace(&html, b"<script>", &tag);
        }
        if let Some(nonce) = style_nonce {
            let mut tag = b"<style nonce=\"".to_vec();
            tag.extend(esc(nonce.as_bytes()));
            tag.extend_from_slice(b"\">");
            html = str_replace(&html, b"<style>", &tag);
        }
        Ok(html)
    }
}

impl CliDumper {
    fn html(&self) -> &HtmlState {
        static NONE: std::sync::OnceLock<HtmlState> = std::sync::OnceLock::new();
        self.html
            .as_deref()
            .unwrap_or_else(|| NONE.get_or_init(HtmlState::new))
    }

    fn html_mut(&mut self) -> &mut HtmlState {
        self.html.get_or_insert_with(|| Box::new(HtmlState::new()))
    }

    /// `HtmlDumper::getDumpHeader()`.
    fn dump_header(&mut self, key: OutputKey) -> Result<Vec<u8>, Thrown> {
        let styles = self.styles.clone();
        let html = self.html_mut();
        html.header_is_dumped = Some(key);
        if let Some(header) = &html.dump_header {
            return html.apply_nonce(header);
        }
        let options = encode(
            &Value::Array(html.display_options.clone()),
            JSON_FORCE_OBJECT,
            512,
        )
        .ok()
        .and_then(|e| e.json)
        .unwrap_or_default();
        let template = HEADER.strip_suffix('\n').unwrap_or(HEADER);
        let mut line = str_replace(template.as_bytes(), b"{$options}", options.as_bytes());
        for (class, style) in &styles.0 {
            line.extend_from_slice(b"pre.sf-dump");
            if class == "default" {
                line.extend_from_slice(b", pre.sf-dump");
            }
            line.extend_from_slice(format!(" .sf-dump-{class}{{{style}}}").as_bytes());
        }
        line.extend_from_slice(
            format!(
                "pre.sf-dump .sf-dump-ellipsis-note{{{}}}",
                styles.get("note").unwrap_or("")
            )
            .as_bytes(),
        );
        let mut header = collapse_whitespace(&line);
        header.extend_from_slice(b"</style>");
        html.dump_header = Some(header.clone());
        html.apply_nonce(&header)
    }

    /// `HtmlDumper::dumpLine()`.
    pub(super) fn html_dump_line(&mut self, depth: i64) {
        let result = self.try_html_dump_line(depth);
        if let Err(e) = result
            && self.error.is_none()
        {
            self.error = Some(e);
        }
    }

    fn try_html_dump_line(&mut self, depth: i64) -> Result<(), Thrown> {
        let key = self.base.output_key();
        let mut line = std::mem::take(&mut self.base.line);
        let pad = self.base.indent_pad.clone();
        let html = self.html();
        if html.last_depth == -1 {
            let mut prefixed = sprintf(&html.dump_prefix, &[html.dump_id.as_bytes(), &pad]);
            prefixed.extend(line);
            line = prefixed;
        }
        if html.header_is_dumped != Some(key) {
            let mut header = self.dump_header(key)?;
            header.extend(line);
            line = header;
        }
        let html = self.html();
        if depth == -1 {
            let mut args = format!("\"{}\"", html.dump_id).into_bytes();
            if !html.extra_display_options.is_empty() {
                let extra = encode(
                    &Value::Array(html.extra_display_options.clone()),
                    JSON_FORCE_OBJECT,
                    512,
                )
                .ok()
                .and_then(|e| e.json)
                .unwrap_or_default();
                args.extend_from_slice(b", ");
                args.extend(extra.into_bytes());
            }
            // Replace is for BC
            let suffix = html.apply_nonce(&html.dump_suffix)?;
            line.extend(sprintf(&str_replace(&suffix, b"\"%s\"", b"%s"), &[&args]));
        }
        self.html_mut().last_depth = depth;
        self.base.line = encode_numeric_entities(&line);
        if depth == -1 {
            self.base.dump_line(0)?;
        }
        self.base.dump_line(depth)
    }

    /// `HtmlDumper::getSourceLink()`.
    fn html_source_link(&self, file: &[u8], line: i64) -> Option<Vec<u8>> {
        let html = self.html();
        let key = Key::from("fileLinkFormat");
        let format = html
            .extra_display_options
            .get(&key)
            .or_else(|| html.display_options.get(&key))?;
        match format {
            Value::Array(_) => html
                .file_link_formatter
                .as_ref()
                .and_then(|f| f(file, line)),
            format if format.is_truthy() => {
                let format = bytes(format);
                let mut href = Vec::new();
                let mut rest = format.as_slice();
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
            _ => None,
        }
        .filter(|href| !href.is_empty())
    }

    /// `HtmlDumper::dumpString()` for an image (`ImgStub`); `false` when
    /// the string is not one.
    pub(super) fn html_dump_image(&mut self, cursor: &mut Cursor, str: &PhpString) -> bool {
        if !str.as_bytes().is_empty() {
            return false;
        }
        let (Some(data), Some(content_type)) = (
            isset(&cursor.attr, "img-data").map(bytes),
            isset(&cursor.attr, "content-type").map(bytes),
        ) else {
            return false;
        };
        let size = isset(&cursor.attr, "img-size").map_or_else(Vec::new, bytes);
        self.dump_key(cursor);
        let styled = self.style("default", &size, &PhpArray::new());
        self.base.line.extend(styled);
        let samp: &[u8] = if cursor.depth >= self.html().max_depth() {
            b" <samp class=sf-dump-compact>"
        } else {
            b" <samp class=sf-dump-expanded>"
        };
        self.base.line.extend_from_slice(samp);
        self.end_value(cursor);
        let pad = self.base.indent_pad.clone();
        self.base.line.extend(pad);
        self.base.line.extend_from_slice(b"<img src=\"data:");
        self.base.line.extend(esc(&content_type));
        self.base.line.extend_from_slice(b";base64,");
        self.base
            .line
            .extend_from_slice(php2rs_compatibility_tools::value::base64::encode(&data).as_bytes());
        self.base.line.extend_from_slice(b"\" /></samp>");
        self.end_value(cursor);
        true
    }

    /// `HtmlDumper::enterHash()`.
    pub(super) fn html_enter_hash(
        &mut self,
        cursor: &mut Cursor,
        r#type: i64,
        class: &Value,
        has_child: bool,
    ) {
        if r#type == Cursor::HASH_OBJECT {
            cursor.attr.insert("depth", Value::Int(cursor.depth));
        }
        self.enter_hash_prefix(cursor, r#type, class, false);

        let eol: &[u8] = if cursor.skip_children || cursor.depth >= self.html().max_depth() {
            cursor.skip_children = false;
            b" class=sf-dump-compact>"
        } else {
            self.expand_next_hash = false;
            b" class=sf-dump-expanded>"
        };

        if has_child {
            let mut line = format!("<samp data-depth={}", cursor.depth + 1).into_bytes();
            if cursor.ref_index != 0 {
                let r: i64 = if r#type == Cursor::HASH_OBJECT {
                    2
                } else {
                    i64::from(r#type == Cursor::HASH_RESOURCE)
                };
                let index = if r != 0 && cursor.soft_ref_handle > 0 {
                    cursor.soft_ref_handle
                } else {
                    cursor.ref_index
                };
                line.extend_from_slice(
                    format!(" id={}-ref{r}{index}", self.html().dump_id).as_bytes(),
                );
            }
            line.extend_from_slice(eol);
            self.base.line.extend(line);
            self.dump_line(cursor.depth);
        }
    }

    /// `HtmlDumper::style()`.
    #[expect(clippy::too_many_lines, reason = "one method, as style() is upstream")]
    pub(super) fn html_style(&mut self, style: &str, value: &[u8], attr: &PhpArray) -> Vec<u8> {
        if value.is_empty()
            && (style != "label" || isset(attr, "file").is_none() && isset(attr, "href").is_none())
        {
            return Vec::new();
        }
        let mut attr = attr.clone();
        let mut v = esc(value);

        if style == "ref" {
            let count = attr
                .get(&Key::from("count"))
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
            if count == 0 {
                let mut out = b"<a class=sf-dump-ref>".to_vec();
                out.extend(v);
                out.extend_from_slice(b"</a>");
                return out;
            }
            let r = match v.first() {
                Some(b'#') => b"2".to_vec(),
                Some(b'@') => b"1".to_vec(),
                _ => b"0".to_vec(),
            };
            let mut out =
                format!("<a class=sf-dump-ref href=#{}-ref", self.html().dump_id).into_bytes();
            out.extend(r);
            out.extend(substr(value, 1, None));
            out.extend_from_slice(format!(" title=\"{} occurrences\">", 1 + count).as_bytes());
            out.extend(v);
            out.extend_from_slice(b"</a>");
            return out;
        }

        let mut dump_classes = vec![format!("sf-dump-{style}").into_bytes()];
        let mut dump_title: Vec<u8> = Vec::new();

        if style == "const" && isset(&attr, "value").is_some() {
            let title = match attr.get(&Key::from("value")) {
                Some(
                    value @ (Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)),
                ) => bytes(value),
                Some(value) => encode(value, 0, 512)
                    .ok()
                    .and_then(|e| e.json)
                    .unwrap_or_default()
                    .into_bytes(),
                None => Vec::new(),
            };
            dump_title = esc(&title);
        } else if style == "public" {
            dump_title = if attr
                .get(&Key::from("dynamic"))
                .is_some_and(Value::is_truthy)
            {
                b"Runtime added dynamic property".to_vec()
            } else {
                b"Public property".to_vec()
            };
        } else if style == "str"
            && attr
                .get(&Key::from("length"))
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
                > 1
        {
            let length = attr
                .get(&Key::from("length"))
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
            let binary = attr.get(&Key::from("binary")).is_some_and(Value::is_truthy);
            dump_title = format!(
                "{length}{} characters",
                if binary { " binary or non-UTF-8" } else { "" }
            )
            .into_bytes();
        } else if style == "note"
            && attr
                .get(&Key::from("depth"))
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
                > 0
            && let Some(c) = value.iter().rposition(|b| *b == b'\\')
        {
            let defaults = [
                (
                    "ellipsis",
                    Value::Int(i64::try_from(value.len() - c).unwrap_or(0)),
                ),
                ("ellipsis-type", Value::from("note")),
                ("ellipsis-tail", Value::Int(1)),
            ];
            for (name, default) in defaults {
                if !attr.contains_key(&Key::from(name)) {
                    attr.insert(name, default);
                }
            }
        } else if style == "protected" {
            dump_title = b"Protected property".to_vec();
        } else if style == "meta"
            && let Some(title) = isset(&attr, "title")
        {
            dump_title = esc(self.base.utf8_encode(&bytes(title)).as_bytes());
        } else if style == "private" {
            let class = attr.get(&Key::from("class")).map_or_else(Vec::new, bytes);
            let mut title = b"Private property defined in class:&#10;`".to_vec();
            title.extend(esc(self.base.utf8_encode(&class).as_bytes()));
            title.push(b'`');
            dump_title = title;
        }

        if let Some(ellipsis) = isset(&attr, "ellipsis") {
            let e = php2rs_compatibility_tools::value::ops::to_int(ellipsis);
            dump_classes.push(b"sf-dump-ellipsization".to_vec());
            let mut ellipsis_class = b"sf-dump-ellipsis".to_vec();
            if let Some(kind) = isset(&attr, "ellipsis-type") {
                ellipsis_class.extend_from_slice(b" sf-dump-ellipsis-");
                ellipsis_class.extend(esc(&bytes(kind)));
            }
            let label = esc(&substr(value, -e, None));
            let mut title = v.clone();
            title.push(b'\n');
            title.extend(dump_title);
            dump_title = title;
            let label_len = i64::try_from(label.len()).unwrap_or(0);
            let mut spans = b"<span class=\"".to_vec();
            spans.extend_from_slice(&ellipsis_class);
            spans.extend_from_slice(b"\">");
            spans.extend(substr(&v, 0, Some(-label_len)));
            spans.extend_from_slice(b"</span>");
            let tail = attr
                .get(&Key::from("ellipsis-tail"))
                .filter(|t| t.is_truthy())
                .map(php2rs_compatibility_tools::value::ops::to_int);
            if let Some(tail) = tail {
                let tail_len =
                    i64::try_from(esc(&substr(value, -e, Some(tail))).len()).unwrap_or(0);
                spans.extend_from_slice(b"<span class=\"");
                spans.extend_from_slice(&ellipsis_class);
                spans.extend_from_slice(b"\">");
                spans.extend(substr(&label, 0, Some(tail_len)));
                spans.extend_from_slice(b"</span><span class=\"sf-dump-ellipsis-tail\">");
                spans.extend(substr(&label, tail_len, None));
            } else {
                spans.extend_from_slice(b"<span class=\"sf-dump-ellipsis-tail\">");
                spans.extend(label);
            }
            spans.extend_from_slice(b"</span>");
            v = spans;
        }

        let quote: &[u8] = if dump_classes.len() == 1 { b"" } else { b"\"" };
        let mut out = b"<span class=".to_vec();
        out.extend_from_slice(quote);
        out.extend(dump_classes.join(&b' '));
        out.extend_from_slice(quote);
        if !dump_title.is_empty() {
            out.extend_from_slice(b" title=\"");
            out.extend(dump_title);
            out.push(b'"');
        }
        out.push(b'>');
        out.extend(escape_control_runs(&v));
        out.extend_from_slice(b"</span>");
        v = out;

        if !attr.get(&Key::from("binary")).is_some_and(Value::is_truthy) {
            v = escape_invisible_chars(&v);
        }

        if let Some(file) = isset(&attr, "file") {
            let line = attr
                .get(&Key::from("line"))
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
            if let Some(href) = self.html_source_link(&bytes(file), line) {
                attr.insert("href", Value::string(href));
            }
        }
        if let Some(href) = isset(&attr, "href") {
            if style == "label" {
                v.push(b'^');
            }
            let target: &[u8] = if isset(&attr, "file").is_some() {
                b""
            } else {
                b" target=\"_blank\""
            };
            let mut linked = b"<a href=\"".to_vec();
            linked.extend(esc(self.base.utf8_encode(&bytes(href)).as_bytes()));
            linked.push(b'"');
            linked.extend_from_slice(target);
            linked.extend_from_slice(b" rel=\"noopener noreferrer\">");
            linked.extend(v);
            linked.extend_from_slice(b"</a>");
            v = linked;
        }
        if let Some(lang) = isset(&attr, "lang") {
            let mut code = b"<code class=\"".to_vec();
            code.extend(esc(&bytes(lang)));
            code.extend_from_slice(b"\">");
            code.extend(v);
            code.extend_from_slice(b"</code>");
            v = code;
        }
        if style == "label" {
            v.push(b' ');
        }
        if attr
            .get(&Key::from("virtual"))
            .is_some_and(Value::is_truthy)
        {
            let mut wrapped = b"<span class=sf-dump-virtual>".to_vec();
            wrapped.extend(v);
            wrapped.extend_from_slice(b"</span>");
            v = wrapped;
        }
        v
    }
}

/// `HtmlDumper`.
#[derive(Debug)]
pub struct HtmlDumper {
    inner: CliDumper,
}

impl Default for HtmlDumper {
    fn default() -> Self {
        Self::new(None, None, 0)
    }
}

impl HtmlDumper {
    /// `__construct($output, $charset, $flags)`: `None` is standard
    /// output (`php://output`).
    pub fn new(output: Option<Output>, charset: Option<&str>, flags: i64) -> Self {
        let mut inner = CliDumper::new(output, charset, flags);
        inner.set_colors(true);
        inner.styles = Styles::from_pairs(&DARK);
        inner.html = Some(Box::new(HtmlState::new()));
        Self { inner }
    }

    /// The `CliDumper` this `HtmlDumper` extends.
    pub const fn as_cli_mut(&mut self) -> &mut CliDumper {
        &mut self.inner
    }

    /// `setOutput()`: the previous output.
    pub fn set_output(&mut self, output: Output) -> Output {
        self.inner.set_output(output)
    }

    /// `setCharset()`: the previous charset.
    pub fn set_charset(&mut self, charset: &str) -> String {
        self.inner.set_charset(charset)
    }

    /// `setIndentPad()`: the previous pad.
    pub fn set_indent_pad(&mut self, pad: &[u8]) -> Vec<u8> {
        self.inner.set_indent_pad(pad)
    }

    /// `setMaxStringWidth()`.
    pub const fn set_max_string_width(&mut self, max_string_width: i64) {
        self.inner.set_max_string_width(max_string_width);
    }

    /// `setStyles()`.
    pub fn set_styles<'a>(&mut self, styles: impl IntoIterator<Item = (&'a str, &'a str)>) {
        self.inner.html_mut().header_is_dumped = None;
        self.inner.set_styles(styles);
    }

    /// `setTheme()`: `dark` or `light`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for another theme.
    pub fn set_theme(&mut self, theme_name: &str) -> Result<(), Thrown> {
        let theme = match theme_name {
            "dark" => DARK,
            "light" => LIGHT,
            _ => {
                return Err(Thrown::new(
                    "InvalidArgumentException",
                    format!("Theme \"{theme_name}\" does not exist in class \"{CLASS}\"."),
                    0,
                ));
            }
        };
        self.set_styles(theme);
        Ok(())
    }

    /// `setDisplayOptions()`: the given options first, then the others.
    pub fn set_display_options(&mut self, options: &PhpArray) {
        let html = self.inner.html_mut();
        html.header_is_dumped = None;
        let mut merged = options.clone();
        for (key, value) in html.display_options.iter() {
            if !merged.contains_key(key) {
                merged.insert(key.clone(), value.clone());
            }
        }
        html.display_options = merged;
    }

    /// `setDisplayOptions(['fileLinkFormat' => $formatter])` with a
    /// `FileLinkFormatter`; `None` sets `false`.
    pub fn set_file_link_formatter(&mut self, formatter: Option<FileLinkFormatter>) {
        let mut options = PhpArray::new();
        options.insert(
            "fileLinkFormat",
            if formatter.is_some() {
                Value::Array(PhpArray::new())
            } else {
                Value::Bool(false)
            },
        );
        self.set_display_options(&options);
        self.inner.html_mut().file_link_formatter = formatter;
    }

    /// `setDumpHeader()`.
    pub fn set_dump_header(&mut self, header: Option<&str>) {
        self.inner.html_mut().dump_header = header.map(|h| h.as_bytes().to_vec());
    }

    /// `setDumpBoundaries()`.
    pub fn set_dump_boundaries(&mut self, prefix: &str, suffix: &str) {
        let html = self.inner.html_mut();
        html.dump_prefix = prefix.as_bytes().to_vec();
        html.dump_suffix = suffix.as_bytes().to_vec();
    }

    /// `setNonce()`: without a style nonce, the script nonce is used for
    /// `<style>` tags too.
    pub fn set_nonce(&mut self, nonce: Option<Nonce>, style_nonce: Option<Nonce>) {
        let html = self.inner.html_mut();
        html.header_is_dumped = None;
        html.nonce = nonce;
        html.style_nonce = style_nonce;
    }

    /// `dump($data, $output, $extraDisplayOptions)`.
    ///
    /// # Errors
    ///
    /// What the output or a nonce closure threw.
    pub fn dump_with_options(
        &mut self,
        data: &Data,
        return_dump: bool,
        extra_display_options: PhpArray,
    ) -> Result<Option<PhpString>, Thrown> {
        self.inner.html_mut().extra_display_options = extra_display_options;
        self.inner.dump(data, return_dump)
    }

    /// `dump($data, $output)` with a stream resource or other output: the
    /// previous output is set back after.
    ///
    /// # Errors
    ///
    /// What the output or a nonce closure threw.
    pub fn dump_to(&mut self, data: &Data, output: Output) -> Result<(), Thrown> {
        let previous = self.inner.set_output(output);
        let result = self.dump_with_options(data, false, PhpArray::new());
        self.inner.set_output(previous);
        result.map(|_| ())
    }
}

impl DataDumperInterface for HtmlDumper {
    fn dump(&mut self, data: &Data, return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        self.dump_with_options(data, return_dump, PhpArray::new())
    }
}

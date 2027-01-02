//! Port of Symfony\Bundle\WebProfilerBundle\Profiler\CodeExtension.php:
//! the Twig filters the profiler and the exception pages use to show PHP
//! code: class and method abbreviations, call arguments, file links and
//! excerpts, log messages.
//!
//! What PHP gives the extension:
//! - `ini_get('xdebug.file_link_format')` and `get_cfg_var()` are not set
//!   (no Xdebug), so an empty format is `false`;
//! - `highlight_string()` is
//!   [`symfony_error_handler::php_highlight::highlight_string`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Profiler/CodeExtension.php

pub mod definition;

use std::any::Any;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_error_handler::FileLinkFormatter;
use symfony_error_handler::php::{escape, str_replace, strip_tags, trim, var_export_scalar};
use symfony_error_handler::php_highlight::highlight_string;
use symfony_twig_bridge::php;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{TwigCallable, named_functions};

/// `string|FileLinkFormatter|false $fileLinkFormat`.
#[derive(Debug)]
pub enum FileLinkFormat {
    /// A format string (`%f` and `%l`).
    Format(PhpString),
    /// A `FileLinkFormatter`.
    Formatter(Mutex<FileLinkFormatter>),
    /// `false`.
    None,
}

/// `final class CodeExtension extends AbstractExtension`.
pub struct CodeExtension {
    file_link_format: FileLinkFormat,
    project_dir: Vec<u8>,
    charset: String,
}

impl fmt::Debug for CodeExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeExtension")
            .field("file_link_format", &self.file_link_format)
            .field("project_dir", &String::from_utf8_lossy(&self.project_dir))
            .field("charset", &self.charset)
            .finish()
    }
}

impl CodeExtension {
    /// `CodeExtension::class`.
    pub const CLASS: &str = definition::CLASS;

    /// `new CodeExtension($fileLinkFormat, $projectDir, $charset)`.
    pub fn new(file_link_format: FileLinkFormat, project_dir: &[u8], charset: &str) -> Self {
        let file_link_format = match file_link_format {
            // `$fileLinkFormat ?: ini_get(...) ?: get_cfg_var(...)`.
            FileLinkFormat::Format(format)
                if format.as_bytes().is_empty() || format.as_bytes() == b"0" =>
            {
                FileLinkFormat::None
            }
            other => other,
        };
        let mut project_dir = str_replace(project_dir, b"\\", b"/");
        project_dir.push(b'/');
        Self {
            file_link_format,
            project_dir,
            charset: charset.to_owned(),
        }
    }

    fn escape(&self, text: &[u8]) -> Vec<u8> {
        escape(text, &self.charset)
    }

    /// `abbrClass($class)`.
    pub fn abbr_class(class: &[u8]) -> Vec<u8> {
        let short = class.rsplit(|&b| b == b'\\').next().unwrap_or_default();
        let mut out = b"<abbr title=\"".to_vec();
        out.extend_from_slice(class);
        out.extend_from_slice(b"\">");
        out.extend_from_slice(short);
        out.extend_from_slice(b"</abbr>");
        out
    }

    /// `abbrMethod($method)`.
    pub fn abbr_method(method: &[u8]) -> Vec<u8> {
        if let Some(pos) = method.windows(2).position(|w| w == b"::") {
            let mut out = Self::abbr_class(&method[..pos]);
            out.extend_from_slice(b"::");
            out.extend_from_slice(&method[pos + 2..]);
            out.extend_from_slice(b"()");
            return out;
        }
        let mut out = b"<abbr title=\"".to_vec();
        out.extend_from_slice(method);
        out.extend_from_slice(b"\">");
        out.extend_from_slice(method);
        out.extend_from_slice(b"</abbr>");
        if method != b"Closure" {
            out.extend_from_slice(b"()");
        }
        out
    }

    /// `formatArgs($args)`.
    pub fn format_args(&self, args: &PhpArray) -> Vec<u8> {
        let mut result: Vec<Vec<u8>> = Vec::new();
        for (key, item) in args.iter() {
            let field = |i: i64| match item {
                Value::Array(item) => item.get(&Key::Int(i)).cloned().unwrap_or_default(),
                _ => Value::Null,
            };
            let kind = field(0).to_php_string().unwrap_or_default();
            let value = field(1);
            let string = |value: &Value| value.to_php_string().unwrap_or_default();
            let formatted_value = match kind.as_bytes() {
                b"object" => {
                    let class = self.escape(string(&value).as_bytes());
                    let short = class.rsplit(|&b| b == b'\\').next().unwrap_or_default();
                    let mut out = b"<em>object</em>(<abbr title=\"".to_vec();
                    out.extend_from_slice(&class);
                    out.extend_from_slice(b"\">");
                    out.extend_from_slice(short);
                    out.extend_from_slice(b"</abbr>)");
                    out
                }
                b"array" => {
                    let mut out = b"<em>array</em>(".to_vec();
                    match &value {
                        Value::Array(array) => out.extend(self.format_args(array)),
                        other => out.extend(self.escape(&var_export_scalar(other))),
                    }
                    out.push(b')');
                    out
                }
                b"null" => b"<em>null</em>".to_vec(),
                b"boolean" => {
                    let mut out = b"<em>".to_vec();
                    out.extend(self.escape(&var_export_scalar(&value)).to_ascii_lowercase());
                    out.extend_from_slice(b"</em>");
                    out
                }
                b"resource" => b"<em>resource</em>".to_vec(),
                _ if matches!(&value, Value::String(s) if is_binary(s.as_bytes())) => {
                    b"<em>binary string</em>".to_vec()
                }
                _ => str_replace(&self.escape(&var_export_scalar(&value)), b"\n", b""),
            };

            result.push(match key {
                Key::Int(_) => formatted_value,
                Key::Str(key) => {
                    let mut out = b"'".to_vec();
                    out.extend(self.escape(key.as_bytes()));
                    out.extend_from_slice(b"' => ");
                    out.extend(formatted_value);
                    out
                }
            });
        }

        result.join(&b", "[..])
    }

    /// `formatArgsAsText($args)`.
    pub fn format_args_as_text(&self, args: &PhpArray) -> Vec<u8> {
        strip_tags(&self.format_args(args))
    }

    /// `fileExcerpt($file, $line, $srcContext)`: `None` when the file is
    /// not a readable file.
    pub fn file_excerpt(&self, file: &[u8], line: i64, src_context: i64) -> Option<Vec<u8>> {
        let path = php2rs_compatibility_tools::value::path::to_path(file)?;
        if !path.is_file() {
            return None;
        }
        let contents = std::fs::read(&path).ok()?;

        let contains = |needle: &[u8]| contents.windows(needle.len()).any(|w| w == needle);
        if !contains(b"<?php") && !contains(b"<?=") {
            let escaped = str_replace(&self.escape(&contents), b"'", b"&#039;");
            let lines: Vec<Vec<u8>> = escaped.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect();
            let src_context = if src_context < 0 {
                count(&lines)
            } else {
                src_context
            };

            return Some(Self::format_file_excerpt(
                &extract_excerpt_lines(&lines, line, src_context),
                line,
                src_context,
            ));
        }

        let code = highlight_string(&contents);

        // remove main pre/code tags
        let code = php2rs_compatibility_tools::regex::Pcre::new(
            br"#^<pre.*?>\s*<code.*?>(.*)</code>\s*</pre>#s",
        )
        .ok()
        .and_then(|p| p.replace(&code, br"\1").ok())
        .unwrap_or(code);
        // split multiline span tags
        let code = php2rs_compatibility_tools::regex::Pcre::new(
            br"#<span ([^>]++)>((?:[^<\n]*+\n)++[^<]*+)</span>#",
        )
        .ok()
        .and_then(|p| {
            p.replace_callback(&code, |m| {
                let attributes = m.get(1).copied().flatten().unwrap_or_default();
                let body = m.get(2).copied().flatten().unwrap_or_default();
                let mut separator = b"</span>\n<span ".to_vec();
                separator.extend_from_slice(attributes);
                separator.push(b'>');
                let mut out = b"<span ".to_vec();
                out.extend_from_slice(attributes);
                out.push(b'>');
                out.extend(str_replace(body, b"\n", &separator));
                out.extend_from_slice(b"</span>");
                out
            })
            .ok()
        })
        .unwrap_or(code);
        let lines: Vec<Vec<u8>> = code.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect();

        let src_context = if src_context < 0 {
            count(&lines)
        } else {
            src_context
        };

        let excerpt: Vec<(usize, Vec<u8>)> = extract_excerpt_lines(&lines, line, src_context)
            .into_iter()
            .map(|(i, line)| (i, fix_code_markup(&line)))
            .collect();
        Some(Self::format_file_excerpt(&excerpt, line, src_context))
    }

    /// `formatFileExcerpt($lines, $selectedLine, $srcContext)`.
    fn format_file_excerpt(
        lines: &[(usize, Vec<u8>)],
        selected_line: i64,
        src_context: i64,
    ) -> Vec<u8> {
        let start = (selected_line - src_context).max(1);

        let mut out = format!("<ol start=\"{start}\">").into_bytes();
        let items: Vec<Vec<u8>> = lines
            .iter()
            .map(|(num, line)| {
                let num = i64::try_from(*num).unwrap_or(i64::MAX).saturating_add(1);
                let selected = if num == selected_line {
                    " class=\"selected\""
                } else {
                    ""
                };
                let mut item =
                    format!("<li{selected}><a class=\"anchor\" id=\"line{num}\"></a><code>")
                        .into_bytes();
                item.extend_from_slice(line);
                item.extend_from_slice(b"</code></li>");
                item
            })
            .collect();
        out.extend(items.join(&b"\n"[..]));
        out.extend_from_slice(b"</ol>");
        out
    }

    /// `formatFile($file, $line, $text)`.
    pub fn format_file(&self, file: &[u8], line: i64, text: Option<&[u8]>) -> Vec<u8> {
        let file = trim(file);

        let mut text = match text {
            None => match self.get_file_relative(file) {
                Some(rel) => {
                    let rel = self.escape(&rel);
                    let (first, rest) = match rel.iter().position(|&b| b == b'/') {
                        Some(slash) => (&rel[..slash], Some(&rel[slash + 1..])),
                        None => (&rel[..], None),
                    };
                    let mut text = b"<abbr title=\"".to_vec();
                    text.extend(self.escape(&self.project_dir));
                    text.extend_from_slice(first);
                    text.extend_from_slice(b"\">");
                    text.extend_from_slice(first);
                    text.extend_from_slice(b"</abbr>/");
                    text.extend_from_slice(rest.unwrap_or_default());
                    text
                }
                None => self.escape(file),
            },
            Some(text) => self.escape(text),
        };

        if 0 < line {
            text.extend_from_slice(format!(" at line {line}").as_bytes());
        }

        if let Some(link) = self.get_file_link(file, line) {
            let mut out = b"<a href=\"".to_vec();
            out.extend(self.escape(link.as_bytes()));
            out.extend_from_slice(b"\" title=\"Click to open this file\" class=\"file_link\">");
            out.extend(text);
            out.extend_from_slice(b"</a>");
            return out;
        }

        text
    }

    /// `getFileLink($file, $line)`: `None` is `false`.
    pub fn get_file_link(&self, file: &[u8], line: i64) -> Option<PhpString> {
        match &self.file_link_format {
            FileLinkFormat::Format(format) => {
                let line = line.to_string();
                Some(PhpString::from(strtr(
                    format.as_bytes(),
                    &[(b"%f", file), (b"%l", line.as_bytes())],
                )))
            }
            FileLinkFormat::Formatter(formatter) => formatter
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .format(file, line),
            FileLinkFormat::None => None,
        }
    }

    /// `getFileRelative($file)`.
    pub fn get_file_relative(&self, file: &[u8]) -> Option<Vec<u8>> {
        let file = str_replace(file, b"\\", b"/");

        let rest = file.strip_prefix(self.project_dir.as_slice())?;
        let start = rest.iter().position(|&b| b != b'/').unwrap_or(rest.len());
        Some(rest[start..].to_vec())
    }

    /// `formatFileFromText($text)`.
    pub fn format_file_from_text(&self, text: &[u8]) -> Vec<u8> {
        let Ok(pattern) = php2rs_compatibility_tools::regex::Pcre::new(
            br#"/in ("|&quot;)?(.+?)\1(?: +(?:on|at))? +line (\d+)/s"#,
        ) else {
            return text.to_vec();
        };
        pattern
            .replace_callback(text, |groups| {
                let file = groups.get(2).copied().flatten().unwrap_or_default();
                let line = groups
                    .get(3)
                    .copied()
                    .flatten()
                    .and_then(php2rs_compatibility_tools::value::numeric::int_argument)
                    .unwrap_or(0);
                let mut out = b"in ".to_vec();
                out.extend(self.format_file(file, line, None));
                out
            })
            .unwrap_or_else(|_| text.to_vec())
    }

    /// `formatLogMessage($message, $context)`.
    pub fn format_log_message(&self, message: &[u8], context: &PhpArray) -> Vec<u8> {
        let mut message = message.to_vec();
        if !context.is_empty() && message.contains(&b'{') {
            let mut replacements: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for (key, val) in context.iter() {
                if matches!(
                    val,
                    Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
                ) {
                    let mut from = b"{".to_vec();
                    from.extend_from_slice(&key_bytes(key));
                    from.push(b'}');
                    replacements.push((
                        from,
                        val.to_php_string().unwrap_or_default().as_bytes().to_vec(),
                    ));
                }
            }

            if !replacements.is_empty() {
                let pairs: Vec<(&[u8], &[u8])> = replacements
                    .iter()
                    .map(|(from, to)| (from.as_slice(), to.as_slice()))
                    .collect();
                message = strtr(&message, &pairs);
            }
        }

        self.escape(&message)
    }
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `count($lines)`.
fn count<T>(lines: &[T]) -> i64 {
    i64::try_from(lines.len()).unwrap_or(i64::MAX)
}

/// `preg_match('/[^\x07-\x0D\x1B\x20-\xFF]/', $s)`.
fn is_binary(s: &[u8]) -> bool {
    s.iter()
        .any(|&b| !((0x07..=0x0d).contains(&b) || b == 0x1b || b >= 0x20))
}

/// `strtr($subject, $pairs)`: at each position the longest key that
/// matches is replaced; replaced text is not searched again.
pub(crate) fn strtr(subject: &[u8], pairs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        let found = pairs
            .iter()
            .filter(|(from, _)| !from.is_empty() && subject[i..].starts_with(from))
            .max_by_key(|(from, _)| from.len());
        if let Some((from, to)) = found {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// `extractExcerptLines($lines, $selectedLine, $srcContext)`:
/// `array_slice($lines, $offset, $length, true)`, with the keys.
fn extract_excerpt_lines(
    lines: &[Vec<u8>],
    selected_line: i64,
    src_context: i64,
) -> Vec<(usize, Vec<u8>)> {
    let total = count(lines);
    let offset = (selected_line - src_context - 1).max(0);
    let length = if 0 < selected_line {
        selected_line + src_context - offset
    } else {
        2 * src_context + 1
    };
    if offset >= total {
        return Vec::new();
    }
    let end = if length < 0 {
        total + length
    } else {
        offset.saturating_add(length).min(total)
    };
    if end <= offset {
        return Vec::new();
    }
    let (Ok(offset), Ok(end)) = (usize::try_from(offset), usize::try_from(end)) else {
        return Vec::new();
    };
    lines[offset..end]
        .iter()
        .enumerate()
        .map(|(i, line)| (offset + i, line.clone()))
        .collect()
}

/// `fixCodeMarkup($line)`.
fn fix_code_markup(line: &[u8]) -> Vec<u8> {
    let find = |line: &[u8], needle: &[u8]| line.windows(needle.len()).position(|w| w == needle);
    let mut line = line.to_vec();

    // </span> ending tag from previous line
    let opening = find(&line, b"<span");
    let closing = find(&line, b"</span>");
    if let Some(closing) = closing
        && opening.is_none_or(|opening| closing < opening)
    {
        line.drain(closing..closing + 7);
    }

    // missing </span> tag at the end of line
    let opening = find(&line, b"<span");
    let closing = find(&line, b"</span>");
    if let Some(opening) = opening
        && closing.is_none_or(|closing| closing < opening)
    {
        line.extend_from_slice(b"</span>");
    }

    trim(&line).to_vec()
}

impl Extension for CodeExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_web_profiler_bundle::profiler::code_extension",
            crate::profiler::code_extension,
            [
                abbr_class,
                abbr_method,
                format_args,
                format_args_as_text,
                file_excerpt,
                format_file,
                format_file_from_text,
                format_log_message,
                file_link,
                file_relative
            ]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        definition::filters()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// Runs `f` with the extension a compiled template's call runs with.
fn with_extension<T>(
    call: &Call<'_>,
    f: impl FnOnce(&CodeExtension) -> Result<T, Error>,
) -> Result<T, Error> {
    let extension = symfony_twig_bridge::service::extension_of::<CodeExtension>(
        call.env,
        CodeExtension::CLASS,
    )?;
    f(&extension)
}

fn argument(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or_default()
}

fn method(name: &str) -> String {
    format!("{}::{name}", CodeExtension::CLASS)
}

fn string_arg(
    arguments: &[Value],
    i: usize,
    method_name: &str,
    name: &str,
) -> Result<PhpString, Error> {
    php::string(&argument(arguments, i), &method(method_name), i + 1, name)
}

fn int_arg(arguments: &[Value], i: usize, method_name: &str, name: &str) -> Result<i64, Error> {
    php::int(&argument(arguments, i), &method(method_name), i + 1, name)
}

fn array_arg(
    arguments: &[Value],
    i: usize,
    method_name: &str,
    name: &str,
) -> Result<PhpArray, Error> {
    php::array(&argument(arguments, i), &method(method_name), i + 1, name)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the result type of the template calls"
)]
fn bytes(value: Vec<u8>) -> R {
    Ok(Value::String(PhpString::from(value)))
}

/// `abbr_class`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn abbr_class(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let class = string_arg(&arguments, 0, "abbrClass", "class")?;
    bytes(CodeExtension::abbr_class(class.as_bytes()))
}

/// `abbr_method`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn abbr_method(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let method = string_arg(&arguments, 0, "abbrMethod", "method")?;
    bytes(CodeExtension::abbr_method(method.as_bytes()))
}

/// `format_args`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn format_args(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let args = array_arg(&arguments, 0, "formatArgs", "args")?;
    with_extension(call, |e| bytes(e.format_args(&args)))
}

/// `format_args_as_text`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn format_args_as_text(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let args = array_arg(&arguments, 0, "formatArgsAsText", "args")?;
    with_extension(call, |e| bytes(e.format_args_as_text(&args)))
}

/// `file_excerpt`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn file_excerpt(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let file = string_arg(&arguments, 0, "fileExcerpt", "file")?;
    let line = int_arg(&arguments, 1, "fileExcerpt", "line")?;
    let src_context = match arguments.get(2) {
        None => 3,
        Some(_) => int_arg(&arguments, 2, "fileExcerpt", "srcContext")?,
    };
    with_extension(call, |e| {
        Ok(e.file_excerpt(file.as_bytes(), line, src_context)
            .map_or(Value::Null, |html| Value::String(PhpString::from(html))))
    })
}

/// `format_file`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn format_file(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let file = string_arg(&arguments, 0, "formatFile", "file")?;
    let line = int_arg(&arguments, 1, "formatFile", "line")?;
    let text = match arguments.get(2) {
        None | Some(Value::Null) => None,
        Some(_) => Some(string_arg(&arguments, 2, "formatFile", "text")?),
    };
    with_extension(call, |e| {
        bytes(e.format_file(
            file.as_bytes(),
            line,
            text.as_ref().map(PhpString::as_bytes),
        ))
    })
}

/// `format_file_from_text`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn format_file_from_text(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let text = string_arg(&arguments, 0, "formatFileFromText", "text")?;
    with_extension(call, |e| bytes(e.format_file_from_text(text.as_bytes())))
}

/// `format_log_message`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn format_log_message(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let message = string_arg(&arguments, 0, "formatLogMessage", "message")?;
    let context = array_arg(&arguments, 1, "formatLogMessage", "context")?;
    with_extension(call, |e| {
        bytes(e.format_log_message(message.as_bytes(), &context))
    })
}

/// `file_link`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn file_link(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let file = string_arg(&arguments, 0, "getFileLink", "file")?;
    let line = int_arg(&arguments, 1, "getFileLink", "line")?;
    with_extension(call, |e| {
        Ok(e.get_file_link(file.as_bytes(), line)
            .map_or(Value::Bool(false), Value::String))
    })
}

/// `file_relative`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn file_relative(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let file = string_arg(&arguments, 0, "getFileRelative", "file")?;
    with_extension(call, |e| {
        Ok(e.get_file_relative(file.as_bytes())
            .map_or(Value::Null, |rel| Value::String(PhpString::from(rel))))
    })
}

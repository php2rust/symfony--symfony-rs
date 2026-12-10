//! Port of Symfony\Component\ErrorHandler\Resources\views\*.html.php: the
//! pages `HtmlErrorRenderer` includes, with their text as PHP outputs it
//! (a newline right after a closing `?>` is not output, and each included
//! file's output is trimmed). The assets they inline are upstream's files,
//! copied to `resources/assets/` (`symfony-ghost.svg` without its PHP
//! tag). `logs.html.php` is not ported: the renderer has no logger.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler Resources/views/error.html.php Resources/views/exception_full.html.php Resources/views/exception.html.php Resources/views/traces.html.php Resources/views/trace.html.php Resources/views/traces_text.html.php Resources/assets/images/symfony-ghost.svg.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{Key, PhpArray, Value};

use super::html_error_renderer::{Context, HtmlErrorRenderer, abbr_class};
use crate::exception::flatten_exception::FlattenException;
use crate::php;

pub(crate) const ERROR_CSS: &str = include_str!("../../resources/assets/css/error.css");
pub(crate) const EXCEPTION_CSS: &str = include_str!("../../resources/assets/css/exception.css");
const EXCEPTION_FULL_CSS: &str = include_str!("../../resources/assets/css/exception_full.css");
const EXCEPTION_JS: &str = include_str!("../../resources/assets/js/exception.js");
const CHEVRON_RIGHT: &str = include_str!("../../resources/assets/images/chevron-right.svg");
const FAVICON: &str = include_str!("../../resources/assets/images/favicon.png.base64");
const ICON_BOOK: &str = include_str!("../../resources/assets/images/icon-book.svg");
const ICON_COPY: &str = include_str!("../../resources/assets/images/icon-copy.svg");
const ICON_MINUS_SQUARE_O: &str =
    include_str!("../../resources/assets/images/icon-minus-square-o.svg");
const ICON_MINUS_SQUARE: &str = include_str!("../../resources/assets/images/icon-minus-square.svg");
const ICON_PLUS_SQUARE_O: &str =
    include_str!("../../resources/assets/images/icon-plus-square-o.svg");
const ICON_PLUS_SQUARE: &str = include_str!("../../resources/assets/images/icon-plus-square.svg");
const SYMFONY_GHOST: &str = include_str!("../../resources/assets/images/symfony-ghost.svg");
const SYMFONY_LOGO: &str = include_str!("../../resources/assets/images/symfony-logo.svg");

/// A page being written.
struct Out(Vec<u8>);

impl Out {
    fn t(&mut self, text: &str) -> &mut Self {
        self.0.extend_from_slice(text.as_bytes());
        self
    }

    fn b(&mut self, bytes: &[u8]) -> &mut Self {
        self.0.extend_from_slice(bytes);
        self
    }

    /// `<?= $this->include($asset) ?>`: a file's content, trimmed.
    fn asset(&mut self, asset: &str) -> &mut Self {
        self.b(php::trim(asset.as_bytes()))
    }

    fn n(&mut self, number: impl std::fmt::Display) -> &mut Self {
        self.t(&format!("{number}"))
    }

    /// The include's result: its output, trimmed.
    fn done(&self) -> Vec<u8> {
        php::trim(&self.0).to_vec()
    }
}

/// `views/error.html.php`.
pub(crate) fn error(
    renderer: &HtmlErrorRenderer,
    status_text: &[u8],
    status_code: &[u8],
) -> Vec<u8> {
    let mut o = Out(Vec::new());
    o.t("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n    <meta charset=\"")
        .t(renderer.charset())
        .t("\" />\n    <meta name=\"robots\" content=\"noindex,nofollow,noarchive\" />\n    <title>An Error Occurred: ")
        .b(status_text)
        .t("</title>\n    <link rel=\"icon\" href=\"data:image/svg+xml,<svg xmlns=%22http://www.w3.org/2000/svg%22 viewBox=%220 0 128 128%22><text y=%221.2em%22 font-size=%2296%22>\u{274c}</text></svg>\" />\n    <style>")
        .asset(ERROR_CSS)
        .t("</style>\n</head>\n<body>\n<div class=\"container\">\n    <h1>Oops! An Error Occurred</h1>\n    <h2>The server returned a \"")
        .b(status_code)
        .t(" ")
        .b(status_text)
        .t("\".</h2>\n\n    <p>\n        Something is broken. Please let us know what you were doing when this error occurred.\n        We will fix it as soon as possible. Sorry for any inconvenience caused.\n    </p>\n</div>\n</body>\n</html>\n");
    o.done()
}

/// `views/exception_full.html.php`.
pub(crate) fn exception_full(c: &Context<'_>) -> Vec<u8> {
    // sprintf('%s (%d %s)', ...): the status code is the escaped digits.
    let code = std::str::from_utf8(&c.status_code)
        .ok()
        .and_then(|code| code.parse::<i64>().ok())
        .unwrap_or(0);
    let mut message = c.exception_message.clone();
    message.extend_from_slice(format!(" ({code} ").as_bytes());
    message.extend_from_slice(&c.status_text);
    message.push(b')');

    let mut o = Out(Vec::new());
    o.t("<!-- ")
        .b(&message)
        .t(" -->\n<!DOCTYPE html>\n<html lang=\"en\">\n    <head>\n        <meta charset=\"")
        .t(c.renderer.charset())
        .t("\" />\n        <meta name=\"robots\" content=\"noindex,nofollow\" />\n        <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\" />\n        <title>")
        .b(&message)
        .t("</title>\n        <link rel=\"icon\" type=\"image/png\" href=\"")
        .asset(FAVICON)
        .t("\" />\n        <style>")
        .asset(EXCEPTION_CSS)
        .t("</style>\n        <style>")
        .asset(EXCEPTION_FULL_CSS)
        .t("</style>\n    </head>\n    <body>\n        <script>\n            document.body.classList.add(\n                localStorage.getItem('symfony/profiler/theme') || (matchMedia('(prefers-color-scheme: dark)').matches ? 'theme-dark' : 'theme-light')\n            );\n        </script>\n\n        ");
    if let Some(version) = c.renderer.docs_version() {
        o.t("            <header>\n                <div class=\"container\">\n                    <h1 class=\"logo\">")
            .asset(SYMFONY_LOGO)
            .t(" Symfony Exception</h1>\n\n                    <div class=\"help-link\">\n                        <a href=\"https://symfony.com/doc/")
            .t(version)
            .t("/index.html\">\n                            <span class=\"icon\">")
            .asset(ICON_BOOK)
            .t("</span>\n                            <span class=\"hidden-xs-down\">Symfony</span> Docs\n                        </a>\n                    </div>\n                </div>\n            </header>\n        ");
    }
    o.t("\n        ")
        .b(&exception(c))
        .t("\n        <script>\n            ")
        .asset(EXCEPTION_JS)
        .t("        </script>\n    </body>\n</html>\n<!-- ")
        .b(&message)
        .t(" -->\n");
    o.done()
}

/// The symfony-ghost.svg.php include: the ghost, with the day's shape.
fn ghost() -> Vec<u8> {
    let svg = php::trim(SYMFONY_GHOST.as_bytes());
    let end = svg.len().saturating_sub(b"</svg>".len());
    let mut out = svg[..end].to_vec();
    out.extend_from_slice(HtmlErrorRenderer::add_element_to_ghost().as_bytes());
    out.extend_from_slice(&svg[end..]);
    out
}

/// `views/exception.html.php`.
pub(crate) fn exception(c: &Context<'_>) -> Vec<u8> {
    let exception = c.exception;
    let all_previous = exception.get_all_previous();
    let mut chain: Vec<&FlattenException> = vec![exception];
    chain.extend(all_previous.iter().map(AsRef::as_ref));
    let count = chain.len();
    let last = count - 1;
    let mut with_user_code = Vec::new();
    for (i, e) in chain.iter().enumerate() {
        for frame in e.get_trace() {
            let file = frame_bytes(frame, "file");
            if php::string_is_truthy(&file)
                && !contains(&file, b"/vendor/")
                && !contains(&file, b"/var/cache/")
                && i < last
            {
                with_user_code.push(i);
            }
        }
    }

    let mut o = Out(Vec::new());
    o.t("<div class=\"exception-summary ")
        .t(if php::string_is_truthy(&c.exception_message) {
            ""
        } else {
            "exception-without-message"
        })
        .t("\">\n    <div class=\"exception-metadata\">\n        <div class=\"container\">\n            <h2 class=\"exception-hierarchy\">\n                ");
    for (index, previous) in all_previous.iter().enumerate().rev() {
        o.t("                    <a href=\"#trace-box-")
            .n(index + 2)
            .t("\">")
            .b(&abbr_class(previous.get_class().as_bytes()))
            .t("</a>\n                    <span class=\"icon\">")
            .asset(CHEVRON_RIGHT)
            .t("</span>\n                ");
    }
    o.t("                <a href=\"#trace-box-1\">")
        .b(&abbr_class(exception.get_class().as_bytes()))
        .t("</a>\n            </h2>\n            <h2 class=\"exception-http\">\n                HTTP ")
        .b(&c.status_code)
        .t(" <small>")
        .b(&c.status_text)
        .t("</small>\n            </h2>\n        </div>\n    </div>\n    <div class=\"exception-message-wrapper\">\n        <div class=\"container\">\n            <h1 class=\"break-long-words exception-message")
        .t(if php::mb_strlen(&c.exception_message) > 180 {
            " long"
        } else {
            ""
        })
        .t("\">")
        .b(&c
            .renderer
            .format_file_from_text(&php::nl2br(&c.exception_message)))
        .t("</h1>\n\n            <div class=\"exception-illustration hidden-xs-down\">\n                ")
        .b(&ghost())
        .t("            </div>\n        </div>\n    </div>\n</div>\n\n<div class=\"container\">\n    <div class=\"sf-tabs\">\n        <div class=\"tab\">\n            ")
        .t("            <h3 class=\"tab-title\">\n                ");
    if count > 1 {
        o.t("                    Exceptions <span class=\"badge\">")
            .n(count)
            .t("</span>\n                ");
    } else {
        o.t("                    Exception\n                ");
    }
    o.t("            </h3>\n\n            <div class=\"tab-content\">\n                ");
    for (i, e) in chain.iter().enumerate() {
        let expand = with_user_code.contains(&i) || (with_user_code.is_empty() && i == 0);
        o.b(&traces(c.renderer, e, i + 1, expand));
    }
    o.t("            </div>\n        </div>\n\n        ")
        .t("\n        <div class=\"tab\">\n            <h3 class=\"tab-title\">\n                ");
    if count > 1 {
        o.t("                    Stack Traces <span class=\"badge\">")
            .n(count)
            .t("</span>\n                ");
    } else {
        o.t("                    Stack Trace\n                ");
    }
    o.t("            </h3>\n\n            <div class=\"tab-content\">\n                ");
    for (i, e) in chain.iter().enumerate() {
        o.b(&traces_text(c.renderer, e, i + 1, count));
    }
    o.t("            </div>\n        </div>\n\n        ");
    if php::string_is_truthy(c.current_content.as_bytes()) {
        o.t("        <div class=\"tab\">\n            <h3 class=\"tab-title\">Output content</h3>\n\n            <div class=\"tab-content\">\n                ")
            .b(c.current_content.as_bytes())
            .t("            </div>\n        </div>\n        ");
    }
    o.t("    </div>\n</div>\n");
    o.done()
}

/// `views/traces.html.php`.
fn traces(
    renderer: &HtmlErrorRenderer,
    exception: &FlattenException,
    index: usize,
    expand: bool,
) -> Vec<u8> {
    let full_class = exception.get_class().as_bytes();
    let separator = full_class
        .iter()
        .rposition(|&b| b == b'\\')
        .map_or(0, |p| p + 1);
    let (namespace, class) = full_class.split_at(separator);

    let mut o = Out(Vec::new());
    o.t("<div class=\"trace trace-as-html\" id=\"trace-box-")
        .n(index)
        .t("\">\n    <div class=\"trace-details\">\n        <div class=\"trace-head\">\n            <div class=\"sf-toggle\" data-toggle-selector=\"#trace-html-")
        .n(index)
        .t("\" data-toggle-initial=\"")
        .t(if expand { "display" } else { "" })
        .t("\">\n                <span class=\"icon icon-close\">")
        .asset(ICON_MINUS_SQUARE_O)
        .t("</span>\n                <span class=\"icon icon-open\">")
        .asset(ICON_PLUS_SQUARE_O)
        .t("</span>\n                ")
        .t("                ");
    if class.is_empty() {
        o.t("                    <br>\n                ");
    } else {
        o.t("                    <h3 class=\"trace-class\">\n                        ");
        if !namespace.is_empty() {
            o.t("                            <span class=\"trace-namespace\">")
                .b(namespace)
                .t("</span>\n                        ");
        }
        o.t("                        ")
            .b(class)
            .t("                    </h3>\n                ");
    }
    o.t("                ");
    if php::string_is_truthy(exception.get_message().as_bytes()) && index > 1 {
        o.t("                    <p class=\"break-long-words trace-message\">")
            .b(&renderer.escape(exception.get_message().as_bytes()))
            .t("</p>\n                ");
    }
    o.t("            </div>\n            ")
        .t("        </div>\n\n        <div id=\"trace-html-")
        .n(index)
        .t("\" class=\"sf-toggle-content\">\n        ");
    let mut is_first_user_code = true;
    for (i, frame) in exception.get_trace().iter().enumerate() {
        let file = frame_bytes(frame, "file");
        let is_vendor_trace = php::string_is_truthy(&file)
            && (contains(&file, b"/vendor/") || contains(&file, b"/var/cache/"));
        let display_code_snippet = is_first_user_code && !is_vendor_trace;
        if display_code_snippet {
            is_first_user_code = false;
        }
        let style = if is_vendor_trace {
            Style::Compact
        } else if display_code_snippet {
            Style::Expanded
        } else {
            Style::None
        };
        o.t("            <div class=\"trace-line ")
            .t(if is_vendor_trace {
                "trace-from-vendor"
            } else {
                ""
            })
            .t("\">\n                ")
            .b(&trace(renderer, index, i, frame, style))
            .t("            </div>\n            ");
    }
    o.t("        </div>\n    </div>\n</div>\n");
    o.done()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Compact,
    Expanded,
    None,
}

/// `views/trace.html.php`.
fn trace(
    renderer: &HtmlErrorRenderer,
    prefix: usize,
    i: usize,
    frame: &PhpArray,
    style: Style,
) -> Vec<u8> {
    let file = frame_bytes(frame, "file");
    let has_file = php::string_is_truthy(&file);
    let function = frame_bytes(frame, "function");
    let has_function = php::string_is_truthy(&function);
    let kind = frame_bytes(frame, "type");

    let mut o = Out(Vec::new());
    o.t("<div class=\"trace-line-header break-long-words ")
        .t(if has_file { "sf-toggle" } else { "" })
        .t("\" data-toggle-selector=\"#trace-html-")
        .n(prefix)
        .t("-")
        .n(i)
        .t("\" data-toggle-initial=\"")
        .t(if style == Style::Expanded {
            "display"
        } else {
            ""
        })
        .t("\">\n    ");
    if has_file {
        o.t("        <span class=\"icon icon-close\">")
            .asset(ICON_MINUS_SQUARE)
            .t("</span>\n        <span class=\"icon icon-open\">")
            .asset(ICON_PLUS_SQUARE)
            .t("</span>\n    ");
    }
    o.t("\n    ");
    if style != Style::Compact && has_function {
        o.t("        <span class=\"trace-class\">")
            .b(&abbr_class(&frame_bytes(frame, "class")))
            .t("</span>");
        if php::string_is_truthy(&kind) {
            o.t("<span class=\"trace-type\">").b(&kind).t("</span>");
        }
        o.t("<span class=\"trace-method\">")
            .b(&function)
            .t("</span>");
        if let Some(Value::Array(args)) = frame.get(&Key::from("args")) {
            o.t("<span class=\"trace-arguments\">(")
                .b(&renderer.format_args(args))
                .t(")</span>");
        }
        o.t("    ");
    }
    o.t("\n    ");
    if has_file {
        let line = frame_int(frame, "line");
        let line_number = if line == 0 { 1 } else { line };
        let file_link = renderer.file_link(&file, line_number);
        let at_line = format!(" at line {line_number}");
        let file_path = php::str_replace(
            &php::strip_tags(&renderer.format_file(&file, line_number)),
            at_line.as_bytes(),
            b"",
        );
        let parts: Vec<&[u8]> = file_path.split(|&b| b == b'/').collect();
        let (last, dirs) = parts
            .split_last()
            .map_or((&[][..], &[][..]), |(l, d)| (*l, d));
        o.t("        ")
            .t("        <span class=\"block trace-file-path\">\n            in\n            <a href=\"")
            .b(&file_link)
            .t("\">\n                ")
            .b(&dirs.join(&b'/'))
            .t("/")
            .t("<strong>")
            .b(last)
            .t("</strong>\n            </a>\n            ");
        if style == Style::Compact && has_function {
            o.t("                <span class=\"trace-type\">")
                .b(&kind)
                .t("</span>\n                <span class=\"trace-method\">")
                .b(&function)
                .t("</span>\n            ");
        }
        o.t("            (line ")
            .n(line_number)
            .t(")\n            <span class=\"icon icon-copy hidden\" data-clipboard-text=\"")
            .b(&file_path)
            .t(":")
            .n(line_number)
            .t("\">\n                ")
            .asset(ICON_COPY)
            .t("            </span>\n        </span>\n    ");
    }
    o.t("</div>\n");
    if has_file {
        // fileExcerpt() is not ported: the box is empty.
        o.t("    <div id=\"trace-html-")
            .n(prefix)
            .t("-")
            .n(i)
            .t("\" class=\"trace-code sf-toggle-content\">\n        ")
            .t("    </div>\n");
    }
    o.done()
}

/// `views/traces_text.html.php`.
fn traces_text(
    renderer: &HtmlErrorRenderer,
    exception: &FlattenException,
    index: usize,
    num_exceptions: usize,
) -> Vec<u8> {
    let class = exception.get_class().as_bytes();
    let short = class.rsplit(|&b| b == b'\\').next().unwrap_or_default();

    let mut o = Out(Vec::new());
    o.t("<table class=\"trace trace-as-text\">\n    <thead class=\"trace-head\">\n        <tr>\n            <th class=\"sf-toggle\" data-toggle-selector=\"#trace-text-")
        .n(index)
        .t("\" data-toggle-initial=\"")
        .t(if index == 1 { "display" } else { "" })
        .t("\">\n                <div class=\"trace-class\">\n                    ");
    if num_exceptions > 1 {
        o.t("                        <span class=\"text-muted\">[")
            .n(num_exceptions - index + 1)
            .t("/")
            .n(num_exceptions)
            .t("]</span>\n                    ");
    }
    o.t("                    ")
        .b(short)
        .t("                    <span class=\"icon icon-close\">")
        .asset(ICON_MINUS_SQUARE_O)
        .t("</span>\n                    <span class=\"icon icon-open\">")
        .asset(ICON_PLUS_SQUARE_O)
        .t("</span>\n                </div>\n            </th>\n        </tr>\n    </thead>\n\n    <tbody id=\"trace-text-")
        .n(index)
        .t("\">\n        <tr>\n            <td>\n                ");
    if !exception.get_trace().is_empty() {
        o.t("                <pre class=\"stacktrace\">\n")
            .b(&renderer.escape(class))
            .t(":\n");
        let message = exception.get_message().as_bytes();
        if php::string_is_truthy(message) {
            o.b(&renderer.escape(message)).t("\n");
        }
        for frame in exception.get_trace() {
            o.t("\n  ");
            let function = frame_bytes(frame, "function");
            let has_function = php::string_is_truthy(&function);
            if has_function {
                let mut call = b"at ".to_vec();
                call.extend(frame_bytes(frame, "class"));
                call.extend(frame_bytes(frame, "type"));
                call.extend_from_slice(&function);
                o.b(&renderer.escape(&call)).t("(");
                if let Some(Value::Array(args)) = frame.get(&Key::from("args")) {
                    o.b(&renderer.format_args_as_text(args));
                }
                o.t(")");
            }
            let file = frame_bytes(frame, "file");
            let line = frame_int(frame, "line");
            if php::string_is_truthy(&file) && line != 0 {
                let at_line = format!(" at line {line}");
                o.t(if has_function { "\n     (" } else { "at " })
                    .b(&php::str_replace(
                        &php::strip_tags(&renderer.format_file(&file, line)),
                        at_line.as_bytes(),
                        b"",
                    ))
                    .t(":")
                    .n(line)
                    .t(if has_function { ")" } else { "" });
            }
        }
        o.t("                </pre>\n                ");
    }
    o.t("            </td>\n        </tr>\n    </tbody>\n</table>\n");
    o.done()
}

/// A frame's string field (`null` is `''`).
fn frame_bytes(frame: &PhpArray, key: &str) -> Vec<u8> {
    match frame.get(&Key::from(key)) {
        Some(Value::String(s)) => s.as_bytes().to_vec(),
        Some(Value::Int(i)) => i.to_string().into_bytes(),
        _ => Vec::new(),
    }
}

/// A frame's line (`null` is 0).
fn frame_int(frame: &PhpArray, key: &str) -> i64 {
    match frame.get(&Key::from(key)) {
        Some(Value::Int(i)) => *i,
        Some(Value::String(s)) => std::str::from_utf8(s.as_bytes())
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0),
        _ => 0,
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

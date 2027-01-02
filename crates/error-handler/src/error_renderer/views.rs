//! Port of Symfony\Component\ErrorHandler\Resources\views\*.html.php: the
//! pages `HtmlErrorRenderer` includes, with their text as PHP outputs it
//! (a newline right after a closing `?>` is not output, and each included
//! file's output is trimmed). The assets they inline are upstream's files,
//! copied to `resources/assets/` (`symfony-ghost.svg` without its PHP
//! tag).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler Resources/views/error.html.php Resources/views/exception_full.html.php Resources/views/exception.html.php Resources/views/traces.html.php Resources/views/trace.html.php Resources/views/traces_text.html.php Resources/views/logs.html.php Resources/assets/images/symfony-ghost.svg.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `E_DEPRECATED`.
const E_DEPRECATED: i64 = 8192;
/// `E_USER_DEPRECATED`.
const E_USER_DEPRECATED: i64 = 16384;

use super::html_error_renderer::{
    ChainItem, Context, HtmlErrorRenderer, abbr_class, show_exception_properties,
};
use crate::exception::silenced_error_context::CLASS as SILENCED_ERROR_CONTEXT;
use crate::{Error, php};

pub(crate) const ERROR_CSS: &str = include_str!("../../resources/assets/css/error.css");
pub(crate) const EXCEPTION_CSS: &str = include_str!("../../resources/assets/css/exception.css");
pub(crate) const EXCEPTION_JS: &str = include_str!("../../resources/assets/js/exception.js");
const CHEVRON_RIGHT: &str = include_str!("../../resources/assets/images/chevron-right.svg");
const FAVICON: &str = include_str!("../../resources/assets/images/favicon.png.base64");
const ICON_BOOK: &str = include_str!("../../resources/assets/images/icon-book.svg");
const ICON_CHEVRONS_UP_DOWN: &str =
    include_str!("../../resources/assets/images/icon-chevrons-up-down.svg");
const ICON_COPY: &str = include_str!("../../resources/assets/images/icon-copy.svg");
const ICON_COPY_CHECK: &str = include_str!("../../resources/assets/images/icon-copy-check.svg");
const ICON_MAXIMIZE: &str = include_str!("../../resources/assets/images/icon-maximize.svg");
const ICON_MINIMIZE: &str = include_str!("../../resources/assets/images/icon-minimize.svg");
const ICON_SEARCH: &str = include_str!("../../resources/assets/images/icon-search.svg");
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

/// `null !== $nonce ? ' nonce="'.$this->escape($nonce).'"' : ''`.
fn nonce_attribute(o: &mut Out, r: &HtmlErrorRenderer, nonce: Option<&str>) {
    if let Some(nonce) = nonce {
        o.t(" nonce=\"").b(&r.escape(nonce.as_bytes())).t("\"");
    }
}

/// `views/error.html.php`.
pub(crate) fn error(
    r: &HtmlErrorRenderer,
    status_text: &[u8],
    status_code: &[u8],
    style_nonce: Option<&str>,
) -> Vec<u8> {
    let mut o = Out(Vec::new());
    o.t("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n    <meta charset=\"").t(r.charset()).t("\" />\n    <meta name=\"robots\" content=\"noindex,nofollow,noarchive\" />\n    <title>An Error Occurred: ").b(status_text).t("</title>\n    <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\" />\n    <link rel=\"icon\" href=\"data:image/svg+xml,<svg xmlns=%22http://www.w3.org/2000/svg%22 viewBox=%220 0 128 128%22><text y=%221.2em%22 font-size=%2296%22>\u{274c}</text></svg>\" />\n    <style");
    nonce_attribute(&mut o, r, style_nonce);
    o.t(">").asset(ERROR_CSS).t("</style>\n</head>\n<body>\n<div class=\"container\">\n    <h1>Oops! An Error Occurred</h1>\n    <h2>The server returned a \"").b(status_code).t(" ").b(status_text).t("\".</h2>\n\n    <p>\n        Something is broken. Please let us know what you were doing when this error occurred.\n        We will fix it as soon as possible. Sorry for any inconvenience caused.\n    </p>\n</div>\n</body>\n</html>\n");
    o.done()
}

/// `views/exception_full.html.php`.
pub(crate) fn exception_full(c: &Context<'_>) -> Result<Vec<u8>, Error> {
    let r = c.renderer;
    // sprintf('%s (%d %s)', ...): the status code is the escaped digits.
    let code = std::str::from_utf8(&c.status_code)
        .ok()
        .and_then(|code| code.parse::<i64>().ok())
        .unwrap_or(0);
    let mut message = c.exception_message.clone();
    message.extend_from_slice(format!(" ({code} ").as_bytes());
    message.extend_from_slice(&c.status_text);
    message.push(b')');
    let has_content = php::string_is_truthy(c.current_content.as_bytes());

    let mut o = Out(Vec::new());
    o.t("<!-- ").b(&message).t(" -->\n<!DOCTYPE html>\n<html lang=\"en\">\n    <head>\n        <meta charset=\"").t(r.charset()).t("\" />\n        <meta name=\"robots\" content=\"noindex,nofollow\" />\n        <meta name=\"referrer\" content=\"no-referrer\" />\n        <meta name=\"color-scheme\" content=\"light dark\" />\n        <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\" />\n        <title>").b(&message).t("</title>\n        <link rel=\"icon\" type=\"image/png\" href=\"").asset(FAVICON).t("\" />\n        <style");
    nonce_attribute(&mut o, r, c.style_nonce.as_deref());
    o.t(">")
        .asset(EXCEPTION_CSS)
        .t("</style>\n    </head>\n    <body>\n        <script");
    nonce_attribute(&mut o, r, c.script_nonce.as_deref());
    o.t(">\n            (function () {\n                var root = document.documentElement;\n                var query = matchMedia('(prefers-color-scheme: dark)');\n                var systemTheme = function () { return query.matches ? 'theme-dark' : 'theme-light'; };\n                var stored = function () { try { return localStorage.getItem('symfony/profiler/theme'); } catch (e) { return null; } };\n                var apply = function (theme) { root.classList.remove('theme-light', 'theme-dark'); root.classList.add(theme); };\n\n                // an explicit choice (shared with the profiler) wins; otherwise follow the OS\n                apply(stored() || systemTheme());\n\n                // keep following the OS in real time, unless the user made an explicit choice\n                query.addEventListener('change', function () { if (!stored()) { apply(systemTheme()); } });\n            })();\n        </script>\n\n        ");
    if let Some(version) = r.docs_version() {
        o.t("            <header>\n                <div class=\"container\">\n                    <div class=\"logo\">").asset(SYMFONY_LOGO).t(" <span>Symfony Exception</span></div>\n\n                    <div class=\"help-link\">\n                        <a href=\"https://symfony.com/doc/").t(version).t("/index.html\" rel=\"noreferrer noopener\" target=\"_blank\">\n                            ").asset(ICON_BOOK).t(" Docs\n                        </a>\n                    </div>\n                </div>\n            </header>\n        ");
    }
    o.t("\n        <main>\n            ")
        .b(&exception(c)?)
        .t("\n            ");
    if c.logger.is_some() || has_content {
        o.t("                <div class=\"container\">\n                    ");
        if let Some(logger) = c.logger {
            let logs = logger.get_logs();
            let errors = logger.count_errors();
            o.t("                        <h2>Logs");
            if errors != 0 {
                o.t(" <span class=\"h2-badge h2-badge-error\">")
                    .n(errors)
                    .t("</span>");
            }
            o.t("</h2>\n                        ");
            if logs.is_empty() {
                o.t("                            <p class=\"logs-empty\">No log messages.</p>\n                        ");
            } else {
                o.t("                            ")
                    .b(&self::logs(r, &logs))
                    .t("                        ");
            }
            o.t("                    ");
        }
        o.t("\n                    ");
        if has_content {
            o.t("                        <h2>Output content</h2>\n                        ")
                .b(c.current_content.as_bytes())
                .t("                    ");
        }
        o.t("                </div>\n            ");
    }
    o.t("\n            <div class=\"container\">\n                <div aria-hidden=\"true\" class=\"exc-ghost\">\n                    ").b(&ghost()).t("                </div>\n            </div>\n        </main>\n\n        <script");
    nonce_attribute(&mut o, r, c.script_nonce.as_deref());
    o.t(">\n            ")
        .asset(EXCEPTION_JS)
        .t("        </script>\n    </body>\n</html>\n<!-- ")
        .b(&message)
        .t(" -->\n");
    Ok(o.done())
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
#[expect(
    clippy::too_many_lines,
    reason = "one template, in the order upstream writes it"
)]
pub(crate) fn exception(c: &Context<'_>) -> Result<Vec<u8>, Error> {
    let r = c.renderer;
    let count = c.chain.len();

    let mut o = Out(Vec::new());
    o.t("\n<div class=\"container\">\n    <div class=\"exceptions-header\">\n        ");
    if count > 1 {
        o.t("            ");
        let collapse_chain = count >= 4;
        o.t("            <ol class=\"exception-chain\" aria-label=\"Exception chain\">\n                ");
        for (i, e) in c.chain.iter().enumerate() {
            let position = i + 1;
            let is_hidden = collapse_chain && 2 < position && position < count;
            let class = e.exception.get_class().as_bytes();
            let separator = class
                .iter()
                .rposition(|&b| b == b'\\')
                .map_or(0, |at| at + 1);
            let (namespace, short_class) = class.split_at(separator);
            let message = e.message.as_slice();
            o.t("                    <li class=\"exc-item ").t(if i == 0 { "is-expanded" } else { "" }).t(" ").t(if is_hidden { "exc-item-hidden" } else { "" }).t("\">\n                        <button type=\"button\" class=\"exc-summary\" data-exception-index=\"").n(i).t("\" aria-expanded=\"").t(if i == 0 { "true" } else { "false" }).t("\" aria-controls=\"exc-detail-").n(i).t("\">\n                            ");

            o.t(
                "                            <span class=\"exc-item-marker\" aria-hidden=\"true\">",
            )
            .n(position)
            .t("</span>\n                            <span class=\"exc-item-class\" title=\"")
            .b(&r.escape(class))
            .t("\">");
            if !namespace.is_empty() {
                o.t("<span class=\"exc-item-namespace\">")
                    .b(&r.escape(namespace))
                    .t("</span>");
            }
            o.t("<span class=\"exc-item-name\">")
                .b(&r.escape(short_class))
                .t("</span></span>\n                            ");
            if !message.is_empty() {
                o.t("                                <span class=\"exc-item-message\">")
                    .b(&r.escape(message))
                    .t("</span>\n                            ");
            }
            o.t("                        </button>\n                        <div id=\"exc-detail-").n(i).t("\" class=\"exc-detail\">\n                            <div class=\"exc-detail-inner\">\n                                ");
            if message.is_empty() {
                o.t("                                    ");
                o.t("                                    <div class=\"exc-message break-long-words\">").b(&r.escape(class)).t("</div>\n                                ");
            } else {
                o.t(
                    "                                    <div class=\"exc-message break-long-words",
                )
                .t(if php::mb_strlen(message) > 180 {
                    " exc-message-long"
                } else {
                    ""
                })
                .t("\">")
                .b(&r.format_file_from_text(&php::nl2br(&r.escape(message))))
                .t("</div>\n                                ");
            }
            o.t("                                ");
            if i == 0 {
                o.t("                                    <p class=\"exc-status\"><span class=\"exc-status-code\">HTTP ").b(&c.status_code).t("</span> ").b(&c.status_text).t("</p>\n                                ");
            }
            o.t("                            </div>\n                        </div>\n                    </li>\n                    ");
            if collapse_chain && position == 2 {
                o.t("                        <li class=\"exc-item-more\">\n                            <button type=\"button\" class=\"exc-more-btn\">\n                                <span class=\"exc-item-marker exc-item-marker-more\" aria-hidden=\"true\">&hellip;</span>\n                                Show ").n(count - 3).t(" more exception").t(if count - 3 > 1 { "s" } else { "" }).t("                            </button>\n                        </li>\n                    ");
            }
            o.t("                ");
        }
        o.t("            </ol>\n        ");
    } else {
        let class = c.exception.get_class().as_bytes();
        o.t("            <div class=\"exc-single\">\n                ");
        if c.exception_message.is_empty() {
            o.t("                    ");
            o.t("                    <div class=\"exc-message break-long-words\">")
                .b(&r.escape(class))
                .t("</div>\n                ");
        } else {
            o.t("                    <p class=\"exc-subtitle\">")
                .b(&abbr_class(class))
                .t("</p>\n                    <div class=\"exc-message break-long-words ")
                .t(if php::mb_strlen(&c.chain[0].message) > 180 {
                    "exc-message-long"
                } else {
                    ""
                })
                .t("\">")
                .b(&r.format_file_from_text(&php::nl2br(&c.exception_message)))
                .t("</div>\n                ");
        }
        o.t("                <p class=\"exc-status\"><span class=\"exc-status-code\">HTTP ")
            .b(&c.status_code)
            .t("</span> ")
            .b(&c.status_text)
            .t("</p>\n            </div>\n        ");
    }
    o.t("    </div>\n</div>\n\n<div class=\"container exception-content\">\n    ");
    for (i, e) in c.chain.iter().enumerate() {
        o.t("        <div class=\"exc-panel ")
            .t(if i == 0 { "is-active" } else { "" })
            .t("\" data-exception-index=\"")
            .n(i)
            .t("\">\n            ")
            .b(&traces(c, e, i + 1)?)
            .t("        </div>\n    ");
    }
    o.t("</div>\n\n");
    o.t("<p class=\"sr-only\" role=\"status\" data-announcer></p>\n");
    Ok(o.done())
}

/// Longer traces are reduced to the frames at each end.
const MAX_FRAMES: usize = 1000;
const MAX_EDGE_FRAMES: usize = 100;

/// `shortenTrace($trace)`: drops the middle of a long trace (e.g. an
/// infinite recursion), keeping the original keys.
fn shorten_trace(trace: &[PhpArray]) -> Vec<(usize, &PhpArray)> {
    let is_kept = |i: usize| {
        trace.len() <= MAX_FRAMES || i < MAX_EDGE_FRAMES || i >= trace.len() - MAX_EDGE_FRAMES
    };
    trace
        .iter()
        .enumerate()
        .filter(|&(i, _)| is_kept(i))
        .collect()
}

/// `views/traces.html.php`.
fn traces(c: &Context<'_>, e: &ChainItem<'_>, index: usize) -> Result<Vec<u8>, Error> {
    let r = c.renderer;
    let frames = shorten_trace(e.exception.get_trace());
    // Vendor frames (dependencies, the framework, the compiled cache and
    // calls without a file) are hidden behind a toggle.
    let is_vendor_frame: Vec<bool> = frames
        .iter()
        .map(|(_, frame)| r.is_vendor_trace_file(&frame_bytes(frame, "file")))
        .collect();
    // When every frame is a vendor frame, the first one is shown.
    let force_first_visible = !is_vendor_frame.contains(&false);
    let hidden_vendor_count = is_vendor_frame
        .iter()
        .enumerate()
        .filter(|&(i, &is_vendor)| is_vendor && !(force_first_visible && i == 0))
        .count();

    let mut o = Out(Vec::new());
    o.t("\n<div class=\"trace-header\">\n    <h2>Stack Trace</h2>\n    <div class=\"sf-tabs sf-tabs-sm trace-format-tabs\">\n        <div class=\"tab-navigation\" role=\"tablist\" aria-label=\"Stack trace format\">\n            <span class=\"tab-glider\" aria-hidden=\"true\"></span>\n            <button type=\"button\" class=\"tab-control\" role=\"tab\" id=\"trace-fmt-").n(index).t("-label\" aria-controls=\"trace-fmt-").n(index).t("\" aria-selected=\"true\">Formatted</button>\n            <button type=\"button\" class=\"tab-control\" role=\"tab\" id=\"trace-raw-").n(index).t("-label\" aria-controls=\"trace-raw-").n(index).t("\" aria-selected=\"false\" tabindex=\"-1\">Raw</button>\n        </div>\n    </div>\n    <button type=\"button\" class=\"copy-btn\" data-copy-text hidden>\n        <span class=\"icon\">").asset(ICON_COPY).t("</span>\n        <span class=\"copy-label\">Copy as text</span>\n    </button>\n</div>\n\n<div class=\"tab-panel\" id=\"trace-fmt-").n(index).t("\" role=\"tabpanel\" aria-labelledby=\"trace-fmt-").n(index).t("-label\">\n<div class=\"trace trace-as-html\" id=\"trace-box-").n(index).t("\">\n    <div class=\"trace-details\">\n        ");
    let mut is_first_user_code = true;
    let mut next_frame = 0;
    for (&(i, frame), &is_vendor) in frames.iter().zip(&is_vendor_frame) {
        if i != next_frame {
            o.t("            <div class=\"trace-line trace-line-header trace-file-path\">")
                .n(i - next_frame)
                .t(" frames omitted</div>\n            ");
        }
        next_frame = i + 1;
        let forced = force_first_visible && i == 0;
        let is_hidden = is_vendor && !forced;
        let display_code_snippet = (is_first_user_code && !is_vendor) || forced;
        if display_code_snippet {
            is_first_user_code = false;
        }
        let has_file = php::string_is_truthy(&frame_bytes(frame, "file"));
        o.t("            <div class=\"trace-line ")
            .t(if is_hidden { "trace-from-vendor" } else { "" })
            .t(" ");
        o.t(match (has_file, display_code_snippet) {
            (false, _) => "",
            (true, true) => "sf-toggle sf-toggle-on",
            (true, false) => "sf-toggle sf-toggle-off",
        })
        .t("\"");
        if has_file {
            o.t(" data-toggle-selector=\"#trace-html-")
                .n(index)
                .t("-")
                .n(i)
                .t("\" data-toggle-initial=\"")
                .t(if display_code_snippet { "display" } else { "" })
                .t("\"");
        }
        o.t(">\n                ")
            .b(&trace(r, index, i, frame, display_code_snippet))
            .t("            </div>\n            ");
    }
    o.t("        ");
    if hidden_vendor_count > 0 {
        let plural = if hidden_vendor_count > 1 { "s" } else { "" };
        o.t("            <button type=\"button\" class=\"trace-vendor-toggle\" aria-expanded=\"false\">\n                <span class=\"label-show\"><span class=\"trace-vendor-toggle-icon\">").asset(ICON_MAXIMIZE).t("</span>Show ").n(hidden_vendor_count).t(" vendor frame").t(plural).t("&hellip;</span>\n                <span class=\"label-hide\"><span class=\"trace-vendor-toggle-icon\">").asset(ICON_MINIMIZE).t("</span>Hide ").n(hidden_vendor_count).t(" vendor frame").t(plural).t("</span>\n            </button>\n        ");
    }
    o.t("    </div>\n</div>\n</div>\n\n<div class=\"tab-panel\" id=\"trace-raw-").n(index).t("\" role=\"tabpanel\" aria-labelledby=\"trace-raw-").n(index).t("-label\" hidden>\n    <div class=\"trace trace-as-html\">\n        <div class=\"trace-details trace-raw-card\">\n            <button type=\"button\" class=\"trace-raw-copy hidden\" aria-label=\"Copy stack trace\">\n                <span class=\"icon-copy-default\">").asset(ICON_COPY).t("</span>\n                <span class=\"icon-copy-success\">").asset(ICON_COPY_CHECK).t("</span>\n            </button>\n            <div class=\"trace-raw\">").b(&traces_text(r, e)).t("</div>\n        </div>\n    </div>\n</div>\n\n");
    if let Some(data) = e
        .exception
        .get_data_representation()
        .filter(|data| !data.properties.is_empty() && show_exception_properties(e.exception, data))
    {
        o.t("    <details class=\"exception-properties-wrapper\"");
        o.t(if r.is_vendor_trace_file(data.class_file.as_bytes()) { "" } else { " open" }).t(">\n        <summary class=\"exception-properties-summary\">\n            Exception properties <span class=\"h2-badge\">").n(data.properties.len()).t("</span>\n            <span class=\"exception-properties-chevron\">").asset(CHEVRON_RIGHT).t("</span>\n        </summary>\n        <div class=\"exception-properties\">\n            ").b(&r.dump_exception_properties(&data.properties, c)?).t("        </div>\n    </details>\n");
    }
    Ok(o.done())
}

/// `views/trace.html.php`.
fn trace(
    r: &HtmlErrorRenderer,
    prefix: usize,
    i: usize,
    frame: &PhpArray,
    display_code_snippet: bool,
) -> Vec<u8> {
    let file = frame_bytes(frame, "file");
    let has_file = php::string_is_truthy(&file);
    let line = frame_int(frame, "line");
    let function = frame_bytes(frame, "function");
    let kind = frame_bytes(frame, "type");

    let mut o = Out(Vec::new());
    o.t("<div class=\"trace-line-header break-long-words\">\n    ");
    if php::string_is_truthy(&function) {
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
                .b(&r.format_args(args, true))
                .t(")</span>");
        }
        o.t("    ");
    }
    o.t("\n    ");
    if has_file {
        o.t("        ");
        let line_number = if line == 0 { 1 } else { line };
        let file_link = r.file_link(&file, line_number);
        let at_line = format!(" at line {line_number}");
        let file_path = php::str_replace(
            &php::strip_tags(&r.format_file(&file, line_number)),
            at_line.as_bytes(),
            b"",
        );
        let name = file_path
            .iter()
            .rposition(|&b| b == b'/')
            .map_or(0, |at| at + 1);
        let (directory, file_name) = file_path.split_at(name);
        let directory = directory.strip_suffix(b"/").unwrap_or(directory);
        o.t("        <span class=\"trace-file-path\">\n            in\n            <a href=\"").b(&file_link).t("\">\n                ").b(directory).t("/").t("<strong>").b(file_name).t("</strong>\n            </a>\n            (line ").n(line_number).t(")\n            <button type=\"button\" class=\"icon icon-copy hidden\" aria-label=\"Copy file path\" data-clipboard-text=\"").b(&file_path).t(":").n(line_number).t("\">\n                <span class=\"icon-copy-default\">").asset(ICON_COPY).t("</span>\n                <span class=\"icon-copy-success\">").asset(ICON_COPY_CHECK).t("</span>\n            </button>\n        </span>\n    ");
    }
    o.t("</div>\n");
    if has_file {
        o.t("    <div id=\"trace-html-")
            .n(prefix)
            .t("-")
            .n(i)
            .t("\" class=\"trace-code sf-toggle-content ")
            .t(if display_code_snippet {
                "sf-toggle-visible"
            } else {
                "sf-toggle-hidden"
            })
            .t("\">\n        <div class=\"trace-code-inner\">")
            .b(&HtmlErrorRenderer::file_excerpt(&file, line, 5))
            .t("</div>\n    </div>\n");
    }
    o.done()
}

/// `views/traces_text.html.php`.
fn traces_text(r: &HtmlErrorRenderer, e: &ChainItem<'_>) -> Vec<u8> {
    let mut o = Out(Vec::new());
    if !e.exception.get_trace().is_empty() {
        o.t("<pre class=\"stacktrace\">\n");
        stack_trace(&mut o, r, e);
        o.t("</pre>\n");
    }
    o.done()
}

/// The text of the `<pre>` of `views/traces_text.html.php`.
fn stack_trace(o: &mut Out, r: &HtmlErrorRenderer, e: &ChainItem<'_>) {
    o.b(&r.escape(e.exception.get_class().as_bytes())).t(":\n");
    if php::string_is_truthy(&e.message) {
        o.b(&r.escape(&e.message)).t("\n");
    }
    let mut next_frame = 0;
    for (i, frame) in shorten_trace(e.exception.get_trace()) {
        if i != next_frame {
            o.t("\n  ... ").n(i - next_frame).t(" frames omitted ...");
        }
        next_frame = i + 1;
        o.t("\n  ");
        let function = frame_bytes(frame, "function");
        let has_function = php::string_is_truthy(&function);
        if has_function {
            let mut call = b"at ".to_vec();
            call.extend(frame_bytes(frame, "class"));
            call.extend(frame_bytes(frame, "type"));
            call.extend_from_slice(&function);
            o.b(&r.escape(&call)).t("(");
            if let Some(Value::Array(args)) = frame.get(&Key::from("args")) {
                o.b(&r.format_args_as_text(args));
            }
            o.t(")");
        }
        let file = frame_bytes(frame, "file");
        let line = frame_int(frame, "line");
        if php::string_is_truthy(&file) && line != 0 {
            let at_line = format!(" at line {line}");
            o.t(if has_function { "\n     (" } else { "at " })
                .b(&php::str_replace(
                    &php::strip_tags(&r.format_file(&file, line)),
                    at_line.as_bytes(),
                    b"",
                ))
                .t(":")
                .n(line)
                .t(if has_function { ")" } else { "" });
        }
    }
}

/// A record of the logs, as `views/logs.html.php` reads it.
struct Log {
    timestamp: i64,
    timestamp_rfc3339: Option<Vec<u8>>,
    message: Vec<u8>,
    priority: i64,
    priority_name: Vec<u8>,
    channel: Vec<u8>,
    context: PhpArray,
}

impl Log {
    fn new(log: &PhpArray) -> Self {
        let field = |name: &str| log.get(&Key::from(name)).cloned().unwrap_or(Value::Null);
        let bytes = |name: &str| {
            php2rs_compatibility_tools::value::ops::to_string(&field(name))
                .map_or_else(|_| Vec::new(), |text| text.as_bytes().to_vec())
        };
        let int = |name: &str| match field(name) {
            Value::Int(i) => i,
            #[expect(
                clippy::cast_possible_truncation,
                reason = "PHP's (int) of a float timestamp or priority"
            )]
            Value::Float(f) => f as i64,
            other => php2rs_compatibility_tools::value::ops::to_string(&other)
                .ok()
                .and_then(|text| {
                    std::str::from_utf8(text.as_bytes())
                        .ok()?
                        .trim()
                        .parse()
                        .ok()
                })
                .unwrap_or(0),
        };
        Self {
            timestamp: int("timestamp"),
            timestamp_rfc3339: (!field("timestamp_rfc3339").is_null())
                .then(|| bytes("timestamp_rfc3339")),
            message: bytes("message"),
            priority: int("priority"),
            priority_name: bytes("priorityName"),
            channel: bytes("channel"),
            context: match field("context") {
                Value::Array(context) => context,
                _ => PhpArray::new(),
            },
        }
    }
}

/// `views/logs.html.php`.
fn logs(r: &HtmlErrorRenderer, logs: &[PhpArray]) -> Vec<u8> {
    let channel_is_defined = logs
        .first()
        .and_then(|log| log.get(&Key::from("channel")))
        .is_some_and(|channel| !matches!(channel, Value::Null));
    let logs: Vec<Log> = logs.iter().map(Log::new).collect();

    // The levels (highest severity first) and channels (alphabetical) of
    // the column filters.
    let mut priorities: Vec<(Vec<u8>, i64)> = Vec::new();
    let mut channels: Vec<Vec<u8>> = Vec::new();
    for log in &logs {
        match priorities
            .iter_mut()
            .find(|(name, _)| *name == log.priority_name)
        {
            Some((_, priority)) => *priority = log.priority,
            None => priorities.push((log.priority_name.clone(), log.priority)),
        }
        if channel_is_defined && !channels.contains(&log.channel) {
            channels.push(log.channel.clone());
        }
    }
    priorities.sort_by_key(|(_, priority)| std::cmp::Reverse(*priority));
    let levels: Vec<Vec<u8>> = priorities.into_iter().map(|(name, _)| name).collect();
    channels.sort();

    let mut o = Out(Vec::new());
    o.t("<div class=\"logs ").t(if channel_is_defined { "logs-has-channel" } else { "" }).t("\" data-logs>\n    <div class=\"logs-head\">\n        <span class=\"logs-col logs-col-time\">Time</span>\n        <div class=\"logs-col logs-col-level\">");
    log_filter(&mut o, r, "level", "Level", &levels);
    o.t("</div>\n        ");
    if channel_is_defined {
        o.t("<div class=\"logs-col logs-col-channel\">");
        log_filter(&mut o, r, "channel", "Channel", &channels);
        o.t("</div>");
    }
    o.t("        <div class=\"logs-col logs-head-message\">\n            <span>Message</span>\n            ");
    if logs.len() > 1 {
        o.t("            <div class=\"logs-actions\">\n                <button type=\"button\" class=\"logs-expand-all\" aria-expanded=\"false\">\n                    <span class=\"label-show\"><span class=\"logs-expand-icon\">").asset(ICON_MAXIMIZE).t("</span>Expand all</span>\n                    <span class=\"label-hide\"><span class=\"logs-expand-icon\">").asset(ICON_MINIMIZE).t("</span>Collapse all</span>\n                </button>\n                <label class=\"logs-search-box\">\n                    <span class=\"logs-search-icon\">").asset(ICON_SEARCH).t("</span>\n                    <input type=\"search\" class=\"logs-search\" placeholder=\"Search logs&hellip;\" aria-label=\"Search messages and context\" autocomplete=\"off\" spellcheck=\"false\">\n                </label>\n            </div>\n            ");
    }
    o.t("        </div>\n    </div>\n\n    <div class=\"logs-list\">\n        ");
    let mut log_index = 0;
    for log in logs {
        let summary_id = (!log.context.is_empty()).then(|| {
            log_index += 1;
            log_index - 1
        });
        log_line(&mut o, r, &log, summary_id, channel_is_defined);
    }

    o.t("        <p class=\"logs-empty\" hidden>No logs match your search criteria.</p>\n    </div>\n</div>\n");
    o.done()
}

/// `$renderLogFilter($name, $label, $values)`: a column header, with a
/// filter when there is more than one value.
fn log_filter(o: &mut Out, r: &HtmlErrorRenderer, name: &str, label: &str, values: &[Vec<u8>]) {
    if values.len() < 2 {
        o.b(&r.escape(label.as_bytes()));
        return;
    }
    o.t("    <div class=\"logs-filter\" data-filter=\"").t(name).t("\">\n        <button type=\"button\" class=\"logs-filter-trigger\" aria-expanded=\"false\">").b(&r.escape(label.as_bytes())).t(" <span class=\"logs-filter-icon\">").asset(ICON_CHEVRONS_UP_DOWN).t("</span></button>\n        <div class=\"logs-filter-menu\" role=\"group\" aria-label=\"Filter by ").b(&r.escape(label.as_bytes())).t("\" hidden>\n            <div class=\"logs-filter-options\">\n                ");
    for value in values {
        let value = r.escape(value);
        o.t("                    <label class=\"logs-filter-option\"><input type=\"checkbox\" value=\"").b(&value).t("\" checked><span>").b(&value).t("</span></label>\n                ");
    }
    o.t("            </div>\n            <button type=\"button\" class=\"logs-filter-all\">Select none</button>\n        </div>\n    </div>\n");
}

/// One record of `views/logs.html.php`. A record with a context can be
/// expanded, and has a `summary_id`.
fn log_line(
    o: &mut Out,
    r: &HtmlErrorRenderer,
    log: &Log,
    summary_id: Option<usize>,
    channel_is_defined: bool,
) {
    let status = log_status(log.priority, &log.context);
    let has_detail = summary_id.is_some();
    // Error logs are expanded, so that the context of the failure shows.
    let expanded = has_detail && status == "error";
    let tag = if has_detail { "button" } else { "div" };
    let priority_name = r.escape(&log.priority_name);
    let channel = r.escape(&log.channel);
    let date =
        php2rs_compatibility_tools::date::DateTimeImmutable::now().set_timestamp(log.timestamp);
    let time = log
        .timestamp_rfc3339
        .clone()
        .unwrap_or_else(|| date.format("Y-m-d\\TH:i:s.vP").into_bytes());
    o.t("            <div class=\"log-line status-")
        .t(status)
        .t(if has_detail { " has-detail" } else { "" })
        .t(if expanded { " is-expanded" } else { "" })
        .t("\"")
        .t(if expanded {
            " data-default-expanded=\"1\""
        } else {
            ""
        })
        .t(" data-level=\"")
        .b(&priority_name)
        .t("\"");
    if channel_is_defined {
        o.t(" data-channel=\"").b(&channel).t("\"");
    }
    o.t(" data-time=\"")
        .b(&r.escape(&time))
        .t("\">\n                <")
        .t(tag)
        .t(" class=\"log-summary\"");
    if let Some(id) = summary_id {
        o.t(" type=\"button\" aria-expanded=\"")
            .t(if expanded { "true" } else { "false" })
            .t("\" aria-labelledby=\"")
            .t(&format!("log-{id}-time log-{id}-level "));
        if channel_is_defined {
            o.t(&format!("log-{id}-channel "));
        }
        o.t(&format!("log-{id}-message\""));
    }
    o.t(">\n                    <span class=\"log-time\"");
    if let Some(id) = summary_id {
        o.t(" id=\"log-").n(id).t("-time\"");
    }
    o.t(">")
        .t(&date.format("H:i:s"))
        .t("</span>\n                    <span class=\"log-level log-level-")
        .t(status)
        .t("\"");
    if let Some(id) = summary_id {
        o.t(" id=\"log-").n(id).t("-level\"");
    }
    o.t(">")
        .b(&priority_name)
        .t("</span>\n                    ");
    if channel_is_defined {
        o.t("<span class=\"log-channel\"");
        if let Some(id) = summary_id {
            o.t(" id=\"log-").n(id).t("-channel\"");
        }
        o.t(">").b(&channel).t("</span>");
    }
    o.t("                    <span class=\"log-message break-long-words\"");
    if let Some(id) = summary_id {
        o.t(" id=\"log-").n(id).t("-message\"");
    }
    o.t(">")
        .b(&r.format_log_message(&log.message, &log.context))
        .t("</span>\n                    <span class=\"log-chevron\">");
    if has_detail {
        o.asset(CHEVRON_RIGHT);
    }
    o.t("</span>\n                </")
        .t(tag)
        .t(">\n                ");
    if has_detail {
        o.t("                <div class=\"log-detail\">\n                    <div class=\"log-detail-inner\">\n                        <pre class=\"log-json\">").b(&r.format_log_context(&log.context)).t("</pre>\n                    </div>\n                </div>\n                ");
    }
    o.t("            </div>\n        ");
}

/// A record's status class: by priority, and `warning` for a
/// deprecation's context exception.
fn log_status(priority: i64, context: &PhpArray) -> &'static str {
    if priority >= 400 {
        "error"
    } else if priority >= 300 {
        "warning"
    } else {
        let severity = match context.get(&Key::from("exception")) {
            Some(Value::Object(exception))
                if is_a(&**exception, "ErrorException")
                    || is_a(&**exception, SILENCED_ERROR_CONTEXT) =>
            {
                // `getSeverity()`, or an `\ErrorException`'s
                // `$severity` property where the object has no methods.
                match exception.call_method("getSeverity", &[]) {
                    Some(Ok(Value::Int(severity))) => severity,
                    _ => match exception
                        .properties()
                        .get(&Key::from_bytes(b"\0*\0severity"))
                    {
                        Some(Value::Int(severity)) => *severity,
                        _ => 0,
                    },
                }
            }
            _ => 0,
        };
        if severity == E_DEPRECATED || severity == E_USER_DEPRECATED {
            "warning"
        } else {
            "normal"
        }
    }
}

/// `$object instanceof $class`: its own class, or a parent or interface.
fn is_a(object: &dyn php2rs_compatibility_tools::value::value::PhpObject, class: &str) -> bool {
    object.class().eq_ignore_ascii_case(class) || object.instance_of(class)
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

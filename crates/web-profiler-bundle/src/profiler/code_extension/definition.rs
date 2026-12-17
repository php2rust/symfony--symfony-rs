//! What the compiler sees of `CodeExtension`: its class and its filters.
//! `build.rs` compiles templates with it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Profiler/CodeExtension.php

use twig::TwigCallable;
use twig::node::Attr;
use twig::util::callable_arguments::Parameter;

/// `Symfony\Bundle\WebProfilerBundle\Profiler\CodeExtension`.
pub const CLASS: &str = "Symfony\\Bundle\\WebProfilerBundle\\Profiler\\CodeExtension";

const PATH: &str = "::symfony_web_profiler_bundle::profiler::code_extension::";

/// The PHP callable of a filter: `CodeExtension::{method}`.
fn callable(method: &str) -> String {
    format!("{CLASS}::{method}")
}

fn filter(name: &str, method: &str, function: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::filter(name, Some(&callable(method)))
        .rust(&format!("{PATH}{function}"), parameters)
}

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    let file_line = || vec![Parameter::required("file"), Parameter::required("line")];
    vec![
        filter(
            "abbr_class",
            "abbrClass",
            "abbr_class",
            vec![Parameter::required("class")],
        )
        .safe(&["html"])
        .pre_escape("html"),
        filter(
            "abbr_method",
            "abbrMethod",
            "abbr_method",
            vec![Parameter::required("method")],
        )
        .safe(&["html"])
        .pre_escape("html"),
        filter(
            "format_args",
            "formatArgs",
            "format_args",
            vec![Parameter::required("args")],
        )
        .safe(&["html"]),
        filter(
            "format_args_as_text",
            "formatArgsAsText",
            "format_args_as_text",
            vec![Parameter::required("args")],
        ),
        filter(
            "file_excerpt",
            "fileExcerpt",
            "file_excerpt",
            vec![
                Parameter::required("file"),
                Parameter::required("line"),
                Parameter::with_default("srcContext", Attr::Int(3)),
            ],
        )
        .safe(&["html"]),
        filter(
            "format_file",
            "formatFile",
            "format_file",
            vec![
                Parameter::required("file"),
                Parameter::required("line"),
                Parameter::optional_null("text"),
            ],
        )
        .safe(&["html"]),
        filter(
            "format_file_from_text",
            "formatFileFromText",
            "format_file_from_text",
            vec![Parameter::required("text")],
        )
        .safe(&["html"]),
        filter(
            "format_log_message",
            "formatLogMessage",
            "format_log_message",
            vec![
                Parameter::required("message"),
                Parameter::required("context"),
            ],
        )
        .safe(&["html"]),
        filter("file_link", "getFileLink", "file_link", file_line()),
        filter(
            "file_relative",
            "getFileRelative",
            "file_relative",
            vec![Parameter::required("file")],
        ),
    ]
}

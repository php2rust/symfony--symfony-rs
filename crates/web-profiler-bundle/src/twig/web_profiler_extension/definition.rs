//! What the compiler sees of the Twig `WebProfilerExtension`: its class
//! and its functions. `build.rs` compiles the bundle's views with it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Twig/WebProfilerExtension.php

use twig::TwigCallable;
use twig::node::Attr;
use twig::util::callable_arguments::Parameter;

/// `Symfony\Bundle\WebProfilerBundle\Twig\WebProfilerExtension`.
pub const CLASS: &str = "Symfony\\Bundle\\WebProfilerBundle\\Twig\\WebProfilerExtension";

const PATH: &str = "::symfony_web_profiler_bundle::twig::web_profiler_extension::";

fn function(name: &str, method: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::function(name, Some(&format!("{CLASS}::{method}")))
        .rust(&format!("{PATH}{name}"), parameters)
}

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![
        TwigCallable::filter(
            "profiler_format_bytes",
            Some(&format!("{CLASS}::formatBytes")),
        )
        .rust(
            &format!("{PATH}profiler_format_bytes"),
            vec![Parameter::required("bytes")],
        ),
    ]
}

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        function(
            "profiler_dump",
            "dumpData",
            vec![
                Parameter::required("env"),
                Parameter::required("data"),
                Parameter::with_default("maxDepth", Attr::Int(0)),
            ],
        )
        .safe(&["html"])
        .needs_environment(),
        function(
            "profiler_dump_log",
            "dumpLog",
            vec![
                Parameter::required("env"),
                Parameter::required("message"),
                Parameter::optional_null("context"),
            ],
        )
        .safe(&["html"])
        .needs_environment(),
        function(
            "profiler_mailer_body",
            "mailerBody",
            vec![Parameter::required("part")],
        ),
        function(
            "profiler_mailer_body_part",
            "mailerBodyPart",
            vec![Parameter::required("message")],
        ),
        function(
            "profiler_mailer_as_string",
            "mailerAsString",
            vec![Parameter::required("message")],
        ),
    ]
}

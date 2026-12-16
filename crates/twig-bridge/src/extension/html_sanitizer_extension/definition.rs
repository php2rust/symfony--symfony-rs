//! What the compiler sees of `HtmlSanitizerExtension`: its class and the
//! `sanitize_html` filter. `build.rs` compiles templates with it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/HtmlSanitizerExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `Symfony\Bridge\Twig\Extension\HtmlSanitizerExtension`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\HtmlSanitizerExtension";

/// The PHP callable of the `sanitize_html` filter.
pub const SANITIZE: &str = "Symfony\\Bridge\\Twig\\Extension\\HtmlSanitizerExtension::sanitize";

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![
        TwigCallable::filter("sanitize_html", Some(SANITIZE))
            .rust(
                "::symfony_twig_bridge::extension::html_sanitizer_extension::sanitize_html",
                vec![
                    Parameter::required("html"),
                    Parameter::optional_null("sanitizer"),
                ],
            )
            .safe(&["html"]),
    ]
}

//! The callables of `HttpFoundationExtension`, as the Twig compiler sees them (also
//! compiled by `build.rs`).
//!
//! Upstream: symfony/twig-bridge Extension/HttpFoundationExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `HttpFoundationExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension";

/// The callable of the `sign_url` filter.
pub const SIGN_URL: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::signUrl";

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "absolute_url",
            Some("Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::generateAbsoluteUrl"),
        )
        .rust(
            "::symfony_twig_bridge::extension::http_foundation_extension::absolute_url",
            vec![Parameter::required("path")],
        ),
        TwigCallable::function(
            "relative_path",
            Some("Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::generateRelativePath"),
        )
        .rust(
            "::symfony_twig_bridge::extension::http_foundation_extension::relative_path",
            vec![Parameter::required("path")],
        ),
    ]
}

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![TwigCallable::filter("sign_url", Some(SIGN_URL)).rust(
        "::symfony_twig_bridge::extension::http_foundation_extension::sign_url",
        vec![
            Parameter::required("url"),
            Parameter::optional_null("expiration"),
        ],
    )]
}

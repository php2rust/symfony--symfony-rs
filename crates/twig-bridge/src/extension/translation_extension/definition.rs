//! The compile-time part of
//! Symfony\Bridge\Twig\Extension\TranslationExtension: its `trans`
//! filter and `t()` function as the Twig compiler sees them.
//!
//! This file uses only `twig`, so the build script that compiles the
//! form themes (`build.rs`) uses it too.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/TranslationExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `TranslationExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension";

/// The callable of the `trans` filter.
pub const TRANS: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension::trans";

/// The callable of the `t()` function.
pub const CREATE_TRANSLATABLE: &str =
    "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension::createTranslatable";

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![TwigCallable::function("t", Some(CREATE_TRANSLATABLE)).rust(
        "::symfony_twig_bridge::extension::translation_extension::t",
        vec![
            Parameter::required("message"),
            Parameter::array_default("parameters"),
            Parameter::optional_null("domain"),
        ],
    )]
}

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![TwigCallable::filter("trans", Some(TRANS)).rust(
        "::symfony_twig_bridge::extension::translation_extension::trans",
        vec![
            Parameter::required("message"),
            Parameter::array_default("arguments"),
            Parameter::optional_null("domain"),
            Parameter::optional_null("locale"),
            Parameter::optional_null("count"),
        ],
    )]
}

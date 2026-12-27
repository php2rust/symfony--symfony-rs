//! The callables of `LogoutUrlExtension`, as the Twig compiler sees them (also
//! compiled by `build.rs`).
//!
//! Upstream: symfony/twig-bridge Extension/LogoutUrlExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `LogoutUrlExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension";

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "logout_url",
            Some("Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutUrl"),
        )
        .rust(
            "::symfony_twig_bridge::extension::logout_url_extension::logout_url",
            vec![Parameter::optional_null("key")],
        ),
        TwigCallable::function(
            "logout_path",
            Some("Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutPath"),
        )
        .rust(
            "::symfony_twig_bridge::extension::logout_url_extension::logout_path",
            vec![Parameter::optional_null("key")],
        ),
        TwigCallable::function(
            "logout_form",
            Some("Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutForm"),
        )
        .rust(
            "::symfony_twig_bridge::extension::logout_url_extension::logout_form",
            vec![Parameter::optional_null("key")],
        ),
        TwigCallable::function(
            "logout_button",
            Some("Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::renderLogoutButton"),
        )
        .rust(
            "::symfony_twig_bridge::extension::logout_url_extension::logout_button",
            vec![
                Parameter::required("env"),
                Parameter::with_default("label", twig::Attr::Str(b"Log out".to_vec())),
                Parameter::optional_null("key"),
                Parameter::array_default("attr"),
                Parameter::array_default("formAttr"),
            ],
        )
        .needs_environment()
        .safe(&["html"]),
    ]
}

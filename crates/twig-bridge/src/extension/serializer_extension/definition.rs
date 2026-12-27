//! The callables of `SerializerExtension`, as the Twig compiler sees them (also
//! compiled by `build.rs`).
//!
//! Upstream: symfony/twig-bridge Extension/SerializerExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `SerializerExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\SerializerExtension";

const SERIALIZE: &str = "[Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime, serialize]";

const NORMALIZE: &str = "[Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime, normalize]";

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![
        TwigCallable::filter("normalize", Some(NORMALIZE)).rust(
            "::symfony_twig_bridge::extension::serializer_extension::normalize",
            vec![
                Parameter::required("data"),
                Parameter::optional_null("format"),
                Parameter::array_default("context"),
            ],
        ),
        TwigCallable::filter("serialize", Some(SERIALIZE)).rust(
            "::symfony_twig_bridge::extension::serializer_extension::serialize",
            vec![
                Parameter::required("data"),
                Parameter::with_default("format", twig::Attr::Str(b"json".to_vec())),
                Parameter::array_default("context"),
            ],
        ),
    ]
}

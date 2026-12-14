//! Port of symfony/json-streamer ValueTransformer/ValueTransformerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer ValueTransformer/ValueTransformerInterface.php

use std::sync::Once;

use crate::transformer::PropertyValueTransformerInterface;

/// `ValueTransformerInterface` (deprecated since 8.1).
pub trait ValueTransformerInterface: PropertyValueTransformerInterface {}

/// The deprecation PHP triggers when the interface is loaded.
pub(crate) fn deprecated() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/json-streamer",
            b"8.1",
            b"The \"Symfony\\Component\\JsonStreamer\\ValueTransformer\\ValueTransformerInterface\" interface is deprecated, use \"Symfony\\Component\\JsonStreamer\\Transformer\\PropertyValueTransformerInterface\" instead.",
        );
    });
}

/// The deprecation of a date class loaded (`$class`).
pub(crate) fn class_deprecated(once: &Once, class: &str) {
    once.call_once(|| {
        deprecated();
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/json-streamer",
            b"8.1",
            format!(
                "The \"Symfony\\Component\\JsonStreamer\\ValueTransformer\\{class}\" class is deprecated. Date times will be transformed thanks to \"Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer\" instead."
            )
            .as_bytes(),
        );
    });
}

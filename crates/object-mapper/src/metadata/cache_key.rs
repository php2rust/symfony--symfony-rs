//! Port of
//! Symfony\Component\ObjectMapper\Metadata\CacheKeyTrait.php:
//! the name of a class in a cache key.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/CacheKeyTrait.php

/// `encodeClass($class)`.
pub(crate) fn encode_class(class: &str) -> String {
    let class = class.replace('\\', "_");
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
        class.as_bytes(),
    ))
    .into_owned()
}

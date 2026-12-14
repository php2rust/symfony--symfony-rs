//! Port of Symfony\Component\ObjectMapper\TransformCallableInterface.php:
//! a service used by `Map::transform`, invoked with the value, the source
//! and the target (`__invoke(mixed $value, object $source, ?object
//! $target): mixed`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper TransformCallableInterface.php

/// `Symfony\Component\ObjectMapper\TransformCallableInterface`.
pub const INTERFACE: &str = "Symfony\\Component\\ObjectMapper\\TransformCallableInterface";

//! Port of
//! Symfony\Component\ObjectMapper\MappingAwareTransformCallableInterface.php:
//! a transform that receives the `#[Map]` attribute it is applied for as a
//! fourth argument (`__invoke(mixed $value, object $source, ?object
//! $target, ?Map $mapping = null): mixed`). When a property is mapped, the
//! source and the target of the mapping are the names of the two
//! properties, wherever the attribute is declared.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper MappingAwareTransformCallableInterface.php

/// `Symfony\Component\ObjectMapper\MappingAwareTransformCallableInterface`.
pub const INTERFACE: &str =
    "Symfony\\Component\\ObjectMapper\\MappingAwareTransformCallableInterface";

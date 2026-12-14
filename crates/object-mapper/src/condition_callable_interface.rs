//! Port of Symfony\Component\ObjectMapper\ConditionCallableInterface.php:
//! a service used by `Map::if`, invoked with the value, the source and the
//! target (`__invoke(mixed $value, object $source, ?object $target):
//! bool`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper ConditionCallableInterface.php

/// `Symfony\Component\ObjectMapper\ConditionCallableInterface`.
pub const INTERFACE: &str = "Symfony\\Component\\ObjectMapper\\ConditionCallableInterface";

//! Port of Symfony\Component\ObjectMapper\ObjectMapperAwareInterface.php:
//! a service that receives the object mapper to use
//! (`withObjectMapper()` gives a configured clone).
//!
//! A Rust mapper answers it through
//! [`crate::ObjectMapperInterface::with_object_mapper`]; a PHP object
//! through its `withObjectMapper()` method.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper ObjectMapperAwareInterface.php

/// `Symfony\Component\ObjectMapper\ObjectMapperAwareInterface`.
pub const INTERFACE: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapperAwareInterface";

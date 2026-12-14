//! What the mapper asks of PHP at run time: the declared classes,
//! `newInstanceWithoutConstructor()`, lazy ghosts and proxies, attributes
//! and callables. A re-export of the workspace's class runtime
//! (`symfony-php-classes`): a program declares the classes it maps from
//! and to, their `#[Map]` attributes and the bodies of their methods.
//!
//! Upstream: none

pub use symfony_php_classes::*;

//! Port of the validator parts of symfony/doctrine-bridge: the object
//! initializer and the auto-mapping metadata loader.
//!
//! Upstream: none

pub mod doctrine_initializer;
pub mod doctrine_loader;

pub use doctrine_initializer::DoctrineInitializer;
pub use doctrine_loader::DoctrineLoader;

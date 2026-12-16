//! Port of the validator parts of symfony/doctrine-bridge: the object
//! initializer, the auto-mapping metadata loader and the `UniqueEntity`
//! constraint.
//!
//! Upstream: none

pub mod constraints;
pub mod doctrine_initializer;
pub mod doctrine_loader;

pub use doctrine_initializer::DoctrineInitializer;
pub use doctrine_loader::DoctrineLoader;

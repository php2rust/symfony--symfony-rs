//! Port of the symfony/filesystem component: the part `ConfigCache` and
//! `ResourceCheckerConfigCache` use (`dumpFile()`, `readFile()`, `chmod()`
//! and what they call), the link and mirror methods (`links`), and
//! `Path`'s canonicalization. See README.md for
//! the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod by_name;
pub mod exception;
pub mod filesystem;
pub mod links;
pub mod path;
pub mod php;
mod remove;

pub use exception::{Class, Error};
pub use filesystem::Filesystem;
pub use links::{MirrorOptions, RecursiveDirectoryIterator};
pub use path::{Env, Path};
pub use php::Owner;

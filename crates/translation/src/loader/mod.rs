//! Symfony\Component\Translation\Loader: the XLIFF and Qt loaders.
//!
//! Upstream: none

pub mod array_loader;
mod local;
pub mod qt_file_loader;
pub mod xliff_file_loader;

pub use array_loader::ArrayLoader;
pub use qt_file_loader::QtFileLoader;
pub use xliff_file_loader::{LoaderInterface, XliffFileLoader};

//! Port of the symfony/process component: runs commands in child
//! processes, with their input, outputs, timeouts and signals. See
//! README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod env;
pub mod exception;
pub mod executable_finder;
pub mod input_stream;
pub mod messenger;
pub mod php_executable_finder;
mod pipes;
pub mod process;
pub mod process_utils;
mod windows_pipes;

pub use exception::{Error, Result};
pub use executable_finder::ExecutableFinder;
pub use input_stream::InputStream;
pub use php_executable_finder::PhpExecutableFinder;
pub use pipes::CHUNK_SIZE;
pub use process::{Callback, Process, ProcessIterator, Status};
pub use process_utils::Input;

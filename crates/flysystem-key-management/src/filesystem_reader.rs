//! What this package reads from: the part of
//! `League\Flysystem\FilesystemReader` that it calls, and the container of
//! the storages.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Thrown};
use symfony_key_management::exception::{Result, text};

/// What [`FilesystemReader::read`] throws, by the interface that it is
/// caught with.
#[derive(Debug, Clone)]
pub enum ReadError {
    /// `League\Flysystem\UnableToReadFile`: also for a file that does not
    /// exist.
    UnableToReadFile(Thrown),
    /// Another `League\Flysystem\FilesystemException`.
    Filesystem(Thrown),
    /// An exception that is not one of Flysystem.
    Other(Thrown),
}

impl ReadError {
    /// `UnableToReadFile::fromLocation($location, $reason)`.
    pub fn from_location(location: &[u8], reason: &[u8]) -> Self {
        // `rtrim()`
        let message = text(&[
            b"Unable to read file from location: ",
            location,
            b". ",
            reason,
        ]);
        let message = message.as_bytes().trim_ascii_end();
        Self::UnableToReadFile(Thrown::new(
            "League\\Flysystem\\UnableToReadFile",
            message,
            0,
        ))
    }
}

/// `interface League\Flysystem\FilesystemReader`, as far as this package
/// needs it.
pub trait FilesystemReader: Send + Sync {
    /// `read($location)`: the bytes of the file.
    ///
    /// # Errors
    ///
    /// [`ReadError::UnableToReadFile`] when the file cannot be read, and
    /// [`ReadError::Filesystem`] for another failure of the storage.
    fn read(&self, location: &[u8]) -> Result<Vec<u8>, ReadError>;
}

/// `Psr\Container\ContainerInterface` for the storages, by the host of the
/// DSN.
pub trait FlysystemContainerInterface: Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &[u8]) -> bool;

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// `NotFoundExceptionInterface` for an unknown id, or what the
    /// construction of the storage throws.
    fn get(&self, id: &[u8]) -> Result<Arc<dyn FilesystemReader>>;
}

/// A container of storages by name, as the DI component's
/// `ServiceLocator`.
#[derive(Clone, Default)]
pub struct FlysystemLocator(Vec<(PhpString, Arc<dyn FilesystemReader>)>);

impl fmt::Debug for FlysystemLocator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(name, _)| name))
            .finish()
    }
}

impl FlysystemLocator {
    /// `new ServiceLocator($factories)`.
    pub fn new<N: Into<PhpString>>(
        storages: impl IntoIterator<Item = (N, Arc<dyn FilesystemReader>)>,
    ) -> Self {
        Self(
            storages
                .into_iter()
                .map(|(name, storage)| (name.into(), storage))
                .collect(),
        )
    }

    fn find(&self, id: &[u8]) -> Option<&Arc<dyn FilesystemReader>> {
        self.0
            .iter()
            .find(|(name, _)| name.as_bytes() == id)
            .map(|(_, storage)| storage)
    }
}

impl FlysystemContainerInterface for FlysystemLocator {
    fn has(&self, id: &[u8]) -> bool {
        self.find(id).is_some()
    }

    fn get(&self, id: &[u8]) -> Result<Arc<dyn FilesystemReader>> {
        self.find(id).map(Arc::clone).ok_or_else(|| {
            Thrown::new(
                "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                text(&[b"Service \"", id, b"\" not found."]),
                0,
            )
        })
    }
}

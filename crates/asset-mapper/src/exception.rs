//! Port of Symfony\Component\AssetMapper\Exception\ExceptionInterface.php,
//! RuntimeException.php, LogicException.php and CircularAssetsException.php:
//! one error type, its class a [`Class`], with the PHP exceptions the
//! component throws or lets through.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Exception/ExceptionInterface.php Exception/RuntimeException.php Exception/LogicException.php Exception/CircularAssetsException.php

use std::fmt;
use std::sync::Arc;

use crate::mapped_asset::MappedAsset;

/// The class of a thrown [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Exception\RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `Exception\LogicException` (extends `\LogicException`).
    Logic,
    /// `Exception\CircularAssetsException` (extends
    /// `Exception\RuntimeException`), with the incomplete asset.
    CircularAssets,
    /// `\InvalidArgumentException`.
    InvalidArgument,
    /// `\LogicException`.
    PhpLogic,
    /// `\RuntimeException`, as a compiler or a caller may throw it.
    PhpRuntime,
    /// `\JsonException`, from `json_decode()` with `JSON_THROW_ON_ERROR`.
    Json,
    /// `\Error`: a typed property read before it was set.
    PhpError,
    /// `\UnhandledMatchError`: a version range with an unknown operator.
    UnhandledMatchError,
    /// symfony/process's `ProcessFailedException` (a compressor's
    /// command failed).
    ProcessFailed,
    /// symfony/process's `ProcessSignaledException` (a signal ended a
    /// compressor's command).
    ProcessSignaled,
    /// symfony/process's `ProcessStartFailedException` (a compressor's
    /// command did not start).
    ProcessStartFailed,
    /// symfony/process's `ProcessTimedOutException` (a compressor's
    /// command ran past 60 seconds).
    ProcessTimedOut,
    /// An exception of symfony/http-client or its contracts (a package
    /// resolver's request); its message is kept, its class is not.
    HttpClient,
    /// An exception of a PSR-6 cache pool (an invalid key, or the pool's
    /// own failure); its message is kept, its class is not.
    Cache,
    /// An exception of symfony/filesystem.
    Filesystem(symfony_filesystem::Class),
    /// An exception of symfony/asset (the renderer's asset packages).
    Asset(symfony_asset::Class),
    /// Not a PHP class: input this port refuses rather than approximates
    /// (PHP code in `importmap.php` beyond data).
    Unsupported,
}

impl Class {
    /// The PHP class name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Runtime => "Symfony\\Component\\AssetMapper\\Exception\\RuntimeException",
            Self::Logic => "Symfony\\Component\\AssetMapper\\Exception\\LogicException",
            Self::CircularAssets => {
                "Symfony\\Component\\AssetMapper\\Exception\\CircularAssetsException"
            }
            Self::InvalidArgument => "InvalidArgumentException",
            Self::PhpLogic => "LogicException",
            Self::PhpRuntime => "RuntimeException",
            Self::Json => "JsonException",
            Self::PhpError => "Error",
            Self::UnhandledMatchError => "UnhandledMatchError",
            Self::ProcessFailed => "Symfony\\Component\\Process\\Exception\\ProcessFailedException",
            Self::ProcessSignaled => {
                "Symfony\\Component\\Process\\Exception\\ProcessSignaledException"
            }
            Self::ProcessStartFailed => {
                "Symfony\\Component\\Process\\Exception\\ProcessStartFailedException"
            }
            Self::ProcessTimedOut => {
                "Symfony\\Component\\Process\\Exception\\ProcessTimedOutException"
            }
            Self::HttpClient => "Symfony\\Contracts\\HttpClient\\Exception\\ExceptionInterface",
            Self::Cache => "Psr\\Cache\\CacheException",
            Self::Filesystem(class) => class.name(),
            Self::Asset(class) => class.name(),
            Self::Unsupported => "(unsupported by the port)",
        }
    }

    /// `instanceof \RuntimeException`.
    pub fn is_runtime(self) -> bool {
        match self {
            Self::Runtime
            | Self::CircularAssets
            | Self::PhpRuntime
            | Self::ProcessFailed
            | Self::ProcessSignaled
            | Self::ProcessStartFailed
            | Self::ProcessTimedOut => true,
            Self::Asset(class) => class.is_runtime(),
            Self::Filesystem(class) => !matches!(
                class,
                symfony_filesystem::Class::InvalidArgument | symfony_filesystem::Class::Unsupported
            ),
            Self::HttpClient
            | Self::Cache
            | Self::Logic
            | Self::InvalidArgument
            | Self::PhpLogic
            | Self::Json
            | Self::PhpError
            | Self::UnhandledMatchError
            | Self::Unsupported => false,
        }
    }

    /// `instanceof ExceptionInterface` (the component's own exceptions).
    pub fn is_asset_mapper(self) -> bool {
        matches!(self, Self::Runtime | Self::Logic | Self::CircularAssets)
    }
}

/// A thrown exception: its class, message, previous exception and, for a
/// `CircularAssetsException`, the incomplete asset.
#[derive(Debug, Clone)]
pub struct Error {
    class: Class,
    message: Vec<u8>,
    previous: Option<Box<Self>>,
    incomplete_asset: Option<Arc<MappedAsset>>,
}

/// The result of a call that may throw.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// `new <class>($message)`.
    pub fn new(class: Class, message: impl Into<Vec<u8>>) -> Self {
        Self {
            class,
            message: message.into(),
            previous: None,
            incomplete_asset: None,
        }
    }

    /// `new <class>($message, 0, $previous)`.
    #[must_use]
    pub fn with_previous(mut self, previous: Option<Self>) -> Self {
        self.previous = previous.map(Box::new);
        self
    }

    /// `new CircularAssetsException($mappedAsset, $message)`.
    pub fn circular(asset: Arc<MappedAsset>, message: impl Into<Vec<u8>>) -> Self {
        Self {
            class: Class::CircularAssets,
            message: message.into(),
            previous: None,
            incomplete_asset: Some(asset),
        }
    }

    pub fn class(&self) -> Class {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &[u8] {
        &self.message
    }

    /// `getMessage()` as text (invalid UTF-8 replaced).
    pub fn message_lossy(&self) -> String {
        String::from_utf8_lossy(&self.message).into_owned()
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Self> {
        self.previous.as_deref()
    }

    /// `CircularAssetsException::getIncompleteMappedAsset()`.
    pub fn incomplete_mapped_asset(&self) -> Option<&Arc<MappedAsset>> {
        self.incomplete_asset.as_ref()
    }
}

impl From<symfony_filesystem::Error> for Error {
    fn from(e: symfony_filesystem::Error) -> Self {
        Self::new(Class::Filesystem(e.class()), e.message())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {}",
            self.class.name(),
            String::from_utf8_lossy(&self.message)
        )
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

impl From<symfony_asset::Error> for Error {
    /// An exception of the asset packages, passed through.
    fn from(error: symfony_asset::Error) -> Self {
        Self::new(Class::Asset(error.class()), error.get_message().to_vec())
    }
}

impl From<symfony_config::Error> for Error {
    /// An exception of symfony/config (the cache files, their resources),
    /// passed through: `\InvalidArgumentException` for a resource that
    /// does not exist, `\RuntimeException` for the rest.
    fn from(error: symfony_config::Error) -> Self {
        let class = if error.class().name() == "InvalidArgumentException" {
            Class::InvalidArgument
        } else {
            Class::PhpRuntime
        };
        Self::new(class, error.get_message().to_vec())
    }
}

impl From<symfony_http_client::Exception> for Error {
    fn from(exception: symfony_http_client::Exception) -> Self {
        Self::new(Class::HttpClient, exception.message().as_bytes().to_vec())
    }
}

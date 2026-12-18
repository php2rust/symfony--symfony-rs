//! Port of Symfony\Component\Filesystem\Exception\IOException.php,
//! FileNotFoundException.php, InvalidArgumentException.php and RuntimeException.php (with their
//! interfaces): one error type, its class a [`Class`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/filesystem Exception/IOException.php Exception/FileNotFoundException.php Exception/InvalidArgumentException.php Exception/RuntimeException.php Exception/ExceptionInterface.php Exception/IOExceptionInterface.php

use std::fmt;

/// The class of a thrown [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Exception\IOException` (extends `\RuntimeException`), with the
    /// path it concerns.
    Io,
    /// `Exception\FileNotFoundException` (extends `IOException`), with
    /// the path it concerns.
    FileNotFound,
    /// `Exception\InvalidArgumentException` (extends
    /// `\InvalidArgumentException`).
    InvalidArgument,
    /// `Exception\RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// Not a PHP class: input this port refuses rather than approximates
    /// (a stream wrapper other than `file://`, a directory to rename).
    Unsupported,
}

impl Class {
    /// The PHP class name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Io => "Symfony\\Component\\Filesystem\\Exception\\IOException",
            Self::FileNotFound => {
                "Symfony\\Component\\Filesystem\\Exception\\FileNotFoundException"
            }
            Self::InvalidArgument => {
                "Symfony\\Component\\Filesystem\\Exception\\InvalidArgumentException"
            }
            Self::Runtime => "Symfony\\Component\\Filesystem\\Exception\\RuntimeException",
            Self::Unsupported => "(unsupported by the port)",
        }
    }
}

/// A thrown exception: its class, message and, for an `IOException`, the
/// path (`getPath()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: Class,
    message: Vec<u8>,
    path: Option<Vec<u8>>,
}

impl Error {
    pub fn new(class: Class, message: impl Into<Vec<u8>>) -> Self {
        Self {
            class,
            message: message.into(),
            path: None,
        }
    }

    /// `new IOException($message, 0, null, $path)`.
    pub fn io(message: impl Into<Vec<u8>>, path: Option<&[u8]>) -> Self {
        Self {
            class: Class::Io,
            message: message.into(),
            path: path.map(<[u8]>::to_vec),
        }
    }

    /// `new FileNotFoundException($message, 0, null, $path)`.
    pub fn file_not_found(message: impl Into<Vec<u8>>, path: &[u8]) -> Self {
        Self {
            class: Class::FileNotFound,
            message: message.into(),
            path: Some(path.to_vec()),
        }
    }

    /// `new FileNotFoundException($message, 0, null, $path)` with
    /// upstream's generated message when `message` is `None`: `File "<path>"
    /// could not be found.`, or `File could not be found.` without a path.
    pub fn file_not_found_with(message: Option<&[u8]>, path: Option<&[u8]>) -> Self {
        let message = match (message, path) {
            (Some(message), _) => message.to_vec(),
            (None, None) => b"File could not be found.".to_vec(),
            (None, Some(path)) => {
                let mut message = b"File \"".to_vec();
                message.extend_from_slice(path);
                message.extend_from_slice(b"\" could not be found.");
                message
            }
        };
        Self {
            class: Class::FileNotFound,
            message,
            path: path.map(<[u8]>::to_vec),
        }
    }

    /// Whether this is an `IOException` (a `FileNotFoundException`
    /// included), as `catch (IOException $e)` sees it.
    pub fn is_io(&self) -> bool {
        matches!(self.class, Class::Io | Class::FileNotFound)
    }

    pub fn class(&self) -> Class {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &[u8] {
        &self.message
    }

    /// `IOException::getPath()`.
    pub fn path(&self) -> Option<&[u8]> {
        self.path.as_deref()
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

impl std::error::Error for Error {}

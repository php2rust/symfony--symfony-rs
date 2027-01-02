//! Port of Symfony\Component\Mime\Part\File.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/File.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::path;

use crate::exception::{Class, Error, Result};
use crate::mime_types::MimeTypes;

/// `self::$mimeTypes`: one `MimeTypes` for every `File`.
static MIME_TYPES: LazyLock<MimeTypes> =
    LazyLock::new(|| MimeTypes::new(Vec::<(String, Vec<String>)>::new()));

/// `File`: a file read when the part is rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    path: Vec<u8>,
    filename: Option<Vec<u8>>,
}

impl File {
    /// `new File($path, $filename)`.
    pub fn new(path: impl AsRef<[u8]>, filename: Option<&[u8]>) -> Self {
        Self {
            path: path.as_ref().to_vec(),
            filename: filename.map(<[u8]>::to_vec),
        }
    }

    /// `getPath()`.
    pub fn get_path(&self) -> &[u8] {
        &self.path
    }

    /// `getContentType()`: the first MIME type of the lowercase extension,
    /// or `application/octet-stream`.
    pub fn get_content_type(&self) -> String {
        let ext = String::from_utf8_lossy(path::pathinfo_extension(&self.path)).to_lowercase();
        MIME_TYPES
            .get_mime_types(&ext)
            .into_iter()
            .next()
            .unwrap_or_else(|| "application/octet-stream".to_owned())
    }

    /// `getSize()`: `filesize()`.
    pub fn get_size(&self) -> Result<u64> {
        let size = path::to_path(&self.path)
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len());
        size.ok_or_else(|| {
            Error::new(
                Class::Runtime,
                format!(
                    "filesize(): stat failed for {}",
                    String::from_utf8_lossy(&self.path)
                ),
            )
        })
    }

    /// `$filename`: the given name, or the `basename()` that
    /// `getFilename()` stored; `None` before then.
    pub(crate) fn filename(&self) -> Option<&[u8]> {
        self.filename.as_deref()
    }

    /// `$filename` as the object holds it: the given name, or `None`
    /// before `getFilename()` stored the `basename()`.
    pub fn get_stored_filename(&self) -> Option<&[u8]> {
        self.filename()
    }

    /// `getFilename()` on PHP's object: the `basename()` is stored, as
    /// `??=` does.
    pub(crate) fn cache_filename(&mut self) -> Vec<u8> {
        self.filename
            .get_or_insert_with(|| path::basename(&self.path).to_vec())
            .clone()
    }

    /// `getFilename()`: the given name, or the path's `basename()`.
    pub fn get_filename(&self) -> Vec<u8> {
        self.filename
            .clone()
            .unwrap_or_else(|| path::basename(&self.path).to_vec())
    }
}

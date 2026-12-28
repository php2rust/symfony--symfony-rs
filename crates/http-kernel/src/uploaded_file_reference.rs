//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\UploadedFileReference.php:
//! stands for an uploaded file in the data of a request payload until a
//! property typed for files gets it.
//!
//! It isn't a file, can't be cast to a string and keeps the file private.
//! This way, other properties can't use the path of the temporary file.
//!
//! The `UploadedFileDenormalizer` that gives the file is in
//! symfony-serializer (`http_kernel::UploadedFileDenormalizer`), which
//! depends on this crate.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/UploadedFileReference.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

/// `UploadedFileReference` (`@internal`).
#[derive(Debug)]
pub struct UploadedFileReference {
    file: Value,
}

impl UploadedFileReference {
    /// `Symfony\Component\HttpKernel\Controller\ArgumentResolver\UploadedFileReference`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UploadedFileReference";

    /// `new UploadedFileReference($file)`.
    pub const fn new(file: Value) -> Self {
        Self { file }
    }

    /// `(fn () => $this->file)->call($reference)`.
    pub const fn file(&self) -> &Value {
        &self.file
    }
}

impl PhpObject for UploadedFileReference {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `$file` is private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

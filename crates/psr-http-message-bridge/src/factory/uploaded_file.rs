//! `Factory\UploadedFile`: an `HttpFoundation` uploaded file over a PSR-7
//! one. It is `HttpFoundation`'s [`symfony_http_foundation::uploaded_file::UploadedFile`]
//! with a subclass whose `move()` moves the PSR-7 file.
//!
//! Upstream: symfony/psr-http-message-bridge Factory/UploadedFile.php

use std::sync::Arc;
use std::{fmt, fs};

use php2rs_compatibility_tools::value::Value;
use psr_http_message::UploadedFile as PsrUploadedFile;
use symfony_http_foundation::php::{UPLOAD_ERR_OK, is_uploaded_file};
use symfony_http_foundation::uploaded_file::{
    UploadedFile as BaseUploadedFile, UploadedFileSubclass,
};

use crate::error::Result;

/// `Symfony\Bridge\PsrHttpMessage\Factory\UploadedFile`.
pub struct UploadedFile {
    psr_uploaded_file: PsrUploadedFile,
    temporary_path: Option<Vec<u8>>,
}

impl Drop for UploadedFile {
    /// `__destruct()`: removes the temporary file, unless it was moved.
    fn drop(&mut self) {
        if let Some(path) = &self.temporary_path {
            let _ = fs::remove_file(String::from_utf8_lossy(path).as_ref());
        }
    }
}

impl fmt::Debug for UploadedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadedFile").finish_non_exhaustive()
    }
}

impl UploadedFile {
    /// `UploadedFile::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\PsrHttpMessage\\Factory\\UploadedFile";

    /// `new UploadedFile($psrUploadedFile, $getTemporaryPath)`: a valid
    /// file that PHP did not upload is moved to a temporary path first,
    /// and the result is in test mode.
    ///
    /// # Errors
    ///
    /// What reading and moving the PSR-7 file throw, and what the
    /// `HttpFoundation` constructor throws.
    #[expect(
        clippy::new_ret_no_self,
        reason = "the object is HttpFoundation's UploadedFile of this subclass"
    )]
    pub fn new(
        psr_uploaded_file: PsrUploadedFile,
        get_temporary_path: impl FnOnce() -> Vec<u8>,
    ) -> Result<BaseUploadedFile> {
        let error = psr_uploaded_file.get_error();
        let mut path = Vec::new();
        let mut test = false;
        let mut temporary_path = None;

        if error == UPLOAD_ERR_OK {
            path = match psr_uploaded_file.get_stream()?.get_metadata(Some(b"uri")) {
                Value::String(uri) => uri.as_bytes().to_vec(),
                _ => Vec::new(),
            };

            test = !is_uploaded_file(&path);
            if test {
                path = get_temporary_path();
                temporary_path = Some(path.clone());
                psr_uploaded_file.move_to(&path)?;
            }
        }

        let original_name = psr_uploaded_file.get_client_filename().unwrap_or_default();
        let mime_type = psr_uploaded_file.get_client_media_type();
        let file = BaseUploadedFile::new(path, original_name, mime_type, Some(error), test)?;
        Ok(file.with_subclass(Arc::new(Self {
            psr_uploaded_file,
            temporary_path,
        })))
    }
}

impl UploadedFileSubclass for UploadedFile {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn move_to(&self, target: &[u8]) -> std::result::Result<(), String> {
        self.psr_uploaded_file
            .move_to(target)
            .map_err(|e| String::from_utf8_lossy(e.message.as_bytes()).into_owned())
    }
}

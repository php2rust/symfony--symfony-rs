//! Port of Symfony\Component\VarExporter\VarExporter.php: `export()` for
//! values without objects, enums or resources, which upstream hands to
//! `Exporter::export()` directly (an array through
//! `deepclone_to_array()`, which gives such an array back as its
//! `value`). Objects, enums and resources are refused.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter VarExporter.php

use std::fmt;

use php_value::Value;

use crate::internal::Exporter;

/// A value this port cannot export (an object, an enum or a resource,
/// which upstream exports as `\deepclone_from_array(...)` code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// `final class VarExporter`.
#[derive(Debug, Clone, Copy)]
pub struct VarExporter;

impl VarExporter {
    /// `VarExporter::export($value)`: PHP code that evaluates to the
    /// value. A string that is not UTF-8 is written lossily: use
    /// [`VarExporter::export_bytes`] for the exact code.
    pub fn export(value: &Value) -> Result<String, Error> {
        Self::export_bytes(value).map(|code| String::from_utf8_lossy(&code).into_owned())
    }

    /// `VarExporter::export($value)` as bytes: strings keep their bytes,
    /// as PHP writes them.
    pub fn export_bytes(value: &Value) -> Result<Vec<u8>, Error> {
        Exporter::export(value, "")
    }
}

//! Port of Symfony\Component\VarExporter\VarExporter.php: `export()`.
//! A value without objects is `Exporter::export()`'s code; a value with
//! objects is `\deepclone_from_array(<payload>, null, true)`, the payload
//! of [`crate::deep_clone::to_array`] (objects of the classes it can
//! describe). `$foundClasses` is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter VarExporter.php

use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::deep_clone;
use crate::internal::Exporter;

/// A value this port cannot export or build back: upstream's message
/// (`NotInstantiableTypeException`, `deepclone_from_array()`'s
/// `ValueError`), or what this port lacks.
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
        Self::export_static(value).map(|(code, _)| code)
    }

    /// `VarExporter::export($value, $isStaticValue)`: the code as bytes,
    /// and whether the value is static (it holds no object).
    pub fn export_static(value: &Value) -> Result<(Vec<u8>, bool), Error> {
        let data = deep_clone::to_array(value)?;
        if let Some(value) = data.get(&Key::from("value")) {
            return Ok((Exporter::export(value, "")?, true));
        }
        Ok((Self::export_payload(&data)?, false))
    }

    /// `'\deepclone_from_array('.Exporter::export($data).', null, true)'`.
    pub fn export_payload(data: &PhpArray) -> Result<Vec<u8>, Error> {
        let mut code = b"\\deepclone_from_array(".to_vec();
        code.extend(Exporter::export(&Value::Array(data.clone()), "")?);
        code.extend_from_slice(b", null, true)");
        Ok(code)
    }
}

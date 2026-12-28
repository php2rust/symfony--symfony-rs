//! Port of Symfony\Component\DomCrawler\Field\FileFormField.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Field/FileFormField.php

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_filesystem::php;

use crate::dom::DomNode;
use crate::error::Error;
use crate::field::FormFieldState;
use crate::field::form_field::to_string;

/// `UPLOAD_ERR_OK`.
pub const UPLOAD_ERR_OK: i64 = 0;
/// `UPLOAD_ERR_NO_FILE`.
pub const UPLOAD_ERR_NO_FILE: i64 = 4;
/// The codes `setErrorCode()` takes: `UPLOAD_ERR_INI_SIZE`,
/// `_FORM_SIZE`, `_PARTIAL`, `_NO_FILE`, `_NO_TMP_DIR`, `_CANT_WRITE`,
/// `_EXTENSION`.
const ERROR_CODES: [i64; 7] = [1, 2, 3, 4, 6, 7, 8];

/// `$temporaryFiles`: the copies `setValue()` made in this process.
static TEMPORARY_FILES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Removes the copies `setValue()` made, as the shutdown function that
/// upstream registers does. Browser history and copied field values can
/// outlive a field, so nothing removes them before; a Rust program has no
/// shutdown functions, so it calls this when it ends.
pub fn remove_temporary_files() {
    let files = std::mem::take(
        &mut *TEMPORARY_FILES
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
    );
    for file in files {
        let _ = std::fs::remove_file(file);
    }
}

/// `FileFormField`: an `<input type="file">`.
#[derive(Debug, Clone)]
pub struct FileFormField {
    pub(crate) state: FormFieldState,
}

fn file_value(name: &str, tmp_name: &str, error: i64, size: i64) -> Value {
    let mut value = PhpArray::new();
    value.insert("name", Value::from(name));
    value.insert("type", Value::from(""));
    value.insert("tmp_name", Value::from(tmp_name));
    value.insert("error", Value::from(error));
    value.insert("size", Value::from(size));
    Value::from(value)
}

impl FileFormField {
    /// `new FileFormField($node)`.
    ///
    /// # Errors
    ///
    /// The node is not an `<input type="file">`.
    pub fn new(node: DomNode) -> Result<Self, Error> {
        let state = FormFieldState::new(node);
        let name = state.node.node_name();
        if name != "input" {
            return Err(Error::logic(format!(
                "A FileFormField can only be created from an input tag ({name} given)."
            )));
        }
        let r#type = state.node.get_attribute("type");
        if r#type.to_lowercase() != "file" {
            return Err(Error::logic(format!(
                "A FileFormField can only be created from an input tag with a type of file (given type is \"{type}\")."
            )));
        }
        let mut field = Self { state };
        field.set_value(&Value::Null)?;
        Ok(field)
    }

    /// `setErrorCode()`: an upload that failed with the error.
    ///
    /// # Errors
    ///
    /// The code is not an `UPLOAD_ERR_*` error.
    pub fn set_error_code(&mut self, error: i64) -> Result<(), Error> {
        if !ERROR_CODES.contains(&error) {
            return Err(Error::invalid(format!(
                "The error code \"{error}\" is not valid."
            )));
        }
        self.state.value = file_value("", "", error, 0);
        Ok(())
    }

    /// `upload()`: as [`Self::set_value`].
    ///
    /// # Errors
    ///
    /// As [`Self::set_value`].
    pub fn upload(&mut self, value: &Value) -> Result<(), Error> {
        self.set_value(value)
    }

    /// `setValue()`: the file at the path, copied to a temporary file
    /// with its extension; no file for `null` or a path not readable.
    ///
    /// # Errors
    ///
    /// The value is an array.
    pub fn set_value(&mut self, value: &Value) -> Result<(), Error> {
        let path = to_string(value, "FileFormField", "?string")?;
        let readable = path
            .as_deref()
            .filter(|p| !p.is_empty())
            .and_then(|p| std::fs::File::open(p).ok().map(|_| p.to_owned()));
        self.state.value = match readable.and_then(|p| copy_to_tmp(&p)) {
            Some((name, tmp, size)) => file_value(&name, &tmp, UPLOAD_ERR_OK, size),
            None => file_value("", "", UPLOAD_ERR_NO_FILE, 0),
        };
        Ok(())
    }

    /// `setFilePath()`: the path as the value, as `FormField::setValue()`
    /// sets it.
    ///
    /// # Errors
    ///
    /// None in practice; the path is a string.
    pub fn set_file_path(&mut self, path: &str) -> Result<(), Error> {
        self.state.set_value(&Value::from(path), "FormField")
    }
}

/// The copy `setValue()` makes: the base name, the temporary path and
/// the size.
fn copy_to_tmp(value: &str) -> Option<(String, String, i64)> {
    let size = std::fs::metadata(value).ok()?.len();
    let name = php2rs_compatibility_tools::value::path::basename_str(value).to_owned();
    let extension = name.rfind('.').map(|p| name[p + 1..].to_owned());
    // copy to a tmp location
    let tmp = php::tempnam(&php::sys_get_temp_dir(), name.as_bytes()).value?;
    let mut tmp = String::from_utf8_lossy(&tmp).into_owned();
    if let Some(extension) = extension {
        let _ = std::fs::remove_file(&tmp);
        tmp = format!("{tmp}.{extension}");
    }
    let _ = std::fs::remove_file(&tmp);
    std::fs::copy(value, &tmp).ok()?;
    TEMPORARY_FILES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(tmp.clone());
    Some((name, tmp, i64::try_from(size).unwrap_or(i64::MAX)))
}

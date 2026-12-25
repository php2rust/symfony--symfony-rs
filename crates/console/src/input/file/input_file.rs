//! Port of Symfony\Component\Console\Input\File\InputFile.php: a file
//! given through console input (pasted through a terminal image protocol
//! or typed as a path), with the parts of `\SplFileInfo` it uses.
//!
//! PHP removes the temporary files that `fromData()` made with a shutdown
//! function. Rust has no safe hook that runs when the process ends, so a
//! program that keeps temporary input files calls
//! [`InputFile::cleanup_all`] itself (upstream's tests do it in
//! `tearDown()`).
//!
//! `fromData()` changes the umask to `0077` while it opens the file.
//! Changing the umask needs a system call that Rust does not wrap safely:
//! here the file is opened with mode `0600` and then set to `0600`, the
//! mode PHP's file gets, and the umask stays as it was.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Input/File/InputFile.php Exception/InvalidFileException.php

use std::collections::BTreeMap;
use std::io::Write as _;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use symfony_filesystem::php as fs;

use crate::exception::{ConsoleError, Result};

/// `InputFile::class`.
pub const INPUT_FILE_CLASS: &str = "Symfony\\Component\\Console\\Input\\File\\InputFile";

/// `InvalidFileException::class`.
pub const INVALID_FILE_EXCEPTION_CLASS: &str =
    "Symfony\\Component\\Console\\Exception\\InvalidFileException";

/// `InputFile::$tempFiles`: each path with the id of the process that made
/// the file.
type TempFiles = BTreeMap<Vec<u8>, u32>;

static TEMP_FILES: Mutex<TempFiles> = Mutex::new(BTreeMap::new());

fn temp_files() -> std::sync::MutexGuard<'static, TempFiles> {
    TEMP_FILES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Removes C0 controls (except TAB and LF), DEL and the UTF-8 encoding of
/// C1 controls, until none is left: removing a byte can splice two
/// others into a new control sequence.
pub(crate) fn strip_control_bytes(value: &[u8]) -> Vec<u8> {
    let mut value = value.to_vec();
    loop {
        let mut out = Vec::with_capacity(value.len());
        let mut removed = false;
        let mut i = 0;
        while i < value.len() {
            let byte = value[i];
            if matches!(byte, 0x00..=0x08 | 0x0b..=0x1f | 0x7f) {
                removed = true;
                i += 1;
                continue;
            }
            if byte == 0xc2 && value.get(i + 1).is_some_and(|b| (0x80..=0x9f).contains(b)) {
                removed = true;
                i += 2;
                continue;
            }
            out.push(byte);
            i += 1;
        }
        value = out;
        if !removed {
            return value;
        }
    }
}

/// `new InvalidFileException($message)`: the message without terminal
/// control bytes.
pub fn invalid_file(message: impl AsRef<[u8]>) -> ConsoleError {
    ConsoleError::Other {
        class: INVALID_FILE_EXCEPTION_CLASS.to_owned(),
        message: String::from_utf8_lossy(&strip_control_bytes(message.as_ref())).into_owned(),
    }
}

fn shown(path: &[u8]) -> String {
    String::from_utf8_lossy(path).into_owned()
}

/// `final class InputFile extends \SplFileInfo`.
#[derive(Debug)]
pub struct InputFile {
    path: Vec<u8>,
    is_temp_file: bool,
    mime_type: Mutex<Option<String>>,
}

impl Clone for InputFile {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            is_temp_file: self.is_temp_file,
            mime_type: Mutex::new(self.cached_mime_type()),
        }
    }
}

impl InputFile {
    /// `new InputFile($path, $isTempFile, $mimeType)`.
    pub fn new(path: impl Into<Vec<u8>>, is_temp_file: bool, mime_type: Option<String>) -> Self {
        let path = path.into();
        if is_temp_file {
            temp_files().insert(path.clone(), std::process::id());
        }
        Self {
            path,
            is_temp_file,
            mime_type: Mutex::new(mime_type),
        }
    }

    /// `InputFile::fromData($data, $format)`: the data in a new temporary
    /// file, `<sys_get_temp_dir()>/symfony_input_<16 hex digits>[.format]`.
    pub fn from_data(data: &[u8], format: Option<&str>) -> Result<Self> {
        let mut random = [0u8; 8];
        let mut temp_path = fs::sys_get_temp_dir();
        temp_path.extend_from_slice(b"/symfony_input_");
        let failed = |path: &[u8]| {
            invalid_file(format!(
                "Failed to create temporary file at \"{}\".",
                shown(path)
            ))
        };
        if getrandom::fill(&mut random).is_err() {
            return Err(failed(&temp_path));
        }
        for byte in random {
            temp_path.extend_from_slice(format!("{byte:02x}").as_bytes());
        }
        if let Some(format) = format.filter(|f| !f.is_empty()) {
            temp_path.push(b'.');
            temp_path.extend_from_slice(format.as_bytes());
        }

        let Some(local) = fs::local_path(&temp_path) else {
            return Err(failed(&temp_path));
        };
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let Ok(mut handle) = options.open(&local) else {
            return Err(failed(&temp_path));
        };
        let written = handle.write_all(data).and_then(|()| handle.flush());
        drop(handle);
        if written.is_err() {
            let _ = std::fs::remove_file(&local);
            return Err(failed(&temp_path));
        }
        let _ = fs::chmod(&temp_path, 0o600);

        Ok(Self::new(temp_path, true, None))
    }

    /// `InputFile::fromPath($path)`: an existing file, the path typed or
    /// dragged into the terminal (quotes, `file://` and backslash escapes
    /// removed).
    pub fn from_path(path: &[u8]) -> Result<Self> {
        let path = normalize_path(path)?;
        if !symfony_finder::fs::file_exists(&path) {
            return Err(invalid_file(format!(
                "File \"{}\" does not exist.",
                shown(&path)
            )));
        }
        Ok(Self::new(path, false, None))
    }

    /// `getPathname()`.
    pub fn get_pathname(&self) -> &[u8] {
        &self.path
    }

    /// `getFilename()`: the part after the last `/`.
    pub fn get_filename(&self) -> &[u8] {
        let end = if self.path.len() > 1 && self.path.ends_with(b"/") {
            self.path.len() - 1
        } else {
            self.path.len()
        };
        let path = &self.path[..end];
        path.iter()
            .rposition(|&c| c == b'/')
            .map_or(path, |at| &path[at + 1..])
    }

    /// `getRealPath()`: `None` (PHP's false) when the file is missing.
    pub fn get_real_path(&self) -> Option<Vec<u8>> {
        symfony_finder::fs::realpath(&self.path)
    }

    /// `getSize()`: PHP's `RuntimeException` when the file cannot be
    /// read.
    pub fn get_size(&self) -> Result<u64> {
        fs::filesize(&self.path).ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "RuntimeException",
                format!(
                    "SplFileInfo::getSize(): stat failed for {}",
                    shown(&self.path)
                ),
                0,
            ))
        })
    }

    fn cached_mime_type(&self) -> Option<String> {
        self.mime_type
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `getMimeType()`: from symfony/mime's guessers, kept once known.
    pub fn get_mime_type(&self) -> Option<String> {
        if let Some(mime_type) = self.cached_mime_type() {
            return Some(mime_type);
        }
        if !self.is_valid() {
            return None;
        }
        let guessed = match mime_types_guesser() {
            Some(guesser) => guesser.guess_mime_type(&self.path),
            None => finfo_mime_type(&self.path),
        };
        guessed.clone_into(
            &mut self
                .mime_type
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        guessed
    }

    /// `guessExtension()`.
    pub fn guess_extension(&self) -> Option<String> {
        let mime_type = self.get_mime_type()?;
        if let Some(guesser) = mime_types_guesser() {
            return guesser.get_extensions(&mime_type).into_iter().next();
        }
        let extension = match mime_type.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            "image/gif" => "gif",
            "image/webp" => "webp",
            "image/svg+xml" => "svg",
            "application/pdf" => "pdf",
            "text/plain" => "txt",
            _ => return None,
        };
        Some(extension.to_owned())
    }

    /// `move($directory, $name)`: a temporary file is renamed, any other
    /// file copied.
    pub fn r#move(&self, directory: &[u8], name: Option<&[u8]>) -> Result<Self> {
        if !self.is_valid() {
            return Err(invalid_file("Cannot move an invalid file."));
        }

        let name = name.unwrap_or_else(|| self.get_filename());
        let end = directory
            .iter()
            .rposition(|&c| c != b'/' && c != b'\\')
            .map_or(0, |i| i + 1);
        let mut target = directory[..end].to_vec();
        target.push(b'/');
        target.extend_from_slice(name);

        if !symfony_finder::fs::is_dir(directory) {
            if !fs::mkdir_recursive(directory, 0o777).value
                && !symfony_finder::fs::is_dir(directory)
            {
                return Err(invalid_file(format!(
                    "Unable to create the \"{}\" directory.",
                    shown(directory)
                )));
            }
        } else if !fs::is_writable(directory) {
            return Err(invalid_file(format!(
                "Unable to write in the \"{}\" directory.",
                shown(directory)
            )));
        }

        if self.is_temp_file {
            if !fs::rename(&self.path, &target).value {
                return Err(invalid_file(format!(
                    "Could not move the file \"{}\" to \"{}\".",
                    shown(&self.path),
                    shown(&target)
                )));
            }
            temp_files().remove(&self.path);
        } else {
            let copied = match (fs::local_path(&self.path), fs::local_path(&target)) {
                (Some(from), Some(to)) => std::fs::copy(from, to).is_ok(),
                _ => false,
            };
            if !copied {
                return Err(invalid_file(format!(
                    "Could not copy the file \"{}\" to \"{}\".",
                    shown(&self.path),
                    shown(&target)
                )));
            }
        }

        let _ = fs::chmod(&target, 0o666 & !fs::umask());

        Ok(Self::new(target, false, self.cached_mime_type()))
    }

    /// `cleanup()`: removes a temporary file.
    pub fn cleanup(&self) {
        if !self.is_temp_file {
            return;
        }
        if symfony_finder::fs::file_exists(&self.path) {
            fs::unlink(&self.path);
        }
        temp_files().remove(&self.path);
    }

    /// `InputFile::cleanupAll()`: removes every temporary file not moved
    /// or cleaned up yet, that this process made.
    pub fn cleanup_all() {
        let paths = std::mem::take(&mut *temp_files());
        for (path, owner) in paths {
            if owner == std::process::id() && symfony_finder::fs::file_exists(&path) {
                fs::unlink(&path);
            }
        }
    }

    /// `isValid()`: a readable regular file.
    pub fn is_valid(&self) -> bool {
        symfony_finder::fs::is_file(&self.path) && symfony_finder::fs::is_readable(&self.path)
    }

    /// `isTempFile()`.
    pub fn is_temp_file(&self) -> bool {
        self.is_temp_file
    }

    /// `getContents()`.
    pub fn get_contents(&self) -> Result<Vec<u8>> {
        if !self.is_valid() {
            return Err(invalid_file("Cannot read an invalid file."));
        }
        fs::file_get_contents(&self.path)
            .map_err(|_| invalid_file(format!("Could not read file \"{}\".", shown(&self.path))))
    }

    /// `getHumanReadableSize()`: `"%.1f %s"` in B, KB, MB or GB.
    pub fn get_human_readable_size(&self) -> Result<String> {
        const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
        let size = self.get_size()?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP divides the size as a float"
        )]
        let size = size as f64;
        let power = if size > 0.0 {
            size.log(1024.0).floor()
        } else {
            0.0
        };
        let power = power.min(3.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "power is a whole number from 0 to 3"
        )]
        let unit = UNITS[power as usize];
        Ok(format!("{:.1} {unit}", size / 1024f64.powf(power)))
    }

    /// The file as a PHP value (an `InputFile` object).
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The `InputFile` a PHP value holds.
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }
}

/// symfony/mime's `MimeTypes::getDefault()`, which console cannot depend
/// on: whoever has symfony/mime registers it with
/// [`set_mime_types`] (PHP's `class_exists(MimeTypes::class)`).
pub trait MimeTypesGuesser: Send + Sync {
    /// `guessMimeType($path)`; `None` when it fails.
    fn guess_mime_type(&self, path: &[u8]) -> Option<String>;

    /// `getExtensions($mimeType)`.
    fn get_extensions(&self, mime_type: &str) -> Vec<String>;
}

static MIME_TYPES: Mutex<Option<Arc<dyn MimeTypesGuesser>>> = Mutex::new(None);

/// Makes `InputFile` use symfony/mime's `MimeTypes` (or removes it with
/// `None`).
pub fn set_mime_types(guesser: Option<Arc<dyn MimeTypesGuesser>>) {
    *MIME_TYPES.lock().unwrap_or_else(PoisonError::into_inner) = guesser;
}

fn mime_types_guesser() -> Option<Arc<dyn MimeTypesGuesser>> {
    MIME_TYPES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// `(new \finfo(\FILEINFO_MIME_TYPE))->file($path) ?: null`.
fn finfo_mime_type(path: &[u8]) -> Option<String> {
    static DB: std::sync::OnceLock<Option<pure_magic::MagicDb>> = std::sync::OnceLock::new();
    let db = DB.get_or_init(|| magic_db::load().ok()).as_ref()?;
    let file = std::fs::File::open(fs::local_path(path)?).ok()?;
    match file.metadata().ok()?.len() {
        0 => return Some("application/x-empty".to_owned()),
        1 => return Some("application/octet-stream".to_owned()),
        _ => {}
    }
    let mut reader = pure_magic::readers::DataReader::from_file(file).ok()?;
    let mime_type = db
        .first_magic(&mut reader, None)
        .ok()?
        .mime_type()
        .to_owned();
    Some(mime_type).filter(|m| !m.is_empty())
}

/// `normalizePath()`.
fn normalize_path(path: &[u8]) -> Result<Vec<u8>> {
    let path = path.trim_ascii_start();
    let end = path
        .iter()
        .rposition(|c| !matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
        .map_or(0, |i| i + 1);
    let start = path
        .iter()
        .position(|c| !matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
        .unwrap_or(end);
    let mut path = path[start.min(end)..end].to_vec();

    if (path.starts_with(b"\"") && path.ends_with(b"\""))
        || (path.starts_with(b"'") && path.ends_with(b"'"))
    {
        path = if path.len() >= 2 {
            path[1..path.len() - 1].to_vec()
        } else {
            Vec::new()
        };
    }

    if let Some((scheme, rest)) = path.split_at_checked(7)
        && scheme.eq_ignore_ascii_case(b"file://")
    {
        let has_drive = |path: &[u8]| {
            cfg!(windows) && matches!(path, [letter, b':', ..] if letter.is_ascii_alphabetic())
        };
        let rest = match rest.split_at_checked(10) {
            Some((host, _)) if host.eq_ignore_ascii_case(b"localhost/") => &rest[9..],
            _ if !rest.is_empty() && !rest.starts_with(b"/") && !has_drive(rest) => {
                return Err(invalid_file(format!(
                    "Remote file URI \"{}\" is not supported.",
                    shown(&path)
                )));
            }
            _ => rest,
        };

        // "+" is a valid path character, so only decode percent-encoded bytes.
        path = php_value::url::rawurldecode(rest);
        if cfg!(windows)
            && path.len() >= 4
            && path[0] == b'/'
            && path[1].is_ascii_alphabetic()
            && path[2] == b':'
            && path[3] == b'/'
        {
            path.remove(0);
        }

        return Ok(path);
    }

    if !cfg!(windows) {
        let mut out = Vec::with_capacity(path.len());
        let mut i = 0;
        while i < path.len() {
            if path[i] == b'\\' && path.get(i + 1).is_some_and(|&c| c != b'\n') {
                out.push(path[i + 1]);
                i += 2;
            } else {
                out.push(path[i]);
                i += 1;
            }
        }
        path = out;
    }

    Ok(path)
}

fn string(bytes: impl Into<Vec<u8>>) -> Value {
    Value::String(PhpString::from(bytes.into()))
}

fn thrown(error: ConsoleError) -> Thrown {
    error.into_thrown()
}

impl PhpObject for InputFile {
    fn class(&self) -> &str {
        INPUT_FILE_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case("SplFileInfo")
            || class.eq_ignore_ascii_case("Stringable")
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.path.clone()))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        [
            "move",
            "cleanup",
            "isValid",
            "isTempFile",
            "getContents",
            "getHumanReadableSize",
            "getMimeType",
            "guessExtension",
            "getPathname",
            "getFilename",
            "getRealPath",
            "getSize",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let bytes = |at: usize| {
            arguments
                .get(at)
                .and_then(Value::to_php_string)
                .map(|s| s.as_bytes().to_vec())
        };
        let value = match name.to_ascii_lowercase().as_str() {
            "move" => {
                let directory = bytes(0).unwrap_or_default();
                let name = bytes(1);
                self.r#move(&directory, name.as_deref())
                    .map(Self::into_value)
                    .map_err(thrown)
            }
            "cleanup" => {
                self.cleanup();
                Ok(Value::Null)
            }
            "isvalid" => Ok(Value::Bool(self.is_valid())),
            "istempfile" => Ok(Value::Bool(self.is_temp_file)),
            "getcontents" => self.get_contents().map(string).map_err(thrown),
            "gethumanreadablesize" => self
                .get_human_readable_size()
                .map(Value::from)
                .map_err(thrown),
            "getmimetype" => Ok(self.get_mime_type().map_or(Value::Null, Value::from)),
            "guessextension" => Ok(self.guess_extension().map_or(Value::Null, Value::from)),
            "getpathname" => Ok(string(self.path.clone())),
            "getfilename" => Ok(string(self.get_filename())),
            "getrealpath" => Ok(self.get_real_path().map_or(Value::Bool(false), string)),
            "getsize" => self
                .get_size()
                .map(|size| Value::Int(i64::try_from(size).unwrap_or(i64::MAX)))
                .map_err(thrown),
            _ => return None,
        };
        Some(value)
    }
}

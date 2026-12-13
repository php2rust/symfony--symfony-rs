//! PHP's `\SplFileInfo` and `\SplFileObject` as PHP objects, for the
//! code that receives or creates them (a `File`'s `openFile()`, the
//! serializer's `DataUriNormalizer`). Only the methods those callers use
//! are here; the file is a stream of `php_value::stream` (`fopen()` reads
//! `data:` URIs, `file://` URIs and paths).
//!
//! As PHP's: `\SplFileInfo` drops all trailing `/` of its path,
//! `\SplFileObject` one only (it opens the path as given); a stream that
//! cannot be opened is a `RuntimeException` with the warning of
//! `fopen()`, and `fgets()` at the end of the file is a
//! `RuntimeException` too. The object of a subclass keeps the subclass
//! name ([`FileInfoObject::with_class`]).
//!
//! Upstream: none

use php_value::stream::{self, Resource};
use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};

/// `\SplFileInfo::class`.
pub const SPL_FILE_INFO: &str = "SplFileInfo";
/// `\SplFileObject::class`.
pub const SPL_FILE_OBJECT: &str = "SplFileObject";

/// The classes and interfaces a `\SplFileInfo` is an instance of.
const FILE_INFO_TYPES: &[&str] = &[SPL_FILE_INFO, "Stringable"];
/// The classes and interfaces a `\SplFileObject` is an instance of.
const FILE_OBJECT_TYPES: &[&str] = &[
    SPL_FILE_OBJECT,
    SPL_FILE_INFO,
    "Stringable",
    "RecursiveIterator",
    "SeekableIterator",
    "Iterator",
    "Traversable",
];

/// `new \SplFileInfo($filename)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfoObject {
    class: String,
    pathname: Vec<u8>,
}

/// `new \SplFileObject($filename)`: an open file.
#[derive(Debug, Clone)]
pub struct FileObject {
    class: String,
    pathname: Vec<u8>,
    stream: Resource,
}

fn is_one_of(types: &[&str], class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    types.iter().any(|t| t.eq_ignore_ascii_case(class))
}

/// The part of `pathname` after its last `/` (all of it without one).
fn filename(pathname: &[u8]) -> &[u8] {
    match pathname.iter().rposition(|&c| c == b'/') {
        Some(at) if pathname.len() > 1 => &pathname[at + 1..],
        _ => pathname,
    }
}

fn bytes(b: &[u8]) -> Value {
    Value::String(PhpString::from(b.to_vec()))
}

fn runtime_exception(message: String) -> Thrown {
    Thrown::new("RuntimeException", message, 0)
}

impl FileInfoObject {
    /// `new \SplFileInfo($filename)`.
    pub fn new(filename: impl Into<Vec<u8>>) -> Self {
        let mut pathname = filename.into();
        while pathname.len() > 1 && pathname.ends_with(b"/") {
            pathname.pop();
        }
        Self {
            class: SPL_FILE_INFO.to_owned(),
            pathname,
        }
    }

    /// The object of a subclass of `\SplFileInfo`.
    #[must_use]
    pub fn with_class(mut self, class: impl Into<String>) -> Self {
        self.class = class.into();
        self
    }

    /// `getPathname()`.
    pub fn get_pathname(&self) -> &[u8] {
        &self.pathname
    }

    /// `getFilename()`.
    pub fn get_filename(&self) -> &[u8] {
        filename(&self.pathname)
    }

    /// `openFile()`, mode `r`.
    ///
    /// # Errors
    ///
    /// PHP's `RuntimeException` when the file cannot be opened.
    pub fn open_file(&self) -> Result<FileObject, Thrown> {
        open_file(&self.pathname)
    }
}

/// `(new \SplFileInfo($pathname))->openFile()`: the `\SplFileObject` of a
/// path that is already without trailing `/`.
///
/// # Errors
///
/// PHP's `RuntimeException` when the file cannot be opened.
pub fn open_file(pathname: &[u8]) -> Result<FileObject, Thrown> {
    FileObject::open(pathname, b"r", "SplFileInfo::openFile")
}

/// `@file_get_contents($filename)` through the stream of `filename` as
/// given (a `data:` URI keeps its trailing `/`); `None` (PHP's false)
/// when it cannot be read.
pub fn file_get_contents(filename: &[u8]) -> Option<Vec<u8>> {
    let file = FileObject::open(filename, b"r", "file_get_contents").ok()?;
    let mut content = Vec::new();
    while !file.eof().ok()? {
        content.extend_from_slice(file.fgets().ok()?.as_bytes());
    }
    Some(content)
}

impl PhpObject for FileInfoObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class
            .eq_ignore_ascii_case(class.trim_start_matches('\\'))
            || is_one_of(FILE_INFO_TYPES, class)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.pathname.clone()))
    }

    fn methods(&self) -> Vec<String> {
        ["getPathname", "getFilename", "openFile", "__toString"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "getpathname" | "__tostring" => Ok(bytes(&self.pathname)),
            "getfilename" => Ok(bytes(self.get_filename())),
            "openfile" => self.open_file().map(Value::new_object),
            _ => return None,
        })
    }
}

impl FileObject {
    /// `new \SplFileObject($filename)`.
    ///
    /// # Errors
    ///
    /// PHP's `RuntimeException` when the file cannot be opened.
    pub fn new(filename: &[u8]) -> Result<Self, Thrown> {
        Self::open(filename, b"r", "SplFileObject::__construct")
    }

    /// Opens `filename` with `mode`; `caller` names the PHP method in the
    /// message of the `RuntimeException` when it cannot be opened.
    fn open(filename: &[u8], mode: &[u8], caller: &str) -> Result<Self, Thrown> {
        let shown = String::from_utf8_lossy(filename);
        let failed = |reason: &str| {
            runtime_exception(format!(
                "{caller}({shown}): Failed to open stream: {reason}"
            ))
        };
        let opened = stream::fopen(filename, mode);
        let warnings = stream::take_warnings();
        let stream = match opened {
            Ok(Some(stream)) => stream,
            Ok(None) => {
                let reason = warnings
                    .iter()
                    .rev()
                    .find_map(|w| w.split_once("Failed to open stream: ").map(|(_, r)| r))
                    .unwrap_or("operation failed");
                return Err(failed(reason));
            }
            Err(unsupported) => {
                return Err(Thrown::new(
                    "LogicException",
                    format!("{caller}({shown}): this port does not open {unsupported:?}"),
                    0,
                ));
            }
        };
        let mut pathname = filename.to_vec();
        if pathname.len() > 1 && pathname.ends_with(b"/") {
            pathname.pop();
        }
        Ok(Self {
            class: SPL_FILE_OBJECT.to_owned(),
            pathname,
            stream,
        })
    }

    /// `getPathname()`.
    pub fn get_pathname(&self) -> &[u8] {
        &self.pathname
    }

    /// `getFilename()`.
    pub fn get_filename(&self) -> &[u8] {
        filename(&self.pathname)
    }

    /// `rewind()`.
    ///
    /// # Errors
    ///
    /// PHP's error for a closed stream.
    pub fn rewind(&self) -> Result<(), Thrown> {
        stream::rewind(&self.stream).map(|_| ())
    }

    /// `eof()`.
    ///
    /// # Errors
    ///
    /// PHP's error for a closed stream.
    pub fn eof(&self) -> Result<bool, Thrown> {
        stream::feof(&self.stream)
    }

    /// `fgets()`: the next line, with its `\n`.
    ///
    /// # Errors
    ///
    /// PHP's `RuntimeException` at the end of the file.
    pub fn fgets(&self) -> Result<PhpString, Thrown> {
        if self.eof()? {
            return Err(runtime_exception(format!(
                "Cannot read from file {}",
                String::from_utf8_lossy(&self.pathname)
            )));
        }
        let mut line = Vec::new();
        while let Some(byte) = stream::fread(&self.stream, 1)? {
            let Some(&b) = byte.as_bytes().first() else {
                break;
            };
            line.push(b);
            if b == b'\n' {
                break;
            }
        }
        Ok(PhpString::from(line))
    }
}

impl PhpObject for FileObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class
            .eq_ignore_ascii_case(class.trim_start_matches('\\'))
            || is_one_of(FILE_OBJECT_TYPES, class)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getPathname",
            "getFilename",
            "openFile",
            "rewind",
            "eof",
            "fgets",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "getpathname" => Ok(bytes(&self.pathname)),
            "getfilename" => Ok(bytes(self.get_filename())),
            "openfile" => open_file(&self.pathname).map(Value::new_object),
            "rewind" => self.rewind().map(|()| Value::Null),
            "eof" => self.eof().map(Value::Bool),
            "fgets" => self.fgets().map(Value::String),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(file: &FileObject) -> Vec<u8> {
        let mut out = Vec::new();
        while !file.eof().unwrap() {
            out.extend_from_slice(file.fgets().unwrap().as_bytes());
        }
        out
    }

    #[test]
    fn data_uri_lines() {
        let file = FileObject::new(b"data:text/plain,a%0Ab%0A%0Ac").unwrap();
        assert_eq!(content(&file), b"a\nb\n\nc");
        assert!(file.fgets().is_err());
    }

    #[test]
    fn trailing_slashes() {
        let file = FileObject::new(b"data:text/plain,a/b//").unwrap();
        assert_eq!(file.get_pathname(), b"data:text/plain,a/b/");
        assert_eq!(content(&file), b"a/b//");
        let info = FileInfoObject::new(b"data:text/plain,a/b//".to_vec());
        assert_eq!(info.get_pathname(), b"data:text/plain,a/b");
    }

    #[test]
    fn open_failure() {
        let error = FileObject::new(b"data:text/plain;BASE64,YWJj").unwrap_err();
        assert_eq!(
            error.message.to_string_lossy(),
            "SplFileObject::__construct(data:text/plain;BASE64,YWJj): Failed to open stream: rfc2397: illegal parameter"
        );
    }
}

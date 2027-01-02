//! PHP's `\SplFileInfo` and `\SplFileObject` as PHP objects, for the
//! code that receives or creates them (a `File`'s `openFile()`, the
//! serializer's `DataUriNormalizer`). Only the methods those callers use
//! are here; the file is a stream of `php2rs_compatibility_tools::value::stream` (`fopen()` reads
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

use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::fs::{self, Stat};

/// `\SplFileInfo::class`.
pub const SPL_FILE_INFO: &str = "SplFileInfo";
/// `\SplFileObject::class`.
pub const SPL_FILE_OBJECT: &str = "SplFileObject";

/// The classes and interfaces a `\SplFileInfo` is an instance of.
pub(crate) const FILE_INFO_TYPES: &[&str] = &[SPL_FILE_INFO, "Stringable"];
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
#[derive(Debug)]
pub struct FileObject {
    class: String,
    pathname: Vec<u8>,
    stream: Resource,
    /// `setFlags()`.
    flags: AtomicI64,
    /// The lines `fgets()` has read since the last `rewind()`.
    line: AtomicI64,
}

impl Clone for FileObject {
    fn clone(&self) -> Self {
        Self {
            class: self.class.clone(),
            pathname: self.pathname.clone(),
            stream: self.stream.clone(),
            flags: AtomicI64::new(self.flags.load(Ordering::Relaxed)),
            line: AtomicI64::new(self.line.load(Ordering::Relaxed)),
        }
    }
}

/// The `\SplFileInfo` methods that read the path or the file system.
pub(crate) const FILE_INFO_METHODS: &[&str] = &[
    "getPath",
    "getFilename",
    "getBasename",
    "getPathname",
    "getExtension",
    "getRealPath",
    "getATime",
    "getMTime",
    "getCTime",
    "getInode",
    "getSize",
    "getPerms",
    "getOwner",
    "getGroup",
    "getType",
    "isWritable",
    "isReadable",
    "isExecutable",
    "isFile",
    "isDir",
    "isLink",
    "getLinkTarget",
];

/// `getPath()`: the part of `pathname` before its last `/` ("" without
/// one).
fn path_part(pathname: &[u8]) -> &[u8] {
    match pathname.iter().rposition(|&c| c == b'/') {
        Some(at) => &pathname[..at],
        None => b"",
    }
}

/// `getExtension()`: what follows the last `.` of the file name.
fn extension(pathname: &[u8]) -> &[u8] {
    let name = filename(pathname);
    name.iter()
        .rposition(|&c| c == b'.')
        .map_or(&b""[..], |at| &name[at + 1..])
}

/// `getBasename($suffix)`: the file name without `$suffix` when it ends
/// with it (and is longer).
fn basename<'a>(pathname: &'a [u8], suffix: &[u8]) -> &'a [u8] {
    let name = filename(pathname);
    if !suffix.is_empty() && name.len() > suffix.len() && name.ends_with(suffix) {
        &name[..name.len() - suffix.len()]
    } else {
        name
    }
}

fn int(n: i64) -> Value {
    Value::Int(n)
}

/// The `\SplFileInfo` method `name` (any case) of `pathname`, or `None`
/// for another method.
pub(crate) fn file_info_call(
    pathname: &[u8],
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let method = FILE_INFO_METHODS
        .iter()
        .find(|m| m.eq_ignore_ascii_case(name))?;
    let shown = String::from_utf8_lossy(pathname);
    let stat = |field: fn(&Stat) -> i64| {
        fs::stat(pathname).map(|s| int(field(&s))).ok_or_else(|| {
            runtime_exception(format!("SplFileInfo::{method}(): stat failed for {shown}"))
        })
    };
    let is =
        |test: fn(&Stat) -> bool| Ok(Value::Bool(fs::stat(pathname).is_some_and(|s| test(&s))));
    Some(match *method {
        "getPath" => Ok(bytes(path_part(pathname))),
        "getFilename" => Ok(bytes(filename(pathname))),
        "getBasename" => {
            let suffix = arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec());
            Ok(bytes(basename(pathname, &suffix)))
        }
        "getPathname" => Ok(bytes(pathname)),
        "getExtension" => Ok(bytes(extension(pathname))),
        "getRealPath" => Ok(fs::realpath(pathname).map_or(Value::Bool(false), |p| bytes(&p))),
        "getATime" => stat(|s| s.atime),
        "getMTime" => stat(|s| s.mtime),
        "getCTime" => stat(|s| s.ctime),
        "getInode" => stat(|s| s.ino),
        "getSize" => stat(|s| s.size),
        "getPerms" => stat(|s| i64::from(s.mode)),
        "getOwner" => stat(|s| s.uid),
        "getGroup" => stat(|s| s.gid),
        "getType" => match fs::lstat(pathname) {
            Some(s) if s.is_link() => Ok(Value::from("link")),
            Some(s) if s.is_dir() => Ok(Value::from("dir")),
            Some(_) => Ok(Value::from("file")),
            None => Err(runtime_exception(format!(
                "SplFileInfo::getType(): Lstat failed for {shown}"
            ))),
        },
        "isWritable" => Ok(Value::Bool(fs::is_writable(pathname))),
        "isReadable" => Ok(Value::Bool(fs::is_readable(pathname))),
        "isExecutable" => is(|s| s.mode & 0o111 != 0),
        "isFile" => is(Stat::is_file),
        "isDir" => is(Stat::is_dir),
        "isLink" => Ok(Value::Bool(fs::is_link(pathname))),
        "getLinkTarget" => fs::readlink(pathname).map(|t| bytes(&t)).map_err(|reason| {
            runtime_exception(format!("Unable to read link {shown}, error: {reason}"))
        }),
        _ => return None,
    })
}

/// `fstat()`: the 13 numbered entries, then the same by name; false for a
/// file the system cannot stat (a URL).
fn fstat(pathname: &[u8]) -> Value {
    let Some(s) = fs::stat(pathname) else {
        return Value::Bool(false);
    };
    let fields = [
        ("dev", s.dev),
        ("ino", s.ino),
        ("mode", i64::from(s.mode)),
        ("nlink", s.nlink),
        ("uid", s.uid),
        ("gid", s.gid),
        ("rdev", s.rdev),
        ("size", s.size),
        ("atime", s.atime),
        ("mtime", s.mtime),
        ("ctime", s.ctime),
        ("blksize", s.blksize),
        ("blocks", s.blocks),
    ];
    let mut array = PhpArray::new();
    for (index, (_, value)) in (0_i64..).zip(fields) {
        array.insert(index, int(value));
    }
    for (name, value) in fields {
        array.insert(name, int(value));
    }
    Value::Array(array)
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
        FILE_INFO_METHODS
            .iter()
            .chain(&["openFile", "__toString"])
            .map(|m| (*m).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "__tostring" => Ok(bytes(&self.pathname)),
            "openfile" => self.open_file().map(Value::new_object),
            _ => return file_info_call(&self.pathname, name, arguments),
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
            flags: AtomicI64::new(0),
            line: AtomicI64::new(0),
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
        self.line.store(0, Ordering::Relaxed);
        stream::rewind(&self.stream).map(|_| ())
    }

    /// `fseek($offset)`: 0, or -1 when it fails.
    ///
    /// # Errors
    ///
    /// PHP's error for a closed stream.
    pub fn fseek(&self, offset: i64) -> Result<i64, Thrown> {
        stream::fseek(&self.stream, offset, stream::SEEK_SET)
    }

    /// `fread($length)`: `Ok(None)` for PHP's `false`.
    ///
    /// # Errors
    ///
    /// PHP's error for a closed stream or a length below 1.
    pub fn fread(&self, length: i64) -> Result<Option<PhpString>, Thrown> {
        stream::fread(&self.stream, length)
    }

    /// `getFlags()`.
    pub fn flags(&self) -> i64 {
        self.flags.load(Ordering::Relaxed)
    }

    /// `setFlags($flags)`.
    pub fn set_flags(&self, flags: i64) {
        self.flags.store(flags, Ordering::Relaxed);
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
        self.line.fetch_add(1, Ordering::Relaxed);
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
        FILE_INFO_METHODS
            .iter()
            .chain(&[
                "openFile",
                "rewind",
                "eof",
                "fgets",
                "fread",
                "fseek",
                "key",
                "getFlags",
                "setFlags",
                "getMaxLineLen",
                "getCsvControl",
                "fstat",
            ])
            .map(|m| (*m).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "openfile" => open_file(&self.pathname).map(Value::new_object),
            "rewind" => self.rewind().map(|()| Value::Null),
            "eof" => self.eof().map(Value::Bool),
            "fgets" => self.fgets().map(Value::String),
            "fread" => self
                .fread(arguments.first().map_or(0, to_int))
                .map(|read| read.map_or(Value::Bool(false), Value::String)),
            "fseek" => self
                .fseek(arguments.first().map_or(0, to_int))
                .map(Value::Int),
            "key" => Ok(int(self.line.load(Ordering::Relaxed))),
            "getflags" => Ok(int(self.flags())),
            "setflags" => {
                self.set_flags(arguments.first().map_or(0, to_int));
                Ok(Value::Null)
            }
            "getmaxlinelen" => Ok(int(0)),
            "getcsvcontrol" => Ok(Value::Array(PhpArray::list(
                [",", "\"", "\\"].map(Value::from),
            ))),
            "fstat" => Ok(fstat(&self.pathname)),
            _ => return file_info_call(&self.pathname, name, arguments),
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

//! The methods of a [`Filesystem`] called by name on PHP values, as the
//! PHP-style code of an application calls them on the `filesystem` service.
//!
//! The content of `dumpFile()` and `appendToFile()` is a text here: a
//! stream resource is refused.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::iteration::{Keys, foreach};
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use crate::{Error, Filesystem, MirrorOptions, Owner};

const CLASS: &str = "Symfony\\Component\\Filesystem\\Filesystem";

/// The public methods of `Filesystem`.
pub const METHODS: &[&str] = &[
    "copy",
    "mkdir",
    "exists",
    "touch",
    "remove",
    "chmod",
    "chown",
    "chgrp",
    "rename",
    "symlink",
    "hardlink",
    "readlink",
    "makePathRelative",
    "mirror",
    "isAbsolutePath",
    "tempnam",
    "dumpFile",
    "appendToFile",
    "readFile",
];

/// `$filesystem->$method(...$arguments)`; `None` when the class has no
/// such method. Names of methods are compared without their case, as in
/// PHP.
pub fn call(
    filesystem: Filesystem,
    method: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let method = METHODS
        .iter()
        .find(|name| name.eq_ignore_ascii_case(method))?;
    let arguments = Arguments { method, arguments };
    Some(
        answer(filesystem, method, &arguments)
            .unwrap_or_else(|| action(filesystem, method, &arguments).map(|()| Value::Null)),
    )
}

/// The methods that return a value; `None` for a `void` method.
fn answer(
    filesystem: Filesystem,
    method: &str,
    arguments: &Arguments<'_>,
) -> Option<Result<Value, Thrown>> {
    let result = match method {
        "exists" => exists(filesystem, arguments),
        "readlink" => readlink(filesystem, arguments),
        "makePathRelative" => relative(filesystem, arguments),
        "isAbsolutePath" => arguments
            .text(0, "file")
            .map(|file| filesystem.is_absolute_path(&file).into()),
        "tempnam" => tempnam(filesystem, arguments),
        "readFile" => arguments
            .text(0, "filename")
            .and_then(|file| filesystem.read_file(&file).map_err(|error| thrown(&error)))
            .map(|content| bytes(&content)),
        _ => return None,
    };
    Some(result)
}

fn exists(filesystem: Filesystem, arguments: &Arguments<'_>) -> Result<Value, Thrown> {
    let files = arguments.paths(0, "files")?;
    let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
    Ok(filesystem
        .exists(&files)
        .map_err(|error| thrown(&error))?
        .into())
}

fn readlink(filesystem: Filesystem, arguments: &Arguments<'_>) -> Result<Value, Thrown> {
    let path = arguments.text(0, "path")?;
    let target = if arguments.flag(1) {
        filesystem
            .readlink_canonicalize(&path)
            .map_err(|error| thrown(&error))?
    } else {
        filesystem.readlink(&path)
    };
    Ok(target.map_or(Value::Null, |target| bytes(&target)))
}

fn relative(filesystem: Filesystem, arguments: &Arguments<'_>) -> Result<Value, Thrown> {
    let end = arguments.text(0, "endPath")?;
    let start = arguments.text(1, "startPath")?;
    let path = filesystem.make_path_relative(&end, &start);
    Ok(bytes(&path.map_err(|error| thrown(&error))?))
}

fn tempnam(filesystem: Filesystem, arguments: &Arguments<'_>) -> Result<Value, Thrown> {
    let dir = arguments.text(0, "dir")?;
    let prefix = arguments.text(1, "prefix")?;
    let suffix = match arguments.get(2) {
        None => Vec::new(),
        Some(_) => arguments.text(2, "suffix")?,
    };
    let name = filesystem.tempnam_with_suffix(&dir, &prefix, &suffix);
    Ok(bytes(&name.map_err(|error| thrown(&error))?))
}

fn bytes(text: &[u8]) -> Value {
    PhpString::from(text).into()
}

/// The methods that return `void`.
fn action(filesystem: Filesystem, method: &str, arguments: &Arguments<'_>) -> Result<(), Thrown> {
    let done = match method {
        "copy" => filesystem.copy(
            &arguments.text(0, "originFile")?,
            &arguments.text(1, "targetFile")?,
            arguments.flag(2),
        ),
        "mkdir" => filesystem.mkdir_all(arguments.paths(0, "dirs")?, arguments.mode(1, 0o777)),
        "touch" => filesystem.touch(
            arguments.paths(0, "files")?,
            arguments.integer(1),
            arguments.integer(2),
        ),
        "remove" => {
            let files = arguments.paths(0, "files")?;
            let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
            filesystem.remove(&files)
        }
        "chmod" => chmod(filesystem, arguments)?,
        "chown" | "chgrp" => return set_owner(filesystem, method, arguments),
        "rename" => filesystem.rename(
            &arguments.text(0, "origin")?,
            &arguments.text(1, "target")?,
            arguments.flag(2),
        ),
        "symlink" => filesystem.symlink(
            &arguments.text(0, "originDir")?,
            &arguments.text(1, "targetDir")?,
        ),
        "hardlink" => {
            let targets = arguments.paths(1, "targetFiles")?;
            let targets: Vec<&[u8]> = targets.iter().map(Vec::as_slice).collect();
            filesystem.hardlink(&arguments.text(0, "originFile")?, &targets)
        }
        "mirror" => return mirror(filesystem, arguments),
        "dumpFile" => filesystem.dump_file(&arguments.text(0, "filename")?, &arguments.content()?),
        _ => filesystem.append_to_file(
            &arguments.text(0, "filename")?,
            &arguments.content()?,
            arguments.flag(2),
        ),
    };
    done.map_err(|error| thrown(&error))
}

fn chmod(filesystem: Filesystem, arguments: &Arguments<'_>) -> Result<Result<(), Error>, Thrown> {
    let files = arguments.paths(0, "files")?;
    let (mode, umask) = (arguments.mode(1, 0), arguments.mode(2, 0));
    if arguments.flag(3) {
        return Ok(filesystem.chmod_recursive(files, mode, umask));
    }
    let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
    Ok(filesystem.chmod(&files, mode, umask))
}

/// `chown()` and `chgrp()`: an `int` is an id, a text is a name.
fn set_owner(
    filesystem: Filesystem,
    method: &str,
    arguments: &Arguments<'_>,
) -> Result<(), Thrown> {
    let files = arguments.paths(0, "files")?;
    let name;
    let owner = if let Some(Value::Int(id)) = arguments.get(1) {
        Owner::Id(u32::try_from(*id).unwrap_or(u32::MAX))
    } else {
        name = arguments.text(1, if method == "chown" { "user" } else { "group" })?;
        Owner::Name(&name)
    };
    let recursive = arguments.flag(2);
    if method == "chown" {
        filesystem.chown(files, owner, recursive)
    } else {
        filesystem.chgrp(files, owner, recursive)
    }
    .map_err(|error| thrown(&error))
}

fn mirror(filesystem: Filesystem, arguments: &Arguments<'_>) -> Result<(), Thrown> {
    let origin = arguments.text(0, "originDir")?;
    let target = arguments.text(1, "targetDir")?;
    let none = PhpArray::new();
    let options = arguments.get(3).and_then(Value::as_array).unwrap_or(&none);
    let option = |name: &str| options.get(&Key::from(name)).map(Value::is_truthy);
    let options = MirrorOptions {
        r#override: option("override").unwrap_or_default(),
        follow_symlinks: option("follow_symlinks"),
        copy_on_windows: option("copy_on_windows"),
        delete: option("delete").unwrap_or_default(),
    };
    if arguments.get(2).is_none() {
        return filesystem
            .mirror(&origin, &target, None, options)
            .map_err(|error| thrown(&error));
    }
    let mut paths = arguments.paths(2, "iterator")?.into_iter().map(Ok);
    filesystem
        .mirror(&origin, &target, Some(&mut paths), options)
        .map_err(|error| thrown(&error))
}

/// The exception object of `error`, with the path of an `IOException`.
fn thrown(error: &Error) -> Thrown {
    let mut thrown = Thrown::new(error.class().name(), error.message(), 0);
    if let Some(path) = error.path() {
        thrown.properties.insert("path", bytes(path));
    }
    thrown
}

/// The arguments of a call of `method`.
struct Arguments<'a> {
    method: &'a str,
    arguments: &'a [Value],
}

impl Arguments<'_> {
    /// The argument at `position`; `None` when it is absent or `null`.
    fn get(&self, position: usize) -> Option<&Value> {
        self.arguments
            .get(position)
            .filter(|value| !matches!(value, Value::Null))
    }

    fn flag(&self, position: usize) -> bool {
        self.get(position).is_some_and(Value::is_truthy)
    }

    fn integer(&self, position: usize) -> Option<i64> {
        self.get(position).map(to_int)
    }

    /// The bits of a file mode; `default` when it is absent.
    fn mode(&self, position: usize, default: u32) -> u32 {
        self.integer(position).map_or(default, |mode| {
            u32::try_from(mode & 0o7777).unwrap_or(default)
        })
    }

    /// A `string` parameter.
    fn text(&self, position: usize, name: &str) -> Result<Vec<u8>, Thrown> {
        self.get(position)
            .and_then(Value::to_php_string_or_stringable)
            .map(|text| text.as_bytes().to_vec())
            .ok_or_else(|| self.type_error(position, name, "string"))
    }

    /// `$content` of `dumpFile()` and `appendToFile()`.
    fn content(&self) -> Result<Vec<u8>, Thrown> {
        match self.arguments.get(1) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Array(_)) => Err(Thrown::new(
                "TypeError",
                format!(
                    "Argument 2 passed to \"{CLASS}::{}()\" must be string or resource, array given.",
                    self.method
                ),
                0,
            )),
            Some(_) => self.text(1, "content"),
        }
    }

    /// A `string|iterable` parameter.
    fn paths(&self, position: usize, name: &str) -> Result<Vec<Vec<u8>>, Thrown> {
        let path = |value: &Value| {
            value
                .to_php_string_or_stringable()
                .map(|text| text.as_bytes().to_vec())
                .ok_or_else(|| self.type_error(position, name, "string"))
        };
        match self.get(position) {
            Some(Value::Array(paths)) => paths.values().map(path).collect(),
            Some(value) => {
                let paths = value
                    .as_object()
                    .and_then(|object| foreach(&**object, Keys::Without));
                match paths {
                    Some(paths) => paths?.map(|entry| path(&entry?.1)).collect(),
                    None => value
                        .to_php_string_or_stringable()
                        .map(|text| vec![text.as_bytes().to_vec()])
                        .ok_or_else(|| self.type_error(position, name, "Traversable|array|string")),
                }
            }
            None => Err(self.type_error(position, name, "Traversable|array|string")),
        }
    }

    fn type_error(&self, position: usize, name: &str, ty: &str) -> Thrown {
        let given = self
            .arguments
            .get(position)
            .map_or_else(|| "null".to_owned(), Value::debug_type);
        Thrown::new(
            "TypeError",
            format!(
                "{CLASS}::{}(): Argument #{} (${name}) must be of type {ty}, {given} given",
                self.method,
                position + 1,
            ),
            0,
        )
    }
}

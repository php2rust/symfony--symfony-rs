//! Port of Symfony\Component\Process\ExecutableFinder.php: finds an
//! executable by name in `PATH` and extra directories, then with
//! `command -v`.
//!
//! On Windows, as upstream: cmd.exe's built-in commands are returned as
//! they are, `PATHEXT`'s suffixes are tried, `;` separates `PATH`
//! entries, any file found counts (PHP's `is_executable()` there looks at
//! the extension only) and `command -v` is not asked.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process ExecutableFinder.php

use php2rs_compatibility_tools::value::path::{basename, pathinfo_extension, to_path};

use crate::env;

/// `ExecutableFinder`.
#[derive(Debug, Clone, Default)]
pub struct ExecutableFinder {
    suffixes: Vec<String>,
}

/// `is_file($file)`.
fn is_file(path: &[u8]) -> bool {
    to_path(path).is_some_and(|p| p.is_file())
}

/// `is_dir($dir)`.
fn is_dir(path: &[u8]) -> bool {
    to_path(path).is_some_and(|p| p.is_dir())
}

/// `is_executable($file)`: `access(X_OK)`, as PHP asks it.
#[cfg(unix)]
pub(crate) fn is_executable(path: &[u8]) -> bool {
    to_path(path)
        .is_some_and(|p| p.exists() && rustix::fs::access(&p, rustix::fs::Access::EXEC_OK).is_ok())
}

/// `is_executable($file)` on Windows: a file whose extension is `exe`,
/// `com`, `bat` or `cmd`, as PHP decides it there.
#[cfg(not(unix))]
pub(crate) fn is_executable(path: &[u8]) -> bool {
    let extension = pathinfo_extension(path).to_ascii_lowercase();
    is_file(path) && [&b"exe"[..], b"com", b"bat", b"cmd"].contains(&extension.as_slice())
}

/// `'\\' === \DIRECTORY_SEPARATOR`.
const WINDOWS: bool = cfg!(windows);

/// `ExecutableFinder::CMD_BUILTINS`: cmd.exe's built-in commands.
const CMD_BUILTINS: &[&str] = &[
    "assoc", "break", "call", "cd", "chdir", "cls", "color", "copy", "date", "del", "dir", "echo",
    "endlocal", "erase", "exit", "for", "ftype", "goto", "help", "if", "label", "md", "mkdir",
    "mklink", "move", "path", "pause", "popd", "prompt", "pushd", "rd", "rem", "ren", "rename",
    "rmdir", "set", "setlocal", "shift", "start", "time", "title", "type", "ver", "vol",
];

impl ExecutableFinder {
    pub fn new() -> Self {
        Self::default()
    }

    /// `setSuffixes($suffixes)`: replaces the default suffixes.
    pub fn set_suffixes(&mut self, suffixes: Vec<String>) {
        self.suffixes = suffixes;
    }

    /// `addSuffix($suffix)`: a suffix to try, dot included (`.foo`).
    pub fn add_suffix(&mut self, suffix: impl Into<String>) {
        self.suffixes.push(suffix.into());
    }

    /// `find($name, $default, $extraDirs)`.
    pub fn find(&self, name: &str, default: Option<&str>, extra_dirs: &[&str]) -> Option<String> {
        // windows built-in commands that are present in cmd.exe should not
        // be resolved using PATH as they do not exist as exes
        if WINDOWS && CMD_BUILTINS.contains(&name.to_ascii_lowercase().as_str()) {
            return Some(name.to_owned());
        }
        let path = env::getenv("PATH")
            .filter(|p| !p.is_empty())
            .or_else(|| env::getenv("Path").filter(|p| !p.is_empty()))
            .unwrap_or_default();
        let separator = if WINDOWS { b';' } else { b':' };
        let mut dirs: Vec<Vec<u8>> = path
            .split(|b| *b == separator)
            .map(<[u8]>::to_vec)
            .collect();
        dirs.extend(extra_dirs.iter().map(|d| d.as_bytes().to_vec()));

        let mut own: Vec<String> = self.suffixes.clone();
        if WINDOWS {
            let path_ext = env::getenv("PATHEXT")
                .map_or_else(String::new, |p| String::from_utf8_lossy(&p).into_owned());
            if path_ext.is_empty() {
                own.extend([".exe", ".bat", ".cmd", ".com"].map(str::to_owned));
            } else {
                own.extend(path_ext.split(';').map(str::to_owned));
            }
        }
        let mut suffixes: Vec<&str> = Vec::new();
        if pathinfo_extension(name.as_bytes()).is_empty() {
            suffixes.extend(own.iter().map(String::as_str));
            suffixes.push("");
        } else {
            suffixes.push("");
            suffixes.extend(own.iter().map(String::as_str));
        }
        for suffix in &suffixes {
            for dir in &dirs {
                let dir: &[u8] = if dir.is_empty() { b"." } else { dir };
                let mut file = dir.to_vec();
                file.push(if WINDOWS { b'\\' } else { b'/' });
                file.extend_from_slice(name.as_bytes());
                file.extend_from_slice(suffix.as_bytes());
                if is_file(&file) && (WINDOWS || is_executable(&file)) {
                    return Some(String::from_utf8_lossy(&file).into_owned());
                }
                let mut wanted = name.as_bytes().to_vec();
                wanted.extend_from_slice(suffix.as_bytes());
                if !is_dir(dir) && basename(dir) == wanted.as_slice() && is_executable(dir) {
                    return Some(String::from_utf8_lossy(dir).into_owned());
                }
            }
        }

        if WINDOWS || name.contains('/') {
            return default.map(str::to_owned);
        }

        // exec('command -v -- '.escapeshellarg($name)): the last line of
        // the output; `substr($execResult, 0, strpos($execResult, \PHP_EOL)
        // ?: null)` keeps it whole, as exec() strips the newline.
        let quoted = format!("'{}'", name.replace('\'', "'\\''"));
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("command -v -- {quoted}"))
            .env_clear()
            .envs(env::getenv_all_os())
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output();
        if let Ok(output) = output {
            let text = String::from_utf8_lossy(&output.stdout);
            let last = text.lines().last().unwrap_or("").trim_end().to_owned();
            if !last.is_empty() && is_executable(last.as_bytes()) {
                return Some(last);
            }
        }
        default.map(str::to_owned)
    }
}

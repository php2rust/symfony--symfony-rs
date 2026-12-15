//! Port of Symfony\Component\Process\ExecutableFinder.php: finds an
//! executable by name in `PATH` and extra directories, then with
//! `command -v`.
//!
//! The port runs on Unix rules (`/` separator, `:` between `PATH`
//! entries, executable bits): Windows' `PATHEXT` suffixes and cmd.exe
//! built-ins are not looked at.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process ExecutableFinder.php

use php_value::path::{basename, pathinfo_extension, to_path};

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
pub(crate) fn is_executable(path: &[u8]) -> bool {
    to_path(path)
        .is_some_and(|p| p.exists() && rustix::fs::access(&p, rustix::fs::Access::EXEC_OK).is_ok())
}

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
        let path = env::getenv("PATH")
            .filter(|p| !p.is_empty())
            .or_else(|| env::getenv("Path").filter(|p| !p.is_empty()))
            .unwrap_or_default();
        let mut dirs: Vec<Vec<u8>> = path.split(|b| *b == b':').map(<[u8]>::to_vec).collect();
        dirs.extend(extra_dirs.iter().map(|d| d.as_bytes().to_vec()));

        let mut suffixes: Vec<&str> = Vec::new();
        if pathinfo_extension(name.as_bytes()).is_empty() {
            suffixes.extend(self.suffixes.iter().map(String::as_str));
            suffixes.push("");
        } else {
            suffixes.push("");
            suffixes.extend(self.suffixes.iter().map(String::as_str));
        }
        for suffix in &suffixes {
            for dir in &dirs {
                let dir: &[u8] = if dir.is_empty() { b"." } else { dir };
                let mut file = dir.to_vec();
                file.push(b'/');
                file.extend_from_slice(name.as_bytes());
                file.extend_from_slice(suffix.as_bytes());
                if is_file(&file) && is_executable(&file) {
                    return Some(String::from_utf8_lossy(&file).into_owned());
                }
                let mut wanted = name.as_bytes().to_vec();
                wanted.extend_from_slice(suffix.as_bytes());
                if !is_dir(dir) && basename(dir) == wanted.as_slice() && is_executable(dir) {
                    return Some(String::from_utf8_lossy(dir).into_owned());
                }
            }
        }

        if name.contains('/') {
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

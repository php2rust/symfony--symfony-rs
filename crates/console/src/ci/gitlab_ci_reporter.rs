//! Port of Symfony\Component\Console\CI\GitlabCiReporter.php (symfony/console
//! 8.2): issues in GitLab's Code Quality report format, a JSON array that
//! GitLab CI/CD reads as an artifact (`artifacts:reports:codequality`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console CI/GitlabCiReporter.php

use std::path::MAIN_SEPARATOR;

use php2rs_compatibility_tools::hash::{Output, hash};
use php2rs_compatibility_tools::value::json::{
    EncodeFailure, JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, encode,
};
use php2rs_compatibility_tools::value::path::realpath;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};

use crate::env::getenv;
use crate::exception::{ConsoleError, Result};
use crate::output::output::{OUTPUT_RAW, OutputInterface};

/// `GitlabCiReporter`: collects issues, then [`write`](Self::write)s them.
pub struct GitlabCiReporter<'a> {
    output: &'a mut dyn OutputInterface,
    check_name: String,
    issues: Vec<Value>,
}

impl<'a> GitlabCiReporter<'a> {
    /// `new GitlabCiReporter($output)`, with the check name `lint`.
    pub fn new(output: &'a mut dyn OutputInterface) -> Self {
        Self::with_check_name(output, "lint")
    }

    /// `new GitlabCiReporter($output, $checkName)`.
    pub fn with_check_name(output: &'a mut dyn OutputInterface, check_name: &str) -> Self {
        Self {
            output,
            check_name: check_name.to_owned(),
            issues: Vec::new(),
        }
    }

    /// `isGitlabCiEnvironment()`: `getenv('GITLAB_CI')` is set.
    pub fn is_gitlab_ci_environment() -> bool {
        getenv("GITLAB_CI").is_some()
    }

    /// `error($description, $file, $line)`.
    pub fn error(&mut self, description: &[u8], file: Option<&[u8]>, line: Option<i64>) {
        self.log("major", description, file, line);
    }

    /// `warning($description, $file, $line)`.
    pub fn warning(&mut self, description: &[u8], file: Option<&[u8]>, line: Option<i64>) {
        self.log("minor", description, file, line);
    }

    /// `info($description, $file, $line)`.
    pub fn info(&mut self, description: &[u8], file: Option<&[u8]>, line: Option<i64>) {
        self.log("info", description, file, line);
    }

    /// `write()`: the collected issues as a JSON array to the output.
    pub fn write(&mut self) -> Result<()> {
        let issues = Value::Array(PhpArray::list(self.issues.iter().cloned()));
        let flags = JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE;
        let encoded = encode(&issues, flags, 512).map_err(|e| {
            ConsoleError::Runtime(match e {
                EncodeFailure::Json { error, .. } => error.message().to_owned(),
                EncodeFailure::Thrown(thrown) => thrown.message.to_string_lossy().into_owned(),
            })
        })?;
        self.output
            .write_messages(&[&encoded.json.unwrap_or_default()], true, OUTPUT_RAW)
    }

    fn log(&mut self, severity: &str, description: &[u8], file: Option<&[u8]>, line: Option<i64>) {
        let path = repository_path(file.unwrap_or_default());
        let begin_line = line.unwrap_or(1);
        let key = [
            self.check_name.as_bytes(),
            &path,
            begin_line.to_string().as_bytes(),
            description,
        ]
        .join(&b'|');
        // PHP always has the algorithm
        let fingerprint = hash(b"xxh3", &key, Output::Hex).unwrap_or_default();

        self.issues.push(Value::Array(php_array![
            "description" => PhpString::from(description),
            "check_name" => self.check_name.as_str(),
            "fingerprint" => fingerprint,
            "severity" => severity,
            "location" => php_array![
                "path" => PhpString::from(path),
                "lines" => php_array!["begin" => begin_line],
            ],
        ]));
    }
}

/// `getRepositoryPath()`: GitLab expects a path relative to the root of
/// the repository, without any `./` prefix.
fn repository_path(file: &[u8]) -> Vec<u8> {
    if file.is_empty() || file.contains(&0) {
        return file.to_vec();
    }
    // `getenv('CI_PROJECT_DIR') ?: '.'`
    let root = getenv("CI_PROJECT_DIR")
        .filter(|root| !root.is_empty() && root != "0")
        .unwrap_or_else(|| ".".to_owned());
    let relative = realpath(file)
        .zip(realpath(root.as_bytes()))
        .and_then(|(path, root)| {
            let rest = path.strip_prefix(root.as_slice())?;
            rest.strip_prefix(b"/")
                .or_else(|| rest.strip_prefix(MAIN_SEPARATOR.to_string().as_bytes()))
                .map(<[u8]>::to_vec)
        });
    relative.map_or_else(
        || file.to_vec(),
        |path| {
            path.into_iter()
                .map(|b| {
                    if char::from(b) == MAIN_SEPARATOR {
                        b'/'
                    } else {
                        b
                    }
                })
                .collect()
        },
    )
}

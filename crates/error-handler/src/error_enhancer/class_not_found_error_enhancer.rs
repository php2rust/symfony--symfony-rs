//! Port of Symfony\Component\ErrorHandler\ErrorEnhancer\ClassNotFoundErrorEnhancer.php.
//!
//! The candidates come from the Composer class loaders registered in
//! [`crate::engine`] (`spl_autoload_functions()`, also inside a debug
//! class loader): their PSR-0 and PSR-4 directories are searched for
//! `<Class>.php`, and a candidate name counts when the class is declared.
//! Upstream also `require_once`s the file before a second look; in a
//! converted application its classes are compiled in, so the first look
//! already sees them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorEnhancer/ClassNotFoundErrorEnhancer.php

use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};

use php2rs_compatibility_tools::value::Thrown;

use super::ErrorEnhancerInterface;
use crate::engine::{self, Autoloader, ClassKind};
use crate::error::{self, CLASS_NOT_FOUND_ERROR, FATAL_ERROR};

/// `ClassNotFoundErrorEnhancer`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ClassNotFoundErrorEnhancer;

impl ErrorEnhancerInterface for ClassNotFoundErrorEnhancer {
    fn enhance(&self, error: &Thrown) -> Option<Thrown> {
        let message = if error::instance_of(error, FATAL_ERROR) {
            match error::get_error(error)
                .get(&php2rs_compatibility_tools::value::Key::from("message"))
            {
                Some(php2rs_compatibility_tools::value::Value::String(message)) => {
                    message.as_bytes().to_vec()
                }
                _ => Vec::new(),
            }
        } else {
            error.message.as_bytes().to_vec()
        };
        let pattern = php2rs_compatibility_tools::regex::Pcre::new(
            br#"/^(Class|Interface|Trait) ['"]([^'"]+)['"] not found$/"#,
        )
        .ok()?;
        let groups = pattern.captures_from(&message, 0).ok()??;
        let group = |i: usize| {
            groups
                .get(i)
                .copied()
                .flatten()
                .map_or_else(String::new, |(s, e)| {
                    String::from_utf8_lossy(&message[s..e]).into_owned()
                })
        };
        let type_name = group(1).to_ascii_lowercase();
        let fully_qualified_class_name = group(2);

        let (class_name, mut message, mut tail) = match fully_qualified_class_name.rfind('\\') {
            Some(i) => (
                fully_qualified_class_name[i + 1..].to_owned(),
                format!(
                    "Attempted to load {type_name} \"{}\" from namespace \"{}\".",
                    &fully_qualified_class_name[i + 1..],
                    &fully_qualified_class_name[..i]
                ),
                " for another namespace?".to_owned(),
            ),
            None => (
                fully_qualified_class_name.clone(),
                format!(
                    "Attempted to load {type_name} \"{fully_qualified_class_name}\" from the global namespace."
                ),
                "?".to_owned(),
            ),
        };

        let mut candidates = class_candidates(&class_name);
        if let Some(last) = candidates.pop() {
            let last = format!("{last}\"?");
            tail = if candidates.is_empty() {
                format!(" for \"{last}")
            } else {
                format!(" for e.g. \"{}\" or \"{last}", candidates.join("\", \""))
            };
        }
        message.push_str("\nDid you forget a \"use\" statement");
        message.push_str(&tail);

        Some(error::enhanced_error(
            CLASS_NOT_FOUND_ERROR,
            message.as_bytes(),
            error,
        ))
    }
}

/// `getClassCandidates($class)`.
fn class_candidates(class: &str) -> Vec<String> {
    let mut classes: Vec<String> = Vec::new();
    for autoloader in engine::spl_autoload_functions() {
        let autoloader = match autoloader {
            Autoloader::Debug(debug) => debug.get_class_loader().clone(),
            other => other,
        };
        let Autoloader::Composer(loader) = autoloader else {
            continue;
        };
        for (prefix, paths) in loader
            .get_prefixes()
            .iter()
            .chain(loader.get_prefixes_psr4())
        {
            for path in paths {
                for found in find_class_in_path(path, class, prefix) {
                    if !classes.contains(&found) {
                        classes.push(found);
                    }
                }
            }
        }
    }
    classes
}

/// `findClassInPath($path, $class, $prefix)`.
fn find_class_in_path(path: &Path, class: &str, prefix: &str) -> Vec<String> {
    let translated: String = prefix
        .chars()
        .map(|c| if c == '\\' || c == '_' { '/' } else { c })
        .collect();
    let with_prefix = path.join(&translated);
    let Some(dir) = std::fs::canonicalize(&with_prefix)
        .or_else(|_| {
            std::fs::canonicalize(
                path.join(
                    Path::new(&translated)
                        .parent()
                        .unwrap_or_else(|| Path::new("")),
                ),
            )
        })
        .or_else(|_| std::fs::canonicalize(path))
        .ok()
        .filter(|p| p.is_dir())
    else {
        return Vec::new();
    };

    let filename = format!("{class}.php");
    let mut classes = Vec::new();
    let mut files = Vec::new();
    collect_files(&dir, &mut files);
    for file in files {
        if file
            .file_name()
            .is_some_and(|name| name.to_string_lossy() == filename)
            && let Some(found) = convert_file_to_class(&dir, &file, prefix)
        {
            classes.push(found);
        }
    }
    classes
}

/// The files under `dir`, as `RecursiveDirectoryIterator` lists them
/// (leaves only); a directory that cannot be read is skipped.
fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// `convertFileToClass($path, $file, $prefix)`.
fn convert_file_to_class(path: &Path, file: &Path, prefix: &str) -> Option<String> {
    let path = String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(path))
        .into_owned();
    let file = String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(file))
        .into_owned();
    let namespaced_class = file
        .replace(&format!("{path}{MAIN_SEPARATOR_STR}"), "")
        .replace(".php", "")
        .replace('/', "\\");
    let mut candidates = vec![
        namespaced_class.clone(),
        format!("{prefix}{namespaced_class}"),
        format!("{prefix}\\{namespaced_class}"),
        namespaced_class.replace('\\', "_"),
        format!("{prefix}{namespaced_class}").replace('\\', "_"),
        format!("{prefix}\\{namespaced_class}").replace('\\', "_"),
    ];
    if !prefix.is_empty() {
        candidates.retain(|candidate| candidate.starts_with(prefix));
    }
    candidates.into_iter().find(|candidate| {
        engine::class_exists(candidate, ClassKind::Class)
            || engine::class_exists(candidate, ClassKind::Interface)
            || engine::class_exists(candidate, ClassKind::Trait)
    })
}

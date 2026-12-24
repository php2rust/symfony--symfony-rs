//! Port of Symfony\Component\VarDumper\Dumper\ContextProvider\SourceContextProvider.php.
//!
//! Upstream reads `debug_backtrace()` for the file and line `dump()` was
//! called from. Rust has no PHP backtrace: the place is the one
//! `VarDumper::dump()` or `ContextualizedDumper::dump()` recorded
//! ([`super::with_dump_location`]), else the caller of
//! [`SourceContextProvider::get_context_at`]. The file is the path rustc
//! records (as `file!()`), relative to the workspace, where PHP has an
//! absolute path. Twig template frames (the
//! template name, line and excerpt) are not found this way: `file_excerpt`
//! is always `false`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Dumper/ContextProvider/SourceContextProvider.php

use std::fmt;
use std::panic::Location;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{ContextProviderInterface, dump_location};

/// A `FileLinkFormatter`: the link of a file and line, if it makes one.
pub type FileLinkFormatter = Box<dyn Fn(&str, i64) -> Option<String> + Send + Sync>;

/// `SourceContextProvider`.
pub struct SourceContextProvider {
    #[expect(
        dead_code,
        reason = "upstream's charset only encodes Twig excerpts, not found here"
    )]
    charset: Option<String>,
    project_dir: Option<String>,
    file_link_formatter: Option<FileLinkFormatter>,
}

impl fmt::Debug for SourceContextProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SourceContextProvider")
            .field("project_dir", &self.project_dir)
            .finish_non_exhaustive()
    }
}

impl Default for SourceContextProvider {
    fn default() -> Self {
        Self::new(None, None, None)
    }
}

impl SourceContextProvider {
    /// `new SourceContextProvider($charset, $projectDir,
    /// $fileLinkFormatter)`.
    pub fn new(
        charset: Option<&str>,
        project_dir: Option<&str>,
        file_link_formatter: Option<FileLinkFormatter>,
    ) -> Self {
        Self {
            charset: charset.map(str::to_owned),
            project_dir: project_dir.map(str::to_owned),
            file_link_formatter,
        }
    }

    /// `getContext()` with the caller's location as the fallback place.
    #[track_caller]
    pub fn get_context_at(&self) -> PhpArray {
        let location = dump_location().unwrap_or_else(Location::caller);
        self.context_of(location.file(), i64::from(location.line()))
    }

    fn context_of(&self, file: &str, line: i64) -> PhpArray {
        let name = if file == "-" || file == "Standard input code" {
            "Standard input code".to_owned()
        } else {
            let normalized = file.replace('\\', "/");
            normalized
                .rsplit_once('/')
                .map_or(normalized.as_str(), |(_, n)| n)
                .to_owned()
        };
        let mut context = PhpArray::new();
        context.insert("name", Value::from(name.as_str()));
        context.insert("file", Value::from(file));
        context.insert("line", Value::Int(line));
        context.insert("file_excerpt", Value::Bool(false));
        if let Some(dir) = &self.project_dir {
            context.insert("project_dir", Value::from(dir.as_str()));
            if let Some(rest) = file.strip_prefix(dir.as_str()) {
                context.insert(
                    "file_relative",
                    Value::from(rest.trim_start_matches(std::path::MAIN_SEPARATOR)),
                );
            }
        }
        if let Some(link) = self
            .file_link_formatter
            .as_ref()
            .and_then(|format| format(file, line))
            .filter(|link| !link.is_empty())
        {
            context.insert("file_link", Value::from(link.as_str()));
        }
        context
    }
}

impl ContextProviderInterface for SourceContextProvider {
    fn class(&self) -> &'static str {
        crate::cloner::data::SOURCE_CONTEXT_PROVIDER
    }

    #[track_caller]
    fn get_context(&self) -> Option<PhpArray> {
        Some(self.get_context_at())
    }
}

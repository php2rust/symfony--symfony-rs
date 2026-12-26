//! Port of Symfony\Component\Finder\Iterator\ExcludeDirectoryFilterIterator.php.
//!
//! Finder always gives it a recursive iterator, which is the only shape
//! ported (`$isRecursive` is true).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/finder Iterator/ExcludeDirectoryFilterIterator.php

use std::collections::HashSet;
use std::sync::Arc;

use super::RecursiveFileIterator;
use super::custom_filter_iterator::Filter;
use super::vcs_ignored_filter_iterator::VcsIgnoredFilter;
use crate::exception::Error;
use crate::pcre::{Pcre, preg_quote};
use crate::spl_file_info::{FileInfo, SplFileInfo};

/// A directory to exclude, a prune callback, or the files git ignores
/// (upstream's `acceptFile(...)` callback, which can throw).
#[derive(Clone)]
pub enum Exclusion {
    Directory(Vec<u8>),
    Prune(Filter<SplFileInfo>),
    VcsIgnored(VcsIgnoredFilter),
}

pub struct ExcludeDirectoryFilterIterator<R> {
    iterator: R,
    excluded_dirs: Arc<HashSet<Vec<u8>>>,
    excluded_pattern: Option<Arc<Pcre>>,
    excluded_root_pattern: Option<Arc<Pcre>>,
    prune_filters: Arc<Vec<Filter<SplFileInfo>>>,
    vcs_ignored_filter: Option<VcsIgnoredFilter>,
}

/// `$start.implode('|', $patterns).')(?:/|$)#'`, or `None` without patterns.
fn any_of(start: &[u8], patterns: &[Vec<u8>]) -> Result<Option<Arc<Pcre>>, Error> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut pattern = start.to_vec();
    pattern.extend(patterns.join(&b'|'));
    pattern.extend_from_slice(b")(?:/|$)#");
    Ok(Some(Arc::new(Pcre::new(&pattern)?)))
}

impl<R: RecursiveFileIterator> ExcludeDirectoryFilterIterator<R> {
    pub fn new(iterator: R, directories: Vec<Exclusion>) -> Result<Self, Error> {
        let mut patterns: Vec<Vec<u8>> = Vec::new();
        let mut root_patterns: Vec<Vec<u8>> = Vec::new();
        let mut excluded_dirs = HashSet::new();
        let mut prune_filters = Vec::new();
        let mut vcs_ignored_filter = None;
        for directory in directories {
            match directory {
                Exclusion::Prune(f) => prune_filters.push(f),
                Exclusion::VcsIgnored(f) => vcs_ignored_filter = Some(f),
                Exclusion::Directory(d) => {
                    let mut end = d.len();
                    while end > 0 && d[end - 1] == b'/' {
                        end -= 1;
                    }
                    let d = d[..end].to_vec();
                    if let Some(d) = d.strip_prefix(b"/") {
                        root_patterns.push(preg_quote(d, Some(b'#')));
                    } else if d.contains(&b'/') {
                        patterns.push(preg_quote(&d, Some(b'#')));
                    } else {
                        excluded_dirs.insert(d);
                    }
                }
            }
        }
        Ok(Self {
            iterator,
            excluded_dirs: Arc::new(excluded_dirs),
            excluded_pattern: any_of(b"#(?:^|/)(?:", &patterns)?,
            excluded_root_pattern: any_of(b"#^(?:", &root_patterns)?,
            prune_filters: Arc::new(prune_filters),
            vcs_ignored_filter,
        })
    }

    fn accept(&self, file: &SplFileInfo) -> Result<bool, Error> {
        if self.excluded_dirs.contains(file.get_filename()) && file.is_dir() {
            return Ok(false);
        }
        if self.excluded_pattern.is_some() || self.excluded_root_pattern.is_some() {
            let path = if file.is_dir() {
                file.get_relative_pathname()
            } else {
                file.get_relative_path()
            };
            let path: Vec<u8> = path
                .iter()
                .map(|&c| if c == b'\\' { b'/' } else { c })
                .collect();
            for pattern in [&self.excluded_pattern, &self.excluded_root_pattern]
                .into_iter()
                .flatten()
            {
                if pattern
                    .is_match(&path)
                    .map_err(|e| Error::Runtime(e.to_string()))?
                {
                    return Ok(false);
                }
            }
        }
        if (!self.prune_filters.is_empty() || self.vcs_ignored_filter.is_some())
            && self.iterator.has_children(file)
        {
            for prune in self.prune_filters.iter() {
                if !prune(file) {
                    return Ok(false);
                }
            }
            if let Some(filter) = &self.vcs_ignored_filter {
                return filter.accept_path(file.get_pathname());
            }
        }
        Ok(true)
    }
}

impl<R: RecursiveFileIterator> RecursiveFileIterator for ExcludeDirectoryFilterIterator<R> {
    fn next_file(&mut self) -> Option<Result<SplFileInfo, Error>> {
        loop {
            match self.iterator.next_file()? {
                Ok(f) => match self.accept(&f) {
                    Ok(true) => return Some(Ok(f)),
                    Ok(false) => {}
                    Err(e) => return Some(Err(e)),
                },
                Err(e) => return Some(Err(e)),
            }
        }
    }

    fn has_children(&self, file: &SplFileInfo) -> bool {
        self.iterator.has_children(file)
    }

    fn get_children(&self, file: &SplFileInfo) -> Result<Self, Error> {
        Ok(Self {
            iterator: self.iterator.get_children(file)?,
            excluded_dirs: Arc::clone(&self.excluded_dirs),
            excluded_pattern: self.excluded_pattern.clone(),
            excluded_root_pattern: self.excluded_root_pattern.clone(),
            prune_filters: Arc::clone(&self.prune_filters),
            vcs_ignored_filter: self.vcs_ignored_filter.clone(),
        })
    }
}

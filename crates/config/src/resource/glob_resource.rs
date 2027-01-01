//! Port of Symfony\Component\Config\Resource\GlobResource.php: the files
//! a glob pattern finds under a prefix, fresh while that list is the
//! same.
//!
//! The pattern is turned into a regex by symfony-finder's `Glob`, as
//! upstream does when symfony/finder is installed (it is a dependency
//! here), and matched by `php-pcre`. PHP's `glob()` is
//! `symfony_finder::fs::glob` (glibc's rules; `GLOB_BRACE` is defined on
//! the oracle's Linux). The walk of a matched directory is
//! `RecursiveDirectoryIterator` with `SKIP_DOTS | FOLLOW_SYMLINKS` under
//! upstream's filter, leaves only. Paths are yielded in upstream's order
//! (`strnatcmp()` of the keys). The iterator's `SplFileInfo` values are
//! represented by their path, which is all callers here read.
//!
//! With the hash of the list, `__serialize()` keeps the modification time,
//! the inode and the entries of the directories that decide which paths
//! match: while those are the same, `isFresh()` does not walk them again.
//!
//! `phar://` prefixes are refused: no PHP archive reader exists here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Resource/GlobResource.php

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_finder::php::strnatcmp;
use symfony_finder::{Finder, Glob, embedded, fs};

use super::{
    ResourceInterface, SelfCheckingResourceInterface, is_reproducible_build, resolve, scandir,
    time, xxh128,
};
use crate::{Class, Error, php};

pub const CLASS: &str = "Symfony\\Component\\Config\\Resource\\GlobResource";

/// A path `glob()` found and the regex its walk filters with.
type Candidate = (Vec<u8>, Option<Vec<u8>>);

/// What `$directories` keeps of a directory: its modification time (`None`
/// when it can change again within the same second), its inode, and the hash
/// of its entries.
type Snapshot = (Option<i64>, i64, Option<Vec<u8>>);

/// `$directories`: the snapshots by path relative to the prefix.
type Directories = Vec<(Vec<u8>, Snapshot)>;

/// What is known of the paths found: `$hash` and `$directories`, which is
/// `None` when the matching paths can change without any directory changing.
#[derive(Debug, Clone)]
struct Found {
    hash: Vec<u8>,
    directories: Option<Directories>,
}

/// `defined('GLOB_BRACE') ? GLOB_BRACE : 0` on the oracle's glibc.
const GLOB_BRACE: bool = true;

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct GlobResource {
    prefix: Vec<u8>,
    pattern: Vec<u8>,
    recursive: bool,
    found: OnceLock<Found>,
    for_exclusion: bool,
    excluded_prefixes: PhpArray,
    glob_brace: bool,
}

impl Clone for GlobResource {
    fn clone(&self) -> Self {
        let found = OnceLock::new();
        if let Some(f) = self.found.get() {
            let _ = found.set(f.clone());
        }
        Self {
            prefix: self.prefix.clone(),
            pattern: self.pattern.clone(),
            recursive: self.recursive,
            found,
            for_exclusion: self.for_exclusion,
            excluded_prefixes: self.excluded_prefixes.clone(),
            glob_brace: self.glob_brace,
        }
    }
}

impl GlobResource {
    /// `new GlobResource($prefix, $pattern, $recursive, $forExclusion,
    /// $excludedPrefixes)`. `excluded_prefixes` is upstream's array of
    /// paths (keys) to skip, set when the value is not null.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature's bool parameters"
    )]
    pub fn new(
        prefix: &[u8],
        pattern: &[u8],
        recursive: bool,
        for_exclusion: bool,
        excluded_prefixes: PhpArray,
    ) -> Result<Self, Error> {
        let mut excluded_prefixes = excluded_prefixes;
        // ksort($excludedPrefixes)
        let mut keys = php::keys_of(&excluded_prefixes);
        php::sort_keys(&mut keys);
        let mut sorted = PhpArray::new();
        for k in keys {
            if let Some(v) = excluded_prefixes.get(&k) {
                sorted.insert(k, v.clone());
            }
        }
        excluded_prefixes = sorted;

        let Some(resolved) = resolve(prefix) else {
            let mut message = b"The path \"".to_vec();
            message.extend_from_slice(prefix);
            message.extend_from_slice(b"\" does not exist.");
            return Err(Error::new(Class::InvalidArgument, message));
        };

        Ok(Self {
            prefix: resolved,
            pattern: pattern.to_vec(),
            recursive,
            found: OnceLock::new(),
            for_exclusion,
            excluded_prefixes,
            glob_brace: GLOB_BRACE,
        })
    }

    /// `__unserialize($data)`: the values in order (prefix, pattern,
    /// recursive, hash, forExclusion, excludedPrefixes, directories),
    /// whatever their keys. An object among them is refused, as a Stringable one is
    /// upstream (none here converts to a string property).
    pub fn from_serialized(data: &PhpArray) -> Result<Self, Error> {
        if data.values().any(|v| matches!(v, Value::Object(_))) {
            return Err(Error::new(
                Class::Other {
                    class: "BadMethodCallException".to_owned(),
                    exception: true,
                },
                format!("Cannot unserialize {CLASS}"),
            ));
        }
        let mut values = data.values();
        let mut next = |name: &str| {
            values.next().cloned().ok_or_else(|| {
                Error::new(
                    Class::TypeError,
                    format!("Cannot assign null to property {CLASS}::${name}"),
                )
            })
        };
        let string = |v: Value, name: &str| match v {
            Value::String(s) => Ok(s.as_bytes().to_vec()),
            other => Err(Error::new(
                Class::TypeError,
                format!(
                    "Cannot assign {} to property {CLASS}::${name} of type string",
                    other.debug_type()
                ),
            )),
        };
        let boolean = |v: Value, name: &str| match v {
            Value::Bool(b) => Ok(b),
            other => Err(Error::new(
                Class::TypeError,
                format!(
                    "Cannot assign {} to property {CLASS}::${name} of type bool",
                    other.debug_type()
                ),
            )),
        };
        let prefix = string(next("prefix")?, "prefix")?;
        let pattern = string(next("pattern")?, "pattern")?;
        let recursive = boolean(next("recursive")?, "recursive")?;
        let hash = string(next("hash")?, "hash")?;
        let for_exclusion = boolean(next("forExclusion")?, "forExclusion")?;
        let excluded_prefixes = match next("excludedPrefixes")? {
            Value::Array(a) => a,
            other => {
                return Err(Error::new(
                    Class::TypeError,
                    format!(
                        "Cannot assign {} to property {CLASS}::$excludedPrefixes of type array",
                        other.debug_type()
                    ),
                ));
            }
        };
        // payloads written before 8.2 have no directories
        let directories = match values.next() {
            None | Some(Value::Null) => None,
            Some(Value::Array(directories)) => directories_from(directories),
            Some(other) => {
                return Err(Error::new(
                    Class::TypeError,
                    format!(
                        "Cannot assign {} to property {CLASS}::$directories of type ?array",
                        other.debug_type()
                    ),
                ));
            }
        };
        let found = OnceLock::new();
        let _ = found.set(Found { hash, directories });
        Ok(Self {
            prefix,
            pattern,
            recursive,
            found,
            for_exclusion,
            excluded_prefixes,
            glob_brace: GLOB_BRACE,
        })
    }

    /// `getPrefix()`.
    pub fn get_prefix(&self) -> &[u8] {
        &self.prefix
    }

    /// Upstream's private `$globBrace`, which its test sets to 0 by
    /// reflection to take the brace fallback.
    pub fn set_glob_brace(&mut self, glob_brace: bool) {
        self.glob_brace = glob_brace;
    }

    pub fn glob_brace(&self) -> bool {
        self.glob_brace
    }

    fn is_excluded(&self, path: &[u8]) -> bool {
        self.excluded_prefixes
            .get(&Key::from_bytes(path))
            .is_some_and(|v| !v.is_null())
    }

    /// The `do { … } while (…)` of upstream: whether the path or one of
    /// its parents up to the prefix is excluded.
    fn under_excluded(&self, path: &[u8], prefix: &[u8]) -> bool {
        let mut normalized = normalize(path);
        loop {
            let dir_path = normalized.clone();
            if self.is_excluded(&dir_path) {
                return true;
            }
            if prefix == dir_path.as_slice() {
                return false;
            }
            normalized = fs::dirname(&dir_path);
            if dir_path == normalized {
                return false;
            }
        }
    }

    /// `getIterator()`: the paths found, in upstream's order.
    pub fn get_iterator(&self) -> Result<Vec<Vec<u8>>, Error> {
        self.walk(false)
    }

    /// `walk()`: for the hash, what a recursive search finds needs no
    /// order.
    fn walk(&self, for_hash: bool) -> Result<Vec<Vec<u8>>, Error> {
        let mut out = Vec::new();
        if (!self.recursive && self.pattern.is_empty()) || !fs::file_exists(&self.prefix) {
            return Ok(out);
        }

        let mut prefix = normalize(&self.prefix);
        let pattern = if fs::is_file(&prefix) {
            prefix = fs::dirname(&prefix);
            let mut p = php2rs_compatibility_tools::value::path::basename(&prefix).to_vec();
            p.extend_from_slice(&self.pattern);
            p
        } else {
            self.pattern.clone()
        };

        let mut regex = Glob::to_regex(&pattern, true, true, Some(b'#'));
        if self.recursive {
            // substr_replace($regex, …, -2, 1)
            let at = regex.len().saturating_sub(2);
            let with: &[u8] = if pattern.ends_with(b"/") {
                b""
            } else {
                b"(/|$)"
            };
            regex.splice(at..=at, with.iter().copied());
        }

        let prefix_len = prefix.len();
        let mut paths: Option<Vec<Candidate>> = None;
        let add =
            |paths: &mut Vec<(Vec<u8>, Option<Vec<u8>>)>, path: Vec<u8>, rx: Option<Vec<u8>>| {
                if !paths.iter().any(|(p, _)| *p == path) {
                    paths.push((path, rx));
                }
            };

        if self.pattern.is_empty() && fs::is_file(&self.prefix) {
            paths = Some(vec![(self.prefix.clone(), None)]);
        } else if is_embedded(&self.prefix) {
            // As for a phar: glob() does not know the wrapper, the Finder
            // reads its directories.
        } else if !self.prefix.starts_with(b"phar://") {
            let has_globstar = php::contains(&self.pattern, b"/**/");
            if !has_globstar && (self.glob_brace || !self.pattern.contains(&b'{')) {
                let mut found = Vec::new();
                let mut full = self.prefix.clone();
                full.extend_from_slice(&self.pattern);
                for path in fs::glob(&full, self.glob_brace) {
                    add(&mut found, path, None);
                }
                paths = Some(found);
            } else if !self.pattern.contains(&b'\\') || !escaped_brace(&self.pattern) {
                let mut found = Vec::new();
                for p in expand_glob(&self.pattern) {
                    let (p, globstar) = match find(&p, b"/**/") {
                        Some(i) => {
                            let mut q = p[..i].to_vec();
                            q.extend_from_slice(b"/*");
                            (q, true)
                        }
                        None => (p, false),
                    };
                    let mut full = self.prefix.clone();
                    full.extend_from_slice(&p);
                    for path in fs::glob(&full, false) {
                        add(
                            &mut found,
                            path,
                            if globstar { Some(regex.clone()) } else { None },
                        );
                    }
                }
                paths = Some(found);
            }
        } else {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "GlobResource cannot read \"{}\": phar:// archives are not supported.",
                    String::from_utf8_lossy(&self.prefix)
                ),
            ));
        }

        if let Some(mut paths) = paths {
            paths.sort_by(|a, b| strnatcmp(&a.0, &b.0));
            for (path, rx) in paths {
                if !self.excluded_prefixes.is_empty() && self.under_excluded(&path, &prefix) {
                    continue;
                }

                let rx = rx.as_deref();
                let matches = |p: &[u8]| -> bool {
                    match rx {
                        None => true,
                        Some(rx) => preg_match(rx, substr(&normalize(p), prefix_len)),
                    }
                };

                if matches(&path) && fs::is_file(&path) {
                    out.push(path.clone());
                }
                if !fs::is_dir(&path) {
                    continue;
                }
                if self.for_exclusion && matches(&path) {
                    out.push(path);
                    continue;
                }
                if !(self.recursive || rx.is_some()) || self.is_excluded(&normalize(&path)) {
                    continue;
                }
                let mut files = Vec::new();
                self.descend(&path, rx, prefix_len, &mut files)?;
                if !for_hash {
                    files.sort_by(|a, b| strnatcmp(a, b));
                }
                out.extend(files);
            }

            return Ok(out);
        }

        // Finder, for the extended patterns glob() cannot take.
        let mut finder = Finder::new();
        let excluded = self.clone();
        let filter_prefix = prefix.clone();
        let rx = regex;
        finder
            .follow_links()
            .filter(
                move |info| {
                    let normalized = normalize(info.get_pathname());
                    if !preg_match(&rx, substr(&normalized, prefix_len))
                        || !fs::is_file(info.get_pathname())
                    {
                        return false;
                    }
                    excluded.excluded_prefixes.is_empty()
                        || !excluded.under_excluded(&normalized, &filter_prefix)
                },
                false,
            )
            .sort_by_name(false);
        finder
            .r#in(vec![prefix])
            .map_err(|e| Error::new(Class::Runtime, e.to_string()))?;
        for item in finder
            .get_iterator()
            .map_err(|e| Error::new(Class::Runtime, e.to_string()))?
        {
            let item = item.map_err(|e| Error::new(Class::Runtime, e.to_string()))?;
            out.push(item.get_pathname().to_vec());
        }
        if is_embedded(&self.prefix) {
            self.sort_as_directory(&mut out, prefix_len);
        }
        Ok(out)
    }

    /// Embedded files stand for the files of a directory, so they come in
    /// the order of `glob()`: by the entry that the pattern finds without
    /// its `/**/`, then by path. So the files of `form/` come before
    /// `form.yaml`.
    fn sort_as_directory(&self, paths: &mut [Vec<u8>], prefix_len: usize) {
        let pattern = expand_glob(&self.pattern).into_iter().next();
        let depth = pattern.map_or(0, |pattern| {
            let end = find(&pattern, b"/**/").map_or(pattern.len(), |i| i + 1);
            pattern[..end].iter().filter(|byte| **byte == b'/').count()
        });
        let entry = |path: &[u8]| {
            let mut slashes = (prefix_len..path.len()).filter(|i| path[*i] == b'/');
            path[..slashes.nth(depth).unwrap_or(path.len())].to_vec()
        };
        paths.sort_by(|a, b| strnatcmp(&entry(a), &entry(b)).then_with(|| strnatcmp(a, b)));
    }

    /// `RecursiveIteratorIterator(RecursiveCallbackFilterIterator(
    /// RecursiveDirectoryIterator($path, SKIP_DOTS | FOLLOW_SYMLINKS),
    /// …), LEAVES_ONLY)`, keeping files.
    fn descend(
        &self,
        dir: &[u8],
        rx: Option<&[u8]>,
        prefix_len: usize,
        out: &mut Vec<Vec<u8>>,
    ) -> Result<(), Error> {
        let names = fs::read_dir(dir).map_err(|reason| {
            Error::new(
                Class::UnexpectedValue,
                format!(
                    "RecursiveDirectoryIterator::__construct({}): Failed to open directory: {reason}",
                    String::from_utf8_lossy(dir)
                ),
            )
        })?;
        let base = dir.trim_suffix(b"/");
        for name in names {
            let mut path = base.to_vec();
            path.push(b'/');
            path.extend_from_slice(&name);
            let normalized = normalize(&path);
            let is_dir = fs::is_dir(&path);
            let accepted = !self.is_excluded(&normalized)
                && (rx.is_none_or(|rx| preg_match(rx, substr(&normalized, prefix_len))) || is_dir)
                && name.first() != Some(&b'.');
            if !accepted {
                continue;
            }
            if is_dir {
                self.descend(&path, rx, prefix_len, out)?;
            } else if fs::is_file(&path) {
                out.push(path);
            }
        }
        Ok(())
    }

    fn compute_hash(&self) -> Result<Vec<u8>, Error> {
        // only the list of paths matters
        let mut paths = self.walk(true)?;
        paths.sort_unstable();
        paths.dedup();
        Ok(xxh128(&paths.join(&b'\n')))
    }

    /// `snapshotDirectories()`: the modification time, the inode and the
    /// entries of the directories that decide which paths match.
    ///
    /// A directory mtime changes when an entry is added, removed or renamed
    /// in it, and its inode changes when another directory replaces it, so
    /// unchanged mtimes and inodes mean unchanged matching paths. When they
    /// did change, e.g. because a file was saved by renaming a temporary
    /// file, comparing the entries of that directory is enough.
    ///
    /// `None` when the matching paths can change without any directory
    /// changing, e.g. because of a symlink.
    fn snapshot_directories(&self) -> Option<Directories> {
        if !self.recursive && self.pattern.is_empty() {
            return Some(Directories::new());
        }

        if php::contains(&self.prefix, b"://")
            || self.prefix.iter().any(|c| b"*?[{".contains(c))
            || !fs::is_dir(&self.prefix)
            || (!self.pattern.is_empty() && !self.pattern.starts_with(b"/"))
            || self.pattern.contains(&b'\\')
        {
            return None;
        }

        // Only mtimes older than the second before the scan are trusted: a directory can change again within the same second, and filesystem timestamps can lag behind time()
        let mut scan = Scan {
            time: time() - 1,
            directories: Directories::new(),
            children: HashMap::new(),
        };
        let mut scanned: HashSet<Vec<u8>> = HashSet::new();

        for mut pattern in expand_glob(&self.pattern) {
            if let Some(i) = find(&pattern, b"/**/") {
                pattern.truncate(i);
                pattern.extend_from_slice(b"/*");
            }

            if php::contains(&pattern, b"/.") || pattern.iter().any(|c| b"{}".contains(c)) {
                return None;
            }

            let mut matches = vec![Vec::new()];
            for segment in pattern.split(|c| *c == b'/').filter(|s| !s.is_empty()) {
                for dir in std::mem::take(&mut matches) {
                    for name in scan.children(&self.prefix, &dir)? {
                        // Case-insensitive filesystems can match more than fnmatch() does
                        if fs::fnmatch(segment, &name)
                            || fs::fnmatch(
                                &segment.to_ascii_lowercase(),
                                &name.to_ascii_lowercase(),
                            )
                        {
                            matches.push(child(&dir, &name));
                        }
                    }
                }
            }

            while let Some(dir) = matches.pop() {
                if !scanned.insert(dir.clone()) {
                    continue;
                }

                for name in scan.children(&self.prefix, &dir)? {
                    let path = child(&dir, &name);
                    if !self.is_excluded(&normalize(&[&self.prefix[..], &path].concat())) {
                        matches.push(path);
                    }
                }
            }
        }

        Some(scan.directories)
    }

    /// `areDirectoriesUnchanged()`.
    fn are_directories_unchanged(&self, directories: &Directories) -> bool {
        directories.iter().all(|(dir, (mtime, inode, hash))| {
            let path = [&self.prefix[..], dir].concat();
            let same = mtime.is_some()
                && fs::stat(&path).is_some_and(|s| Some(s.mtime) == *mtime && s.ino == *inode);
            same || hash_directory(&path).0 == *hash
        })
    }

    /// The hash and the directories, read now unless they are known.
    fn found(&self) -> Result<&Found, Error> {
        if let Some(found) = self.found.get() {
            return Ok(found);
        }
        // mtimes and inodes differ from one checkout to another, so they are left out when a reproducible build is requested
        let directories = if is_reproducible_build() {
            None
        } else {
            self.snapshot_directories()
        };
        let hash = self.compute_hash()?;
        Ok(self.found.get_or_init(|| Found { hash, directories }))
    }
}

impl ResourceInterface for GlobResource {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn to_string(&self) -> Vec<u8> {
        let mut s = b"glob.".to_vec();
        s.extend_from_slice(&self.prefix);
        s.push(if self.recursive { b'1' } else { b'0' });
        s.extend_from_slice(&self.pattern);
        s.push(if self.for_exclusion { b'1' } else { b'0' });
        s.extend_from_slice(&php::implode(
            b"\0",
            self.excluded_prefixes.keys().map(php::key_bytes),
        ));
        s
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        let found = self.found()?;
        Ok(php_array![
            "prefix" => Value::string(self.prefix.clone()),
            "pattern" => Value::string(self.pattern.clone()),
            "recursive" => self.recursive,
            "hash" => Value::string(found.hash.clone()),
            "forExclusion" => self.for_exclusion,
            "excludedPrefixes" => Value::Array(self.excluded_prefixes.clone()),
            "directories" => found
                .directories
                .as_ref()
                .map_or(Value::Null, directories_value),
        ])
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for GlobResource {
    fn is_fresh(&self, _timestamp: i64) -> Result<bool, Error> {
        if let Some(Found {
            directories: Some(directories),
            ..
        }) = self.found.get()
            && self.are_directories_unchanged(directories)
        {
            return Ok(true);
        }

        let hash = self.compute_hash()?;
        let first = &self
            .found
            .get_or_init(|| Found {
                hash: hash.clone(),
                directories: None,
            })
            .hash;

        Ok(*first == hash)
    }
}

/// `str_replace('\\', '/', $path)`.
fn normalize(path: &[u8]) -> Vec<u8> {
    path.iter()
        .map(|&c| if c == b'\\' { b'/' } else { c })
        .collect()
}

/// `substr($s, $start)`, empty past the end.
fn substr(s: &[u8], start: usize) -> &[u8] {
    s.get(start..).unwrap_or_default()
}

fn child(dir: &[u8], name: &[u8]) -> Vec<u8> {
    [dir, b"/", name].concat()
}

/// The directories `snapshotDirectories()` has read.
struct Scan {
    time: i64,
    directories: Directories,
    children: HashMap<Vec<u8>, Vec<Vec<u8>>>,
}

impl Scan {
    /// `$children[$dir] ??= $this->snapshotDirectory($dir, …)`: the names of
    /// the subdirectories, or `None` when they are not known.
    fn children(&mut self, prefix: &[u8], dir: &[u8]) -> Option<Vec<Vec<u8>>> {
        if let Some(children) = self.children.get(dir) {
            return Some(children.clone());
        }
        let path = [prefix, dir].concat();
        let stat = fs::stat(&path)?;
        let (hash, subdirectories) = hash_directory(&path);
        let mtime = (stat.mtime < self.time).then_some(stat.mtime);
        self.directories
            .push((dir.to_vec(), (mtime, stat.ino, hash)));
        let subdirectories = subdirectories?;
        self.children.insert(dir.to_vec(), subdirectories.clone());
        Some(subdirectories)
    }
}

/// `hashDirectory()`: the hash of the names and types of the entries of a
/// directory, ignoring hidden ones, and the names of its subdirectories, or
/// `None` when an entry is a symlink.
fn hash_directory(dir: &[u8]) -> (Option<Vec<u8>>, Option<Vec<Vec<u8>>>) {
    let Some(names) = scandir(dir) else {
        return (None, None);
    };

    let mut hashed = Vec::new();
    let mut subdirectories = Vec::new();
    let mut has_symlink = false;

    for name in names {
        if name.starts_with(b".") {
            continue;
        }

        let file_type = file_type(&child(dir, &name));
        hashed.extend_from_slice(&name);
        hashed.push(0);
        hashed.extend_from_slice(file_type.as_bytes());
        hashed.push(0);

        match file_type {
            "dir" => subdirectories.push(name),
            "link" => has_symlink = true,
            _ => {}
        }
    }

    (
        Some(xxh128(&hashed)),
        (!has_symlink).then_some(subdirectories),
    )
}

/// `@filetype($path)`, "" being its false.
fn file_type(path: &[u8]) -> &'static str {
    match fs::lstat(path).map(|s| s.mode & fs::S_IFMT) {
        None => "",
        Some(fs::S_IFDIR) => "dir",
        Some(fs::S_IFREG) => "file",
        Some(fs::S_IFLNK) => "link",
        Some(0o010_000) => "fifo",
        Some(0o020_000) => "char",
        Some(0o060_000) => "block",
        Some(_) => "unknown",
    }
}

/// `$directories` as `serialize()` stores it.
fn directories_value(directories: &Directories) -> Value {
    let mut array = PhpArray::new();
    for (dir, (mtime, inode, hash)) in directories {
        array.insert(
            Key::from_bytes(dir),
            Value::Array(PhpArray::list([
                mtime.map_or(Value::Null, Value::Int),
                Value::Int(*inode),
                hash.as_ref()
                    .map_or(Value::Null, |h| Value::string(h.clone())),
            ])),
        );
    }
    Value::Array(array)
}

/// The directories of a payload; `None` for one `__serialize()` does not
/// write, whose files are then listed again.
fn directories_from(array: &PhpArray) -> Option<Directories> {
    array
        .iter()
        .map(|(dir, snapshot)| {
            let Value::Array(snapshot) = snapshot else {
                return None;
            };
            let mtime = match snapshot.get(&Key::Int(0))? {
                Value::Int(mtime) => Some(*mtime),
                Value::Null => None,
                _ => return None,
            };
            let Some(Value::Int(inode)) = snapshot.get(&Key::Int(1)) else {
                return None;
            };
            let hash = match snapshot.get(&Key::Int(2))? {
                Value::String(hash) => Some(hash.as_bytes().to_vec()),
                Value::Null => None,
                _ => return None,
            };
            Some((dir.bytes().to_vec(), (mtime, *inode, hash)))
        })
        .collect()
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `preg_match($regex, $subject)` as a condition: an error is false.
fn preg_match(regex: &[u8], subject: &[u8]) -> bool {
    php2rs_compatibility_tools::regex::Pcre::new(regex)
        .ok()
        .and_then(|r| r.is_match(subject).ok())
        .unwrap_or(false)
}

/// `preg_match('/\\\\[,{}]/', $pattern)`: a backslash before `,`, `{`
/// or `}`.
fn escaped_brace(pattern: &[u8]) -> bool {
    pattern
        .windows(2)
        .any(|w| w[0] == b'\\' && matches!(w[1], b',' | b'{' | b'}'))
}

/// `preg_split('/\{([^{}]*+)\}/', $pattern, -1, PREG_SPLIT_DELIM_CAPTURE)`.
fn split_braces(pattern: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut last = 0;
    let mut i = 0;
    while i < pattern.len() {
        if pattern[i] == b'{' {
            let run = pattern[i + 1..]
                .iter()
                .take_while(|&&c| c != b'{' && c != b'}')
                .count();
            let close = i + 1 + run;
            if pattern.get(close) == Some(&b'}') {
                out.push(pattern[last..i].to_vec());
                out.push(pattern[i + 1..close].to_vec());
                last = close + 1;
                i = close + 1;
                continue;
            }
        }
        i += 1;
    }
    out.push(pattern[last..].to_vec());
    out
}

/// The path is one of the files that a program contains.
fn is_embedded(path: &[u8]) -> bool {
    fs::scheme(path).is_some_and(|scheme| scheme == embedded::SCHEME.as_bytes())
}

/// `expandGlob()`: the patterns a `{a,b}` pattern stands for.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
fn expand_glob(pattern: &[u8]) -> Vec<Vec<u8>> {
    let segments = split_braces(pattern);
    let mut paths = vec![segments[0].clone()];
    let mut patterns: Vec<Vec<u8>> = Vec::new();

    let mut i = 1;
    while i < segments.len() {
        patterns = Vec::new();

        for s in segments[i].split(|&c| c == b',') {
            for p in &paths {
                let mut q = p.clone();
                q.extend_from_slice(s);
                q.extend_from_slice(&segments[1 + i]);
                patterns.push(q);
            }
        }

        paths.clone_from(&patterns);
        i += 2;
    }

    let mut j: isize = 0;
    for (i, p) in patterns.iter().enumerate() {
        if p.contains(&b'{') {
            let p = expand_glob(p);
            let at = (i as isize + j).clamp(0, paths.len() as isize) as usize;
            let end = (at + 1).min(paths.len());
            let count = p.len() as isize;
            paths.splice(at..end, p);
            j += count - 1;
        }
    }

    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_glob_nested() {
        let got: Vec<String> = expand_glob(b"/*{/*/*.txt,.x{m,n}l}")
            .into_iter()
            .map(|p| String::from_utf8_lossy(&p).into_owned())
            .collect();
        assert_eq!(got, ["/*/*/*.txt", "/*.xml", "/*/*/*.txt", "/*.xnl"]);
    }
}

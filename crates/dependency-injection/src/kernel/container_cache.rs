//! The compiled containers the kernels of a process share: what
//! `KernelTrait::initializeContainer()` does with the PHP file it dumps
//! and the next kernel loads (`$cachePath`), with the dump kept in memory
//! ([`DumpedContainer`]).
//!
//! An entry is found by `$cachePath`, the build directory and the
//! container class (which names the kernel class, the environment and
//! debug). **A kernel option that changes the container must change one of
//! the two**, as in PHP.
//!
//! - The kernel that compiles writes `$cachePath` and its `.meta` file
//!   through `ConfigCache`, so that `Kernel` warms the cache up when PHP
//!   does, and deleting the cache directory empties the cache. The PHP
//!   file returns no container: PHP would dump its own over it.
//! - Without debug an entry is used while the file is there. In debug its
//!   resources must also be fresh, by `ConfigCache::isFresh()`, checked
//!   once per entry (`self::$freshCache`). A resource whose class the
//!   port cannot read back from the meta file, a class whose declared file
//!   does not exist, and a file another process wrote since, make the
//!   entry stale. Classes are looked up in the dump's own registry: the
//!   code cannot change while the process runs.
//! - Where PHP locks `$cachePath.lock`, a kernel waits here for the one
//!   that compiles the same container, then loads its result. An entry is
//!   stored whole; a failed or panicking build stores nothing, and the
//!   next kernel compiles again. A kernel booted on the thread that is
//!   compiling the same container compiles its own.
//!
//! Upstream: none

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};
use std::time::SystemTime;

use symfony_config::resource::class_index::with_class_index;
use symfony_config::{ConfigCache, ConfigCacheInterface as _};

use crate::container_builder::{DumpedContainer, Resource, config_error};
use crate::exception::Result;

/// What the file says to who reads it.
const CONTENT: &[u8] =
    b"<?php\n\n// The container is kept in memory by the process that compiled it.\n";

/// The compiled containers of a process, or of the kernels that are given
/// this cache (`KernelSubclass::container_cache()`).
#[derive(Debug, Default)]
pub struct ContainerCache {
    entries: Mutex<HashMap<String, Arc<Entry>>>,
}

#[derive(Debug, Default)]
struct Entry {
    state: Mutex<State>,
    /// Told when a build ends.
    built: Condvar,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Empty,
    /// A kernel compiles the container on this thread.
    Building(ThreadId),
    Ready(Cached),
}

#[derive(Debug)]
struct Cached {
    container: Arc<DumpedContainer>,
    /// The time of the file when it was written.
    modified: Option<SystemTime>,
    /// `self::$freshCache[$cachePath]`.
    fresh: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)?
        .modified()
        .ok()
}

impl Cached {
    /// `is_file($cachePath) && (!$this->debug ||
    /// (self::$freshCache[$cachePath] ?? $cache->isFresh()))`.
    fn is_usable(&mut self, path: &Path, cache: &mut ConfigCache, debug: bool) -> bool {
        if !path.is_file() {
            return false;
        }
        if debug && !self.fresh {
            // an exception makes PHP build the container again
            self.fresh = self.modified.is_some()
                && self.modified == modified(path)
                && with_class_index(self.container.class_index(), || cache.is_fresh())
                    .unwrap_or(false);
            return self.fresh;
        }
        true
    }
}

/// A build in progress, which ends when this is dropped, also by a panic.
struct Building<'a> {
    entry: &'a Entry,
    built: Option<Cached>,
}

impl Drop for Building<'_> {
    fn drop(&mut self) {
        *lock(&self.entry.state) = self.built.take().map_or(State::Empty, State::Ready);
        self.entry.built.notify_all();
    }
}

impl ContainerCache {
    /// An empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// The container of `cache_path`, the path of `cache`: the one kept,
    /// when it can be used, else the one `build` gives with its resources.
    pub(crate) fn get(
        &self,
        cache_path: &str,
        cache: &mut ConfigCache,
        debug: bool,
        build: impl FnOnce() -> Result<(DumpedContainer, Vec<Resource>)>,
    ) -> Result<Arc<DumpedContainer>> {
        let path = Path::new(cache_path);
        let entry = Arc::clone(
            lock(&self.entries)
                .entry(cache_path.to_owned())
                .or_default(),
        );

        let mut state = lock(&entry.state);
        while let State::Building(builder) = *state {
            if builder == thread::current().id() {
                drop(state);
                return build().map(|(container, _)| Arc::new(container));
            }
            state = entry
                .built
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if let State::Ready(cached) = &mut *state
            && cached.is_usable(path, cache, debug)
        {
            return Ok(Arc::clone(&cached.container));
        }
        *state = State::Building(thread::current().id());
        drop(state);

        let mut building = Building {
            entry: &entry,
            built: None,
        };
        let (container, resources) = build()?;
        cache
            .write(CONTENT, Some(&resources))
            .map_err(|e| config_error(&e))?;
        let container = Arc::new(container);
        building.built = Some(Cached {
            container: Arc::clone(&container),
            modified: modified(path),
            fresh: false,
        });
        Ok(container)
    }
}

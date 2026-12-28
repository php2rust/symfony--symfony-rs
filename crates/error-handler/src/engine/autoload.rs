//! Autoloading: `spl_autoload_register()` and its functions,
//! `spl_autoload_call()`, `class_exists($class, true)`, Composer's
//! `ClassLoader` (PSR-4, PSR-0 and class map lookups) and `include`.
//!
//! In a converted application the classes are compiled in (PLAN.md
//! decision 17): including a class file declares nothing, as the classes
//! it declares are there already. A caller that models PHP files
//! (a test that declares a fixture's classes when its file is included)
//! sets an include handler ([`set_include_handler`]).
//!
//! Written from the PHP manual and Composer's documented lookup rules.
//!
//! Upstream: none

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;

use super::classes::{self, ClassKind};
use super::with;
use crate::debug_class_loader::DebugClassLoader;

/// An object whose `loadClass()` an autoloader calls and that has a
/// `findFile()` method (`DebugClassLoader` includes the file it finds
/// itself).
pub trait ClassFinder: Send + Sync {
    /// `loadClass($class)`.
    fn load_class(&self, class: &str) -> Result<(), Thrown>;

    /// `findFile($class)`: the file that declares the class, if known.
    fn find_file(&self, class: &str) -> Result<Option<String>, Thrown>;
}

/// The function an include handler is: it declares what the file
/// declares; `Ok(false)` is `include`'s `false` (the file cannot be
/// read).
pub type IncludeFn = dyn Fn(&str) -> Result<bool, Thrown> + Send + Sync;

/// A closure given to `spl_autoload_register()`.
pub type AutoloadFn = dyn Fn(&str) -> Result<(), Thrown> + Send + Sync;

/// Composer's `ClassLoader`: PSR-0 and PSR-4 prefixes and a class map.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassLoader {
    prefixes: Vec<(String, Vec<PathBuf>)>,
    fallback_dirs: Vec<PathBuf>,
    prefixes_psr4: Vec<(String, Vec<PathBuf>)>,
    fallback_dirs_psr4: Vec<PathBuf>,
    class_map: Vec<(String, String)>,
}

impl ClassLoader {
    /// `add($prefix, $paths)`: PSR-0. Without a prefix it is a fallback
    /// directory.
    pub fn add(&mut self, prefix: &str, path: PathBuf) {
        if prefix.is_empty() {
            self.fallback_dirs.push(path);
        } else {
            add_prefix(&mut self.prefixes, prefix, path);
        }
    }

    /// `addPsr4($prefix, $paths)`. Without a prefix it is a fallback
    /// directory.
    pub fn add_psr4(&mut self, prefix: &str, path: PathBuf) {
        if prefix.is_empty() {
            self.fallback_dirs_psr4.push(path);
        } else {
            add_prefix(&mut self.prefixes_psr4, prefix, path);
        }
    }

    /// `addClassMap([$class => $file])`.
    pub fn add_class_map(&mut self, class: &str, file: &str) {
        self.class_map.push((class.to_owned(), file.to_owned()));
    }

    /// `getPrefixes()`.
    pub fn get_prefixes(&self) -> &[(String, Vec<PathBuf>)] {
        &self.prefixes
    }

    /// `getPrefixesPsr4()`.
    pub fn get_prefixes_psr4(&self) -> &[(String, Vec<PathBuf>)] {
        &self.prefixes_psr4
    }

    /// `getFallbackDirs()`.
    pub fn get_fallback_dirs(&self) -> &[PathBuf] {
        &self.fallback_dirs
    }

    /// `getFallbackDirsPsr4()`.
    pub fn get_fallback_dirs_psr4(&self) -> &[PathBuf] {
        &self.fallback_dirs_psr4
    }

    /// `getClassMap()`.
    pub fn get_class_map(&self) -> &[(String, String)] {
        &self.class_map
    }

    /// `findFile($class)`: the class map, then the PSR-4 prefixes (the
    /// longest namespace first) and fallback directories, then PSR-0's.
    pub fn find_file_of(&self, class: &str) -> Option<String> {
        let class = class.trim_start_matches('\\');
        if let Some((_, file)) = self.class_map.iter().find(|(c, _)| c == class) {
            return Some(file.clone());
        }
        let sep = std::path::MAIN_SEPARATOR_STR;
        let logical_psr4 = format!("{}.php", class.replace('\\', sep));
        let mut sub_path = class;
        while let Some(last) = sub_path.rfind('\\') {
            sub_path = &sub_path[..last];
            let search = format!("{sub_path}\\");
            if let Some((_, dirs)) = self.prefixes_psr4.iter().find(|(p, _)| *p == search) {
                let path_end = &logical_psr4[last + 1..];
                if let Some(file) = find_in(dirs, path_end) {
                    return Some(file);
                }
            }
        }
        if let Some(file) = find_in(&self.fallback_dirs_psr4, &logical_psr4) {
            return Some(file);
        }
        let logical_psr0 = match class.rfind('\\') {
            Some(pos) => format!(
                "{}{}",
                &logical_psr4[..=pos],
                logical_psr4[pos + 1..].replace('_', sep)
            ),
            None => format!("{}.php", class.replace('_', sep)),
        };
        for (prefix, dirs) in &self.prefixes {
            if class.starts_with(prefix.as_str())
                && let Some(file) = find_in(dirs, &logical_psr0)
            {
                return Some(file);
            }
        }
        find_in(&self.fallback_dirs, &logical_psr0)
    }
}

impl ClassFinder for ClassLoader {
    /// `loadClass()`: includes the file `findFile()` gives.
    fn load_class(&self, class: &str) -> Result<(), Thrown> {
        if let Some(file) = self.find_file_of(class) {
            include(&file)?;
        }
        Ok(())
    }

    fn find_file(&self, class: &str) -> Result<Option<String>, Thrown> {
        Ok(self.find_file_of(class))
    }
}

/// The first of the directories that has the file.
fn find_in(dirs: &[PathBuf], path: &str) -> Option<String> {
    let mut files = dirs.iter().map(|dir| dir.join(path));
    files
        .find(|file| file.exists())
        .map(|file| file_name(&file))
}

fn file_name(path: &std::path::Path) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(path)).into_owned()
}

fn add_prefix(prefixes: &mut Vec<(String, Vec<PathBuf>)>, prefix: &str, path: PathBuf) {
    if let Some((_, paths)) = prefixes.iter_mut().find(|(p, _)| p == prefix) {
        paths.push(path);
    } else {
        prefixes.push((prefix.to_owned(), vec![path]));
    }
}

/// An entry of `spl_autoload_functions()`.
#[derive(Clone)]
pub enum Autoloader {
    /// `[$classLoader, 'loadClass']` of Composer's loader.
    Composer(Arc<ClassLoader>),
    /// `[$debugClassLoader, 'loadClass']`, wrapping another autoloader
    /// (`getClassLoader()`).
    Debug(Arc<DebugClassLoader>),
    /// `[$object, 'loadClass']` of another object with `findFile()`.
    Finder(Arc<dyn ClassFinder>),
    /// A closure.
    Closure(Arc<AutoloadFn>),
    /// A callable that loads nothing.
    Other,
}

impl fmt::Debug for Autoloader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Composer(loader) => f.debug_tuple("Composer").field(loader).finish(),
            Self::Debug(loader) => f.debug_tuple("Debug").field(loader).finish(),
            Self::Finder(_) => f.write_str("Finder"),
            Self::Closure(_) => f.write_str("Closure"),
            Self::Other => f.write_str("Other"),
        }
    }
}

impl PartialEq for Autoloader {
    /// `===` of the callables: the same object or closure.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Composer(a), Self::Composer(b)) => Arc::ptr_eq(a, b),
            (Self::Debug(a), Self::Debug(b)) => Arc::ptr_eq(a, b),
            (Self::Finder(a), Self::Finder(b)) => std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
            (Self::Closure(a), Self::Closure(b)) => {
                std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
            }
            _ => false,
        }
    }
}

impl Autoloader {
    /// Calls it for `$class`.
    pub fn call(&self, class: &str) -> Result<(), Thrown> {
        match self {
            Self::Composer(loader) => loader.load_class(class),
            Self::Debug(loader) => loader.load_class(class),
            Self::Finder(loader) => loader.load_class(class),
            Self::Closure(closure) => closure(class),
            Self::Other => Ok(()),
        }
    }

    /// `\is_array($f) && method_exists($f[0], 'findFile')`: the object
    /// with a `findFile()` method.
    pub fn finder(&self) -> Option<Arc<dyn ClassFinder>> {
        match self {
            Self::Composer(loader) => Some(Arc::clone(loader) as Arc<dyn ClassFinder>),
            Self::Debug(loader) => Some(Arc::clone(loader) as Arc<dyn ClassFinder>),
            Self::Finder(loader) => Some(Arc::clone(loader)),
            Self::Closure(_) | Self::Other => None,
        }
    }
}

/// `spl_autoload_functions()`.
pub fn spl_autoload_functions() -> Vec<Autoloader> {
    with(|e| e.autoloaders.clone())
}

/// `spl_autoload_register($autoloader)`; one registered already is not
/// added again.
pub fn spl_autoload_register(autoloader: Autoloader) {
    with(|e| {
        if !e.autoloaders.contains(&autoloader) {
            e.autoloaders.push(autoloader);
        }
    });
}

/// `spl_autoload_register($autoloader, true, true)`: first in the queue.
pub fn spl_autoload_register_prepend(autoloader: Autoloader) {
    with(|e| {
        e.autoloaders.retain(|a| *a != autoloader);
        e.autoloaders.insert(0, autoloader);
    });
}

/// `spl_autoload_unregister($autoloader)`.
pub fn spl_autoload_unregister(autoloader: &Autoloader) -> bool {
    with(|e| {
        let before = e.autoloaders.len();
        e.autoloaders.retain(|a| a != autoloader);
        before != e.autoloaders.len()
    })
}

/// Unregisters every autoloader, returning them
/// (`array_map('spl_autoload_unregister', spl_autoload_functions())`).
pub fn spl_autoload_unregister_all() -> Vec<Autoloader> {
    with(|e| std::mem::take(&mut e.autoloaders))
}

/// `spl_autoload_call($class)`: the autoloaders in turn until, after
/// one returns, the class is declared. A declared class still goes to the
/// first one.
pub fn spl_autoload_call(class: &str) -> Result<(), Thrown> {
    for autoloader in spl_autoload_functions() {
        autoloader.call(class)?;
        if classes::class(class).is_some() {
            break;
        }
    }
    Ok(())
}

/// What PHP does to find a class that code names (`class_exists($class,
/// true)`, `extends`, `new`): a declared class is found; otherwise it is
/// autoloaded, unless it is being autoloaded already.
pub fn lookup(class: &str) -> Result<(), Thrown> {
    let class = class.trim_start_matches('\\');
    if classes::class(class).is_some() {
        return Ok(());
    }
    let lower = class.to_ascii_lowercase();
    let started = with(|e| {
        if e.autoloading.contains(&lower) {
            false
        } else {
            e.autoloading.push(lower.clone());
            true
        }
    });
    if !started {
        return Ok(());
    }
    let result = spl_autoload_call(class);
    with(|e| e.autoloading.retain(|c| *c != lower));
    result
}

/// `class_exists($name, true)` (or `interface_exists()`,
/// `trait_exists()` for `kind`): autoloads it when it is not declared.
pub fn exists(name: &str, kind: ClassKind) -> Result<bool, Thrown> {
    lookup(name)?;
    Ok(classes::class_exists(name, kind))
}

/// Sets the function `include` runs: the previous one.
pub fn set_include_handler(handler: Option<Arc<IncludeFn>>) -> Option<Arc<IncludeFn>> {
    with(|e| std::mem::replace(&mut e.include_handler, handler))
}

/// `include $file`: what the include handler answers; without one, the
/// file's classes are compiled in and `include` gives `1`.
pub fn include(file: &str) -> Result<bool, Thrown> {
    let handler = with(|e| e.include_handler.clone());
    handler.map_or(Ok(true), |handler| handler(file))
}

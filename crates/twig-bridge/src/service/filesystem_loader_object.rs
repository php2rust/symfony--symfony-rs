//! `Twig\Loader\FilesystemLoader` as a container service, over the
//! templates the application compiled ahead of time.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its loaders (Rc); the service is shared (Arc)"
)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_finder::{embedded, fs};
use twig::Source;
use twig::loader::{
    CompiledEntry, CompiledLoader, FileSystem, FilesystemLoader, Loader, MAIN_NAMESPACE,
    TemplateLoader,
};
use twig::template::CompiledTemplate;

use super::loader;

/// `Twig\Loader\FilesystemLoader`.
pub const CLASS: &str = "Twig\\Loader\\FilesystemLoader";

/// The id of the next service.
static LAST_ID: AtomicU64 = AtomicU64::new(0);

/// What gives a set of compiled templates (a build script's generated
/// `TEMPLATES`): a function, because the templates are not `Sync`.
pub type Templates = fn() -> &'static [CompiledEntry];

/// The compiled templates, by the name they were registered under.
static TEMPLATES: Mutex<BTreeMap<&'static str, Templates>> = Mutex::new(BTreeMap::new());

/// Registers a set of compiled templates under `name` (again: replaces
/// it). The loaders of the container find a file's compiled template by
/// its source code, as [`CompiledLoader`] does; the string templates of
/// `createTemplate()` by their name.
pub fn register_templates(name: &'static str, templates: Templates) {
    TEMPLATES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name, templates);
}

/// All the registered templates.
fn templates() -> Vec<CompiledEntry> {
    TEMPLATES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .values()
        .flat_map(|templates| templates().iter().copied())
        .collect()
}

/// The paths of each namespace, in the order they were first given.
type Paths = Vec<(String, Vec<String>)>;

#[derive(Debug, Default)]
struct State {
    /// How often the paths changed.
    version: u64,
    root: Option<String>,
    paths: Paths,
    /// The paths of each namespace that are directories of the files
    /// compiled into the program (`vendor://`, symfony-finder's
    /// `embedded`), which Twig's disk loader cannot read: they are kept,
    /// and listed after the namespace's paths on disk (or before them,
    /// when prepended). A template that no path on disk has is loaded
    /// from them (the source a crate embedded, such as the bridge's form
    /// themes), and must have been compiled into the program too.
    embedded: Paths,
}

/// The id of a service and the number of its changes.
type FilesKey = (u64, u64);

thread_local! {
    /// The files of the service that the thread used last.
    static LAST_FILES: RefCell<Option<(FilesKey, Rc<dyn Loader>)>> = const { RefCell::new(None) };
}

/// The compiled templates of the files that `loader` gives: the registered
/// templates and those of `others`.
pub(super) fn compiled(
    loader: Rc<dyn Loader>,
    others: Vec<CompiledEntry>,
) -> Rc<dyn TemplateLoader> {
    let mut entries = templates();
    let strings = entries
        .iter()
        .copied()
        .filter(|(name, ..)| name.starts_with(b"__string_template__"))
        .collect();
    entries.extend(others);
    Rc::new(ServiceTemplates {
        strings,
        files: CompiledLoader::new(loader, entries),
    })
}

/// Whether `path` is under `vendor://` (the files compiled into the
/// program).
fn is_embedded(path: &str) -> bool {
    path.split_once("://")
        .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case(embedded::SCHEME))
}

/// Twig's `LoaderError` for a path that is not a directory.
fn not_a_directory(path: &str) -> twig::Error {
    twig::Error::loader(
        format!("The \"{path}\" directory does not exist (\"{path}\")."),
        -1,
        None,
    )
}

/// Adds the embedded `path` to `namespace`, first or last; `check`: only
/// when it is a directory.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "which method adds the path, and its $check argument"
)]
fn add_embedded(
    state: &mut State,
    path: &str,
    namespace: &str,
    first: bool,
    check: bool,
) -> Result<(), twig::Error> {
    if check && !fs::is_dir(path.as_bytes()) {
        return Err(not_a_directory(path));
    }
    state.version += 1;
    let position = state.embedded.iter().position(|(n, _)| n == namespace);
    let index = position.unwrap_or_else(|| {
        state.embedded.push((namespace.to_owned(), Vec::new()));
        state.embedded.len() - 1
    });
    let paths = &mut state.embedded[index].1;
    let path = path.trim_end_matches(['/', '\\']).to_owned();
    if first {
        paths.insert(0, path);
    } else {
        paths.push(path);
    }
    Ok(())
}

/// A `FilesystemLoader` service: its root and paths. Each environment a
/// thread builds gets a new [`FilesystemLoader`] with them, which finds
/// the files, and a [`CompiledLoader`] over the registered templates.
#[derive(Debug)]
pub struct FilesystemLoaderObject {
    id: u64,
    state: Mutex<State>,
}

/// The string at `i`.
fn text(arguments: &[Value], i: usize) -> String {
    arguments
        .get(i)
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// A namespace argument (default: the main namespace).
fn namespace(arguments: &[Value], i: usize) -> String {
    match arguments.get(i) {
        None | Some(Value::Null) => MAIN_NAMESPACE.to_owned(),
        Some(_) => text(arguments, i),
    }
}

/// `string|array $paths`.
fn path_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(paths)) => paths
            .values()
            .filter_map(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
            .collect(),
        Some(Value::Null) | None => Vec::new(),
        Some(path) => path
            .to_php_string()
            .map_or_default(|s| vec![s.to_string_lossy().into_owned()]),
    }
}

impl FilesystemLoaderObject {
    /// `new FilesystemLoader($paths, $rootPath)`.
    ///
    /// # Errors
    ///
    /// A `LoaderError` when a path is not a directory.
    pub fn new(paths: Vec<String>, root: Option<String>) -> Result<Self, twig::Error> {
        let (embedded, paths): (Vec<String>, Vec<String>) =
            paths.into_iter().partition(|path| is_embedded(path));
        let loader = FilesystemLoader::new(paths, root.as_deref())?;
        let mut state = State {
            paths: snapshot(&loader),
            root,
            embedded: Vec::new(),
            version: 0,
        };
        for path in &embedded {
            add_embedded(&mut state, path, MAIN_NAMESPACE, false, true)?;
        }
        Ok(Self {
            id: LAST_ID.fetch_add(1, Ordering::Relaxed),
            state: Mutex::new(state),
        })
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new [`FilesystemLoader`] with the service's root and paths.
    ///
    /// # Errors
    ///
    /// None: the paths were checked when they were given (or must not be).
    pub fn filesystem_loader(&self) -> Result<FilesystemLoader, twig::Error> {
        let state = self.lock();
        build(&state)
    }

    /// The paths of each namespace (`getNamespaces()`, `getPaths()`).
    #[must_use]
    pub fn paths(&self) -> Paths {
        let state = self.lock();
        let mut paths = state.paths.clone();
        for (namespace, embedded) in &state.embedded {
            match paths.iter_mut().find(|(n, _)| n == namespace) {
                Some((_, disk)) => disk.extend(embedded.iter().cloned()),
                None => paths.push((namespace.clone(), embedded.clone())),
            }
        }
        paths
    }

    /// The compiled templates this loader gives: the registered string
    /// templates (`createTemplate()`), then the compiled template of each
    /// file the loader finds.
    ///
    /// # Errors
    ///
    /// When a path is no longer a directory.
    pub fn template_loader(&self) -> Result<Rc<dyn TemplateLoader>, twig::Error> {
        Ok(compiled(self.files()?, Vec::new()))
    }

    /// The loader of the files, on disk and embedded.
    /// Each thread keeps the loader that it used last, because a loader
    /// remembers the files that it found.
    fn files(&self) -> Result<Rc<dyn Loader>, twig::Error> {
        let key = (self.id, self.lock().version);
        let known = LAST_FILES.with_borrow(|last| {
            let last = last.as_ref().filter(|(last, _)| *last == key);
            last.map(|(_, files)| Rc::clone(files))
        });
        if let Some(files) = known {
            return Ok(files);
        }
        let files = self.new_files()?;
        LAST_FILES.set(Some((key, Rc::clone(&files))));
        Ok(files)
    }

    fn new_files(&self) -> Result<Rc<dyn Loader>, twig::Error> {
        let disk = self.filesystem_loader()?;
        let state = self.lock();
        Ok(if state.embedded.is_empty() {
            Rc::new(disk)
        } else {
            let embedded = FilesystemLoader::with_file_system(
                EmbeddedFiles,
                Vec::<String>::new(),
                state.root.as_deref(),
            )?;
            for (namespace, paths) in &state.embedded {
                set_unchecked_paths(&embedded, paths, namespace)?;
            }
            Rc::new(DiskThenEmbedded { disk, embedded })
        })
    }

    /// Runs `change` on a loader with the current paths, and keeps its
    /// paths when it succeeds.
    fn change(
        &self,
        change: impl FnOnce(&FilesystemLoader) -> Result<(), twig::Error>,
    ) -> Result<(), twig::Error> {
        let mut state = self.lock();
        let loader = build(&state)?;
        change(&loader)?;
        state.paths = snapshot(&loader);
        state.version += 1;
        Ok(())
    }
}

/// `setPaths()` with paths that are not checked again.
fn set_unchecked_paths<F: FileSystem>(
    loader: &FilesystemLoader<F>,
    paths: &[String],
    namespace: &str,
) -> Result<(), twig::Error> {
    loader.set_paths(Vec::<String>::new(), namespace)?;
    for path in paths {
        loader.add_unchecked_path(path, namespace);
    }
    Ok(())
}

fn build(state: &State) -> Result<FilesystemLoader, twig::Error> {
    let loader = FilesystemLoader::new(Vec::<String>::new(), state.root.as_deref())?;
    for (namespace, paths) in &state.paths {
        set_unchecked_paths(&loader, paths, namespace)?;
    }
    Ok(loader)
}

fn snapshot(loader: &FilesystemLoader) -> Paths {
    loader
        .namespaces()
        .into_iter()
        .map(|namespace| {
            let paths = loader.paths(&namespace);
            (namespace, paths)
        })
        .collect()
}

/// The files of the program (`vendor://`) and of the disk, through
/// symfony-finder's `fs` layer, as PHP's functions see them through the
/// stream wrappers.
#[derive(Debug, Clone, Copy)]
struct EmbeddedFiles;

impl FileSystem for EmbeddedFiles {
    fn is_dir(&self, path: &str) -> bool {
        fs::is_dir(path.as_bytes())
    }

    fn is_file(&self, path: &str) -> bool {
        fs::is_file(path.as_bytes())
    }

    fn realpath(&self, path: &str) -> Option<String> {
        fs::realpath(path.as_bytes()).map(|path| String::from_utf8_lossy(&path).into_owned())
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, twig::Error> {
        fs::read(path.as_bytes()).map_err(|message| {
            twig::Error::exception(
                "ErrorException",
                format!("file_get_contents({path}): Failed to open stream: {message}"),
            )
        })
    }

    fn modified(&self, path: &str) -> Option<i64> {
        fs::stat(path.as_bytes()).map(|stat| stat.mtime)
    }

    fn current_dir(&self) -> String {
        std::env::current_dir().map_or_else(
            |_| String::new(),
            |dir| {
                String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(&dir))
                    .into_owned()
            },
        )
    }
}

/// The disk loader, then the loader of the embedded paths for a template
/// the disk does not have: the embedded paths come after the disk's.
/// A template neither has gets the disk loader's error.
struct DiskThenEmbedded {
    disk: FilesystemLoader,
    embedded: FilesystemLoader<EmbeddedFiles>,
}

impl DiskThenEmbedded {
    fn only_embedded(&self, name: &[u8]) -> bool {
        !self.disk.exists(name) && self.embedded.exists(name)
    }
}

impl Loader for DiskThenEmbedded {
    fn class(&self) -> &str {
        self.disk.class()
    }

    fn get_source_context(&self, name: &[u8]) -> Result<Source, twig::Error> {
        if self.only_embedded(name) {
            return self.embedded.get_source_context(name);
        }
        self.disk.get_source_context(name)
    }

    fn get_cache_key(&self, name: &[u8]) -> Result<Vec<u8>, twig::Error> {
        if self.only_embedded(name) {
            return self.embedded.get_cache_key(name);
        }
        self.disk.get_cache_key(name)
    }

    fn is_fresh(&self, name: &[u8], time: i64) -> Result<bool, twig::Error> {
        if self.only_embedded(name) {
            return self.embedded.is_fresh(name, time);
        }
        self.disk.is_fresh(name, time)
    }

    fn exists(&self, name: &[u8]) -> bool {
        self.disk.exists(name) || self.embedded.exists(name)
    }
}

/// The files of a service at each moment: a path that somebody adds later
/// counts too.
pub(super) struct ServiceFiles(pub Arc<FilesystemLoaderObject>);

impl Loader for ServiceFiles {
    fn class(&self) -> &str {
        CLASS
    }

    fn get_source_context(&self, name: &[u8]) -> Result<Source, twig::Error> {
        self.0.files()?.get_source_context(name)
    }

    fn get_cache_key(&self, name: &[u8]) -> Result<Vec<u8>, twig::Error> {
        self.0.files()?.get_cache_key(name)
    }

    fn is_fresh(&self, name: &[u8], time: i64) -> Result<bool, twig::Error> {
        self.0.files()?.is_fresh(name, time)
    }

    fn exists(&self, name: &[u8]) -> bool {
        self.0.files().is_ok_and(|files| files.exists(name))
    }
}

/// The compiled templates of an environment built from the container.
struct ServiceTemplates {
    strings: Vec<CompiledEntry>,
    files: CompiledLoader,
}

impl ServiceTemplates {
    fn string(&self, name: &[u8], index: Option<i64>) -> Option<&CompiledEntry> {
        self.strings
            .iter()
            .find(|(n, i, ..)| *n == name && *i == index)
    }
}

impl TemplateLoader for ServiceTemplates {
    fn compiled(
        &self,
        name: &[u8],
        index: Option<i64>,
    ) -> Result<&'static dyn CompiledTemplate, twig::Error> {
        match self.string(name, index) {
            Some((_, _, template, _)) => Ok(*template),
            None => self.files.compiled(name, index),
        }
    }

    fn exists(&self, name: &[u8]) -> bool {
        self.string(name, None).is_some() || self.files.exists(name)
    }

    fn source_context(&self, name: &[u8]) -> Result<Source, twig::Error> {
        match self.string(name, None) {
            Some((name, _, _, code)) => Ok(Source::new(
                code.to_vec(),
                String::from_utf8_lossy(name).into_owned(),
            )),
            None => self.files.source_context(name),
        }
    }
}

impl PhpObject for FilesystemLoaderObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case("Twig\\Loader\\LoaderInterface")
    }

    fn methods(&self) -> Vec<String> {
        [
            "getPaths",
            "getNamespaces",
            "setPaths",
            "addPath",
            "prependPath",
        ]
        .iter()
        .chain(&loader::METHODS)
        .map(|&name| name.to_owned())
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "getpaths" => {
                let namespace = namespace(arguments, 0);
                let paths = self
                    .paths()
                    .into_iter()
                    .find(|(n, _)| *n == namespace)
                    .map_or_default(|(_, paths)| paths);
                Ok(Value::Array(PhpArray::list(
                    paths.into_iter().map(Value::from),
                )))
            }
            "getnamespaces" => Ok(Value::Array(PhpArray::list(
                self.paths().into_iter().map(|(n, _)| Value::from(n)),
            ))),
            "setpaths" => {
                let (embedded, paths): (Vec<String>, Vec<String>) = path_list(arguments.first())
                    .into_iter()
                    .partition(|path| is_embedded(path));
                let namespace = namespace(arguments, 1);
                self.change(|loader| loader.set_paths(paths, &namespace))
                    .and_then(|()| {
                        let mut state = self.lock();
                        state.embedded.retain(|(n, _)| *n != namespace);
                        embedded.iter().try_for_each(|path| {
                            add_embedded(&mut state, path, &namespace, false, true)
                        })
                    })
                    .map(|()| Value::Null)
            }
            "addpath" | "prependpath" => {
                let path = text(arguments, 0);
                let namespace = namespace(arguments, 1);
                let first = name.eq_ignore_ascii_case("prependpath");
                let check = arguments.get(2).is_none_or(Value::is_truthy);
                if is_embedded(&path) {
                    add_embedded(&mut self.lock(), &path, &namespace, first, check)
                } else {
                    self.change(|loader| match (first, check) {
                        (true, true) => loader.prepend_path(&path, &namespace),
                        (false, true) => loader.add_path(&path, &namespace),
                        (true, false) => {
                            loader.prepend_unchecked_path(&path, &namespace);
                            Ok(())
                        }
                        (false, false) => {
                            loader.add_unchecked_path(&path, &namespace);
                            Ok(())
                        }
                    })
                }
                .map(|()| Value::Null)
            }
            _ => match self.files() {
                Ok(files) => loader::call(files.as_ref(), name, arguments)?,
                Err(error) => Err(error),
            },
        };
        Some(result.map_err(|e| super::thrown(&e)))
    }
}

/// The constructor arguments of a `FilesystemLoader` service:
/// `$paths` (0) and `$rootPath` (1), by position or by name.
///
/// # Errors
///
/// A `LoaderError` when a path is not a directory.
pub fn construct(arguments: &PhpArray) -> Result<Value, Thrown> {
    let argument = |i: i64, name: &str| {
        arguments
            .get(&Key::Int(i))
            .or_else(|| arguments.get(&Key::from(name)))
    };
    let paths = path_list(argument(0, "paths"));
    let root = argument(1, "rootPath")
        .filter(|root| !root.is_null())
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned());
    FilesystemLoaderObject::new(paths, root)
        .map(|loader| Value::Object(Arc::new(loader)))
        .map_err(|e| super::thrown(&e))
}

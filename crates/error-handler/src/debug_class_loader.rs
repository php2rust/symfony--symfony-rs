//! Port of Symfony\Component\ErrorHandler\DebugClassLoader.php.
//!
//! An autoloader that checks the classes it loads: case mismatches,
//! `@final`, `@internal` and `@deprecated` parents, interfaces and
//! traits, `@final` methods, properties and constants, virtual
//! `@method` annotations, and `@return` annotations that announce a
//! native return type. It reads the classes from the [`engine`]'s class
//! table, as upstream reads them through reflection.
//!
//! Differences:
//! - Patching source files (`SYMFONY_PATCH_TYPE_DECLARATIONS` with
//!   `force`: `patchMethod()`, `patchReturnTypeWillChange()`,
//!   `fixReturnStatements()`, `getUseStatements()`) is not ported: a
//!   converted application has no PHP files to rewrite. The checks run
//!   the same; nothing is written.
//! - `darwinRealpath()` is not ported: on macOS's case-insensitive file
//!   system the case check compares with the path `realpath()` gives.
//! - `enable()` does not autoload `ErrorHandler` and `LogLevel` first
//!   (a workaround for PHP bug 42098; the classes are compiled in).
//! - "Same vendor" `@method` notices for `Symfony\*` classes are skipped,
//!   as upstream skips them when Composer's `InstalledVersions` does not
//!   name `symfony/symfony` as the root package: a converted application
//!   has no Composer metadata.
//! - The static properties are per thread, as the [`engine`]'s state is.
//!
//! Upstream: symfony/error-handler DebugClassLoader.php

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::engine::{
    self, Autoloader, ClassEntry, ClassFinder, ClassKind, E_COMPILE_ERROR, E_CORE_ERROR, E_ERROR,
    E_PARSE, E_USER_DEPRECATED, MethodEntry, Visibility,
};
use crate::internal::tentative_types;

/// `SPECIAL_RETURN_TYPES`.
const SPECIAL_RETURN_TYPES: &[(&str, &str)] = &[
    ("void", "void"),
    ("null", "null"),
    ("resource", "resource"),
    ("boolean", "bool"),
    ("true", "true"),
    ("false", "false"),
    ("integer", "int"),
    ("array", "array"),
    ("bool", "bool"),
    ("callable", "callable"),
    ("float", "float"),
    ("int", "int"),
    ("iterable", "iterable"),
    ("object", "object"),
    ("string", "string"),
    ("non-empty-string", "string"),
    ("self", "self"),
    ("parent", "parent"),
    ("mixed", "mixed"),
    ("static", "static"),
    ("$this", "static"),
    ("list", "array"),
    ("non-empty-list", "array"),
    ("class-string", "string"),
    ("never", "never"),
];

/// `BUILTIN_RETURN_TYPES`.
const BUILTIN_RETURN_TYPES: &[&str] = &[
    "void", "array", "false", "bool", "callable", "float", "int", "iterable", "object", "string",
    "self", "parent", "mixed", "static", "null", "true", "never",
];

/// `MAGIC_METHODS`.
const MAGIC_METHODS: &[(&str, &str)] = &[
    ("__isset", "bool"),
    ("__sleep", "array"),
    ("__toString", "string"),
    ("__debugInfo", "array"),
    ("__serialize", "array"),
    ("__set", "void"),
    ("__unset", "void"),
    ("__unserialize", "void"),
    ("__wakeup", "void"),
];

/// The classes `checkClasses()` does not check: mocks and proxies.
const UNCHECKED_PARENTS: &[&str] = &[
    "PHPUnit\\Framework\\MockObject\\MockObject",
    "PHPUnit\\Framework\\MockObject\\Stub",
    "Prophecy\\Prophecy\\ProphecySubjectInterface",
    "Doctrine\\Persistence\\Proxy",
    "ProxyManager\\Proxy\\ProxyInterface",
    "Symfony\\Component\\VarExporter\\LazyObjectInterface",
    "Doctrine\\Common\\Persistence\\Proxy",
    "Mockery\\MockInterface",
    "Phake\\IMock",
];

const STATELESS_INVOCATION: &str = "PHPUnit\\Framework\\MockObject\\Matcher\\StatelessInvocation";

fn special_return_type(name: &str) -> Option<&'static str> {
    SPECIAL_RETURN_TYPES
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
}

/// A PHP array with string keys, in insertion order.
type Map<V> = Vec<(String, V)>;

fn map_get<'m, V>(map: &'m Map<V>, key: &str) -> Option<&'m V> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn map_set<V>(map: &mut Map<V>, key: &str, value: V) {
    if let Some((_, v)) = map.iter_mut().find(|(k, _)| k == key) {
        *v = value;
    } else {
        map.push((key.to_owned(), value));
    }
}

/// `$left + $right`.
fn map_union<V: Clone>(left: &Map<V>, right: &Map<V>) -> Map<V> {
    let mut union = left.clone();
    for (key, value) in right {
        if map_get(&union, key).is_none() {
            union.push((key.clone(), value.clone()));
        }
    }
    union
}

/// An entry of `self::$returnTypes[$class]`: `[$phpType, $docType,
/// $declaringClass, $declaringFile]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ReturnType {
    php: String,
    doc: String,
    class: String,
    file: String,
}

/// An entry of `self::$method[$class]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct VirtualMethod {
    interface: String,
    is_static: bool,
    return_type: String,
    /// The name with its signature: `foo($arg, int $n)`.
    name: String,
    description: Option<String>,
}

/// A vendor `getVendorEntry()` gives: a prefix, or the root namespace
/// (`true`, matches every vendor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vendor {
    Root,
    Prefix(String),
}

/// The static properties.
#[derive(Default)]
struct Statics {
    case_check: Option<u8>,
    checked_classes: HashSet<String>,
    r#final: HashMap<String, String>,
    final_methods: HashMap<String, Map<(String, String)>>,
    final_properties: HashMap<String, Map<String>>,
    final_constants: HashMap<String, Map<String>>,
    deprecated: HashMap<String, String>,
    internal: HashMap<String, String>,
    internal_methods: HashMap<String, Map<(String, String)>>,
    annotated_parameters: HashMap<String, Map<Map<String>>>,
    method: HashMap<String, Vec<VirtualMethod>>,
    /// `null` entries hide the types child classes get elsewhere.
    return_types: HashMap<String, Map<Option<ReturnType>>>,
    method_traits: HashMap<(String, u32), String>,
    namespace_remappings: Option<Map<String>>,
    vendor_prefix_cache: HashMap<String, Vendor>,
    /// `checkClasses()`'s offsets: interfaces, traits, classes.
    offsets: [usize; 3],
}

thread_local! {
    static STATICS: RefCell<Statics> = RefCell::new(Statics::default());
    /// The arguments of the `checkClass()` calls in progress.
    static CHECKS: RefCell<Vec<(String, Option<String>)>> = const { RefCell::new(Vec::new()) };
}

/// A `checkClass()` call in progress.
struct Check;

impl Check {
    fn start(class: &str, file: Option<&str>) -> Self {
        let check = (class.to_owned(), file.map(str::to_owned));
        CHECKS.with_borrow_mut(|checks| checks.push(check));
        Self
    }
}

impl Drop for Check {
    fn drop(&mut self) {
        CHECKS.with_borrow_mut(Vec::pop);
    }
}

fn st<R>(f: impl FnOnce(&mut Statics) -> R) -> R {
    STATICS.with(|s| f(&mut s.borrow_mut()))
}

/// `$this->patchTypes`.
#[derive(Debug, Clone)]
struct PatchTypes {
    force: Option<String>,
    php: String,
    deprecations: bool,
}

/// Autoloads classes and checks them.
pub struct DebugClassLoader {
    class_loader: Autoloader,
    is_finder: bool,
    loaded: Mutex<HashSet<String>>,
    patch_types: Mutex<PatchTypes>,
}

impl std::fmt::Debug for DebugClassLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugClassLoader")
            .field("class_loader", &self.class_loader)
            .finish_non_exhaustive()
    }
}

fn runtime_exception(message: String) -> Thrown {
    Thrown::new("RuntimeException", message, 0)
}

impl DebugClassLoader {
    /// `new DebugClassLoader($classLoader)`.
    pub fn new(class_loader: Autoloader) -> Self {
        let is_finder = class_loader.finder().is_some();
        let setting = symfony_console::env::env("SYMFONY_PATCH_TYPE_DECLARATIONS")
            .or_else(|| symfony_console::env::server("SYMFONY_PATCH_TYPE_DECLARATIONS"))
            .or_else(|| symfony_console::env::getenv("SYMFONY_PATCH_TYPE_DECLARATIONS"))
            .unwrap_or_default();
        let parsed = parse_str(&setting);
        let mut force = map_get(&parsed, "force").cloned();
        if force.as_deref() == Some("phpdoc") {
            force = Some("docblock".to_owned());
        }
        let patch_types = PatchTypes {
            force,
            php: map_get(&parsed, "php")
                .cloned()
                .unwrap_or_else(|| "8.4".to_owned()),
            deprecations: map_get(&parsed, "deprecations").is_none_or(|v| truthy(v)),
        };
        if st(|s| s.case_check.is_none()) {
            let case_check = case_check();
            st(|s| s.case_check = Some(case_check));
        }
        Self {
            class_loader,
            is_finder,
            loaded: Mutex::new(HashSet::new()),
            patch_types: Mutex::new(patch_types),
        }
    }

    fn loaded(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.loaded.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn patch_types(&self) -> std::sync::MutexGuard<'_, PatchTypes> {
        self.patch_types
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `getClassLoader()`.
    pub const fn get_class_loader(&self) -> &Autoloader {
        &self.class_loader
    }

    /// `enable($deprecationsNamespacesMapping)`: wraps every autoloader.
    pub fn enable(deprecations_namespaces_mapping: Option<Vec<(String, String)>>) {
        let functions = engine::spl_autoload_functions();
        st(|s| {
            s.namespace_remappings = deprecations_namespaces_mapping;
            s.vendor_prefix_cache.clear();
        });
        engine::spl_autoload_unregister_all();
        for function in functions {
            let function = match function {
                Autoloader::Debug(_) => function,
                other => Autoloader::Debug(Arc::new(Self::new(other))),
            };
            engine::spl_autoload_register(function);
        }
    }

    /// `disable()`: unwraps them.
    pub fn disable() {
        let functions = engine::spl_autoload_functions();
        st(|s| {
            s.namespace_remappings = None;
            s.vendor_prefix_cache.clear();
        });
        engine::spl_autoload_unregister_all();
        for function in functions {
            let function = match function {
                Autoloader::Debug(debug) => debug.get_class_loader().clone(),
                other => other,
            };
            engine::spl_autoload_register(function);
        }
    }

    /// `checkClasses()`: checks the classes declared since the last call.
    pub fn check_classes() -> Result<bool, Thrown> {
        let loader =
            engine::spl_autoload_functions()
                .into_iter()
                .find_map(|function| match function {
                    Autoloader::Debug(debug) => Some(debug),
                    _ => None,
                });
        let Some(loader) = loader else {
            return Ok(false);
        };
        for (slot, kind) in [ClassKind::Interface, ClassKind::Trait, ClassKind::Class]
            .into_iter()
            .enumerate()
        {
            let symbols = engine::get_declared(kind);
            let mut i = st(|s| s.offsets[slot]);
            while i < symbols.len() {
                let symbol = &symbols[i];
                let unchecked = UNCHECKED_PARENTS
                    .iter()
                    .any(|parent| engine::is_subclass_of(symbol, parent))
                    || (engine::is_subclass_of(
                        symbol,
                        "Symfony\\Component\\DependencyInjection\\Argument\\LazyClosure",
                    ) && symbol.contains("@anonymous\0"));
                if !unchecked {
                    loader.check_class(symbol, None)?;
                }
                i += 1;
            }
            st(|s| s.offsets[slot] = i);
        }
        Ok(true)
    }

    /// `findFile($class)`.
    pub fn find_file(&self, class: &str) -> Result<Option<String>, Thrown> {
        if !self.is_finder {
            return Ok(None);
        }
        let Some(finder) = self.class_loader.finder() else {
            return Ok(None);
        };
        Ok(finder.find_file(class)?.filter(|f| !f.is_empty()))
    }

    /// `loadClass($class)`: loads it, then checks it.
    pub fn load_class(&self, class: &str) -> Result<(), Thrown> {
        let level = engine::error_reporting();
        engine::set_error_reporting(level | E_PARSE | E_ERROR | E_CORE_ERROR | E_COMPILE_ERROR);
        let loaded: Result<Option<String>, Thrown> = (|| {
            if self.is_finder && !self.loaded().contains(class) {
                self.loaded().insert(class.to_owned());
                let file = self.find_file(class)?.unwrap_or_default();
                if !file.is_empty() && !engine::include(&file)? {
                    return Ok(None);
                }
                Ok(Some(file))
            } else {
                self.class_loader.call(class)?;
                Ok(Some(String::new()))
            }
        })();
        engine::set_error_reporting(level);
        match loaded? {
            Some(file) => self.check_class(class, Some(&file)),
            None => Ok(()),
        }
    }

    /// The arguments of the `checkClass()` calls in progress on this
    /// thread, the innermost first: what an error handler finds with
    /// `debug_backtrace()` in PHP.
    pub fn checks_in_progress() -> Vec<(String, Option<String>)> {
        CHECKS.with_borrow(|checks| checks.iter().rev().cloned().collect())
    }

    /// `checkClass($class, $file)`.
    fn check_class(&self, class: &str, file: Option<&str>) -> Result<(), Thrown> {
        let _check = Check::start(class, file);
        let exists = file.is_none() || engine::class(class).is_some();
        let class = match file {
            Some(_) => class.strip_prefix('\\').unwrap_or(class),
            None => class,
        };
        let refl = if exists {
            if st(|s| !s.checked_classes.insert(class.to_owned())) {
                return Ok(());
            }
            let Some(entry) = engine::class(class) else {
                return Err(Thrown::new(
                    "ReflectionException",
                    format!("Class \"{class}\" does not exist"),
                    -1,
                ));
            };
            if file.is_none() && entry.is_internal() {
                return Ok(());
            }
            let name = entry.name.clone();
            if name != class && name.eq_ignore_ascii_case(class) {
                return Err(runtime_exception(format!(
                    "Case mismatch between loaded and declared class names: \"{class}\" vs \"{name}\"."
                )));
            }
            for message in self.check_annotations(&entry, &name)? {
                engine::silence(|| engine::trigger_error(&message, E_USER_DEPRECATED))?;
            }
            Some(entry)
        } else {
            None
        };
        let Some(file) = file.filter(|f| !f.is_empty()) else {
            return Ok(());
        };
        let Some(refl) = refl else {
            if class.contains('/') {
                return Err(runtime_exception(format!(
                    "Trying to autoload a class with an invalid name \"{class}\". Be careful that the namespace separator is \"\\\" in PHP, not \"/\"."
                )));
            }
            return Err(runtime_exception(format!(
                "The autoloader expected class \"{class}\" to be defined in file \"{file}\". The file was found but the class was not in it, the class name or namespace probably has a typo."
            )));
        };
        if st(|s| s.case_check.unwrap_or(0)) != 0
            && let Some([a, b, c]) = Self::check_case(&refl, file, class)
        {
            return Err(runtime_exception(format!(
                "Case mismatch between class and real file names: \"{a}\" vs \"{b}\" in \"{c}\"."
            )));
        }
        Ok(())
    }

    /// `checkAnnotations($refl, $class)`: the deprecation messages for
    /// the class.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in one piece to follow it"
    )]
    pub fn check_annotations(&self, refl: &ClassEntry, class: &str) -> Result<Vec<String>, Thrown> {
        if class == "Symfony\\Bridge\\PhpUnit\\Legacy\\SymfonyTestsListenerForV7"
            || class == "Symfony\\Bridge\\PhpUnit\\Legacy\\SymfonyTestsListenerForV6"
        {
            return Ok(Vec::new());
        }
        let mut deprecations = Vec::new();

        let class_name = if class.contains("@anonymous\0") {
            let base = engine::get_parent_class(class)
                .or_else(|| engine::class_implements(class).into_iter().next())
                .unwrap_or_else(|| "class".to_owned());
            format!("{base}@anonymous")
        } else {
            class.to_owned()
        };

        let parent = engine::get_parent_class(class);
        st(|s| s.return_types.insert(class.to_owned(), Vec::new()));
        let mut class_templates: Vec<String> = Vec::new();

        // Detect annotations on the class
        let doc = parse_php_doc(refl.doc.as_deref());
        if !doc.is_empty() {
            class_templates = doc.templates();

            for annotation in ["final", "deprecated", "internal"] {
                if let Some(description) = doc.first(annotation) {
                    let value = annotation_description(description, &['.', '!']);
                    st(|s| {
                        match annotation {
                            "final" => &mut s.r#final,
                            "deprecated" => &mut s.deprecated,
                            _ => &mut s.internal,
                        }
                        .insert(class.to_owned(), value);
                    });
                }
            }

            if refl.is_interface() || refl.is_abstract() {
                for (name, virtual_method) in doc.methods.iter().flatten() {
                    let magic = if virtual_method.is_static {
                        "__callStatic"
                    } else {
                        "__call"
                    };
                    if engine::has_method(class, magic) {
                        // When the interface has "virtual" @method declarations but at the same time contains a __call/__callStatic magic method,
                        // do not trigger a deprecation notice.
                        continue;
                    }
                    if engine::has_method(class, name) {
                        // The abstract class already declares the method, so the @method annotation is just documentation.
                        continue;
                    }
                    st(|s| {
                        s.method
                            .entry(class.to_owned())
                            .or_default()
                            .push(VirtualMethod {
                                interface: class.to_owned(),
                                is_static: virtual_method.is_static,
                                return_type: virtual_method.return_type.clone(),
                                name: format!("{name}{}", virtual_method.signature),
                                description: virtual_method.description.clone(),
                            });
                    });

                    if !virtual_method.return_type.is_empty() {
                        self.set_return_type(
                            &virtual_method.return_type,
                            &refl.name,
                            name,
                            refl.file.as_deref().unwrap_or_default(),
                            parent.as_deref(),
                            None,
                            &class_templates,
                        );
                    }
                }
            }
        }

        let mut parent_and_own_interfaces = Self::get_own_interfaces(class, parent.as_deref());
        if let Some(parent) = &parent {
            if !parent_and_own_interfaces.contains(parent) {
                parent_and_own_interfaces.push(parent.clone());
            }

            if st(|s| !s.checked_classes.contains(parent)) {
                self.check_class(parent, None)?;
            }

            if let Some(message) = st(|s| s.r#final.get(parent).cloned()) {
                deprecations.push(format!(
                    "The \"{parent}\" class is considered final{message} It may change without further notice as of its next major version. You should not extend it from \"{class_name}\"."
                ));
            }
        }

        // When the parent is a concrete class, the interfaces it implements are its own to fulfil.
        let parent_interfaces = match &parent {
            Some(parent) if st(|s| !s.method.contains_key(parent)) => {
                engine::class_implements(parent)
            }
            _ => Vec::new(),
        };

        // Detect if the parent is annotated
        let mut uses = parent_and_own_interfaces.clone();
        for r#use in engine::class_uses(class) {
            if !uses.contains(&r#use) {
                uses.push(r#use);
            }
        }
        for r#use in &uses {
            if st(|s| !s.checked_classes.contains(r#use)) {
                self.check_class(r#use, None)?;
            }
            let deprecated = st(|s| {
                (!s.deprecated.contains_key(class))
                    .then(|| s.deprecated.get(r#use).cloned())
                    .flatten()
            });
            if let Some(message) = deprecated
                && !Self::are_from_the_same_vendor(class, r#use)
            {
                let r#type = kind_name(class);
                let verb = if engine::class_exists(r#use, ClassKind::Class)
                    || engine::class_exists(class, ClassKind::Interface)
                {
                    "extends"
                } else if engine::class_exists(r#use, ClassKind::Interface) {
                    "implements"
                } else {
                    "uses"
                };
                deprecations.push(format!(
                    "The \"{class_name}\" {type} {verb} \"{use}\" that is deprecated{message}",
                    r#type = r#type,
                    r#use = r#use
                ));
            }
            if let Some(message) = st(|s| s.internal.get(r#use).cloned())
                && !Self::are_from_the_same_vendor(class, r#use)
            {
                let kind = if engine::class_exists(r#use, ClassKind::Class) {
                    "class"
                } else if engine::class_exists(r#use, ClassKind::Interface) {
                    "interface"
                } else {
                    "trait"
                };
                deprecations.push(format!(
                    "The \"{use}\" {kind} is considered internal{message} It may change without further notice. You should not use it from \"{class_name}\".",
                    r#use = r#use
                ));
            }
            if let Some(methods) = st(|s| s.method.get(r#use).cloned()) {
                if refl.is_abstract() || refl.is_interface() {
                    // Abstract classes and interfaces inherit @method from interfaces they implement.
                    st(|s| {
                        s.method
                            .entry(class.to_owned())
                            .or_default()
                            .extend(methods);
                    });
                } else {
                    if Self::are_from_the_same_vendor(class, r#use)
                        && class_name.starts_with("Symfony\\")
                    {
                        // skip "same vendor" @method deprecations for Symfony\* classes
                        continue;
                    }
                    for method in methods {
                        if parent_interfaces.contains(&method.interface) {
                            // Already implemented by a concrete parent class.
                            continue;
                        }
                        let real_name = method.name.split('(').next().unwrap_or_default();
                        let implemented =
                            engine::get_method(class, real_name).is_some_and(|(_, m)| {
                                m.is_public() && m.is_static() == method.is_static
                            });
                        if !implemented {
                            deprecations.push(format!(
                                "Class \"{class_name}\" should implement method \"{}{}::{}{}\"{}",
                                if method.is_static { "static " } else { "" },
                                method.interface,
                                method.name,
                                if method.return_type.is_empty() {
                                    String::new()
                                } else {
                                    format!(": {}", method.return_type)
                                },
                                method
                                    .description
                                    .as_ref()
                                    .map_or_else(|| ".".to_owned(), |d| format!(": {d}")),
                            ));
                        }
                    }
                }
            }
        }

        if engine::exists(class, ClassKind::Trait)? {
            let file = refl.file.clone().unwrap_or_default();
            for (_, method) in engine::get_methods(class) {
                if method.file.as_deref().unwrap_or_default() == file {
                    st(|s| {
                        s.method_traits
                            .insert((file.clone(), method.start_line), class.to_owned());
                    });
                }
            }
            Self::check_attributes(refl, class, &mut deprecations)?;
            return Ok(deprecations);
        }

        // Inherit @final, @internal, @param and @return annotations for methods
        st(|s| {
            s.final_methods.insert(class.to_owned(), Vec::new());
            s.internal_methods.insert(class.to_owned(), Vec::new());
            s.annotated_parameters.insert(class.to_owned(), Vec::new());
            s.final_properties.insert(class.to_owned(), Vec::new());
            s.final_constants.insert(class.to_owned(), Vec::new());
        });
        for r#use in &parent_and_own_interfaces {
            st(|s| {
                inherit(&mut s.final_methods, class, r#use);
                inherit(&mut s.internal_methods, class, r#use);
                inherit(&mut s.annotated_parameters, class, r#use);
                inherit(&mut s.return_types, class, r#use);
                inherit(&mut s.final_properties, class, r#use);
                inherit(&mut s.final_constants, class, r#use);
            });

            if let Some(types) = tentative_types::return_types(r#use) {
                for (method, return_type) in types {
                    let return_type = return_type
                        .split('|')
                        .map(|t| {
                            if t != "?" && !BUILTIN_RETURN_TYPES.contains(&t) {
                                format!("\\{t}")
                            } else {
                                t.to_owned()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("|");
                    let doc_type = match return_type.strip_prefix('?') {
                        Some(rest) => format!("{rest}|null"),
                        None => return_type.clone(),
                    };
                    st(|s| {
                        let types = s.return_types.entry(class.to_owned()).or_default();
                        if map_get(types, method).is_none() {
                            types.push((
                                (*method).to_owned(),
                                Some(ReturnType {
                                    php: return_type.clone(),
                                    doc: doc_type,
                                    class: r#use.clone(),
                                    file: String::new(),
                                }),
                            ));
                        }
                    });
                }
            }
        }

        for (method_class, method) in engine::get_methods(class) {
            if method_class != class {
                continue;
            }
            self.check_method(
                class,
                &class_name,
                parent.as_deref(),
                &method,
                &class_templates,
                &mut deprecations,
            )?;
        }

        if !(st(|s| s.r#final.contains_key(class)) || refl.is_final()) {
            let constants = engine::get_constants(class)
                .into_iter()
                .filter(|(_, c)| c.visibility != Visibility::Private)
                .map(|(declaring, c)| (declaring, c.name, c.doc, true));
            let properties = engine::get_properties(class)
                .into_iter()
                .filter(|(_, p)| p.visibility != Visibility::Private)
                .map(|(declaring, p)| (declaring, p.name, p.doc, p.has_type));
            for (is_constant, reflectors) in [
                (true, constants.collect::<Vec<_>>()),
                (false, properties.collect::<Vec<_>>()),
            ] {
                for (declaring, name, doc, has_type) in reflectors {
                    if declaring != class {
                        continue;
                    }
                    let doc = parse_php_doc(doc.as_deref());
                    for r#use in &parent_and_own_interfaces {
                        let declared_final = st(|s| {
                            let map = if is_constant {
                                &s.final_constants
                            } else {
                                &s.final_properties
                            };
                            map.get(r#use).and_then(|m| map_get(m, &name)).cloned()
                        });
                        if let Some(declared_in) = declared_final
                            && !doc.has("deprecated")
                            && (is_constant
                                || substr_to_last(r#use, r#use) != substr_to_last(r#use, class))
                        {
                            deprecations.push(if is_constant {
                                format!(
                                    "The \"{declared_in}::{name}\" constant is considered final. You should not override it in \"{class}\"."
                                )
                            } else {
                                format!(
                                    "The \"{declared_in}::${name}\" property is considered final. You should not override it in \"{class}\"."
                                )
                            });
                        }
                    }

                    if doc.has("final")
                        || (!is_constant && class.starts_with("Symfony\\") && !has_type)
                    {
                        st(|s| {
                            let map = if is_constant {
                                &mut s.final_constants
                            } else {
                                &mut s.final_properties
                            };
                            map_set(
                                map.entry(class.to_owned()).or_default(),
                                &name,
                                class.to_owned(),
                            );
                        });
                    }
                }
            }
        }

        Self::check_attributes(refl, class, &mut deprecations)?;

        Ok(deprecations)
    }

    /// `checkAttributes($refl, $class, $deprecations)`: reports the
    /// attributes that name a missing class in the namespace of the class
    /// that has them, or below it. PHP puts an attribute there when its
    /// `use` statement is missing. The attributes of other namespaces are
    /// not reported: such a class can be missing on purpose.
    fn check_attributes(
        refl: &ClassEntry,
        class: &str,
        deprecations: &mut Vec<String>,
    ) -> Result<(), Thrown> {
        if class.contains("@anonymous\0") {
            return Ok(());
        }
        let Some(separator) = class.rfind('\\') else {
            return Ok(());
        };
        let namespace = &class[..=separator];

        // A trait reports its own attributes. Constants and properties do
        // not say which trait they come from: name and attribute tell.
        let mut from_traits = Vec::new();
        attributes_of_traits(class, &mut from_traits);

        let mut collect = |attributes: &[String], target: &str, member: &str| {
            for name in attributes {
                if name.starts_with(namespace)
                    && !from_traits
                        .iter()
                        .any(|(m, a)| !member.is_empty() && m == member && a == name)
                {
                    match engine::exists(name, ClassKind::Class) {
                        Ok(true) => {}
                        Ok(false) => deprecations.push(format!(
                            "Attribute \"{name}\" used on \"{target}\" does not exist. Did you forget a \"use\" statement?"
                        )),
                        // A plain Error is a missing parent, interface or
                        // trait of the attribute.
                        Err(e) if e.class == "Error" => deprecations.push(format!(
                            "Attribute \"{name}\" used on \"{target}\" cannot be loaded: {}",
                            String::from_utf8_lossy(e.message.as_bytes())
                        )),
                        Err(e) => return Err(e),
                    }
                }
            }
            Ok(())
        };

        collect(&refl.attributes, class, "")?;
        for (declaring, constant) in engine::get_constants(class) {
            if declaring == class {
                let name = &constant.name;
                collect(&constant.attributes, &format!("{class}::{name}"), name)?;
            }
        }
        for (declaring, property) in engine::get_properties(class) {
            // A promoted property has the attributes of its parameter.
            if declaring == class && !property.is_promoted() {
                let name = format!("${}", property.name);
                collect(&property.attributes, &format!("{class}::{name}"), &name)?;
            }
        }
        for (declaring, method) in engine::get_methods(class) {
            // A method keeps the file and the line of its trait.
            let place = (method.file.clone().unwrap_or_default(), method.start_line);
            if declaring != class || st(|s| s.method_traits.get(&place).is_some_and(|t| t != class))
            {
                continue;
            }
            let name = &method.name;
            collect(&method.attributes, &format!("{class}::{name}()"), "")?;
            for (parameter, attributes) in &method.parameter_attributes {
                collect(attributes, &format!("{class}::{name}(${parameter})"), "")?;
            }
        }
        Ok(())
    }

    /// The body of `checkAnnotations()`'s loop over the class's own
    /// methods.
    #[expect(
        clippy::too_many_lines,
        reason = "the loop body of one upstream method"
    )]
    fn check_method(
        &self,
        class: &str,
        class_name: &str,
        parent: Option<&str>,
        method: &MethodEntry,
        class_templates: &[String],
        deprecations: &mut Vec<String>,
    ) -> Result<(), Thrown> {
        let method_file = method.file.clone().unwrap_or_default();
        // If this method was introduced via a trait, use the trait's vendor for checks.
        let trait_class = st(|s| {
            s.method_traits
                .get(&(method_file.clone(), method.start_line))
                .cloned()
        });
        let vendor_class = trait_class.as_deref().unwrap_or(class);

        if let Some(parent) = parent
            && let Some((declaring_class, message)) = st(|s| {
                s.final_methods
                    .get(parent)
                    .and_then(|m| map_get(m, &method.name))
                    .cloned()
            })
        {
            deprecations.push(format!(
                "The \"{declaring_class}::{}()\" method is considered final{message} It may change without further notice as of its next major version. You should not extend it from \"{class_name}\".",
                method.name
            ));
        }

        if let Some((declaring_class, message)) = st(|s| {
            s.internal_methods
                .get(class)
                .and_then(|m| map_get(m, &method.name))
                .cloned()
        }) && !Self::are_from_the_same_vendor(vendor_class, &declaring_class)
        {
            deprecations.push(format!(
                "The \"{declaring_class}::{}()\" method is considered internal{message} It may change without further notice. You should not extend it from \"{class_name}\".",
                method.name
            ));
        }

        // To read method annotations
        let mut doc = parse_php_doc(method.doc.as_deref());
        let method_templates = doc.templates();
        let templates: Vec<String> = if doc.template.is_some() || doc.template_covariant.is_some() {
            class_templates
                .iter()
                .cloned()
                .chain(method_templates)
                .collect()
        } else {
            class_templates.to_vec()
        };

        if !templates.is_empty() && method.return_type.is_some() {
            doc.unset_return();
        }

        if let Some(annotated) = st(|s| {
            s.annotated_parameters
                .get(class)
                .and_then(|m| map_get(m, &method.name))
                .cloned()
        }) {
            for (parameter_name, deprecation) in annotated {
                if !method.parameters.contains(&parameter_name)
                    && doc
                        .params
                        .as_ref()
                        .is_none_or(|p| map_get(p, &parameter_name).is_none())
                {
                    deprecations.push(deprecation.replacen("%s", class_name, 1));
                }
            }
        }

        let force_patch_types = self.patch_types().force.clone();

        // `$canAddReturnType` only decides whether the method's file is
        // patched, which is not ported.
        if force_patch_types.is_some()
            && !method_file.contains(&format!(
                "{sep}vendor{sep}",
                sep = std::path::MAIN_SEPARATOR
            ))
        {
            self.patch_types().force = Some(
                force_patch_types
                    .clone()
                    .filter(|f| truthy(f))
                    .unwrap_or_else(|| "docblock".to_owned()),
            );
        }
        let force = self.patch_types().force.clone();

        // Patching the method's file (#[\ReturnTypeWillChange], @return) is not ported.
        let inherited = st(|s| {
            s.return_types
                .get(class)
                .and_then(|m| map_get(m, &method.name))
                .cloned()
        });
        let mut return_type: Option<ReturnType> = inherited.flatten();
        if return_type.is_none() {
            return_type = MAGIC_METHODS
                .iter()
                .find(|(m, _)| *m == method.name)
                .map(|(_, t)| ReturnType {
                    php: (*t).to_owned(),
                    doc: (*t).to_owned(),
                    class: String::new(),
                    file: String::new(),
                });
        }
        if let Some(return_type) = return_type
            && method.return_type.is_none()
            && doc.r#return.is_none()
        {
            let normalized_type = return_type.php;
            let declaring_class = return_type.class;
            if !doc.has("deprecated")
                && !Self::are_from_the_same_vendor(vendor_class, &declaring_class)
            {
                if force.as_deref() == Some("docblock") {
                    // patchMethod(): not ported.
                } else if !declaring_class.is_empty() && self.patch_types().deprecations {
                    let what = if engine::exists(&declaring_class, ClassKind::Interface)? {
                        "implementation"
                    } else {
                        "child class"
                    };
                    deprecations.push(format!(
                        "Method \"{declaring_class}::{}()\" might add \"{normalized_type}\" as a native return type declaration in the future. Do the same in {what} \"{class_name}\" now to avoid errors or add an explicit @return annotation to suppress this message.",
                        method.name
                    ));
                }
            }
        }

        if doc.is_empty() {
            self.patch_types().force = force_patch_types;
            return Ok(());
        }

        // The "@return" tag does not matter when there is a native type.
        if let Some(doc_return) = &doc.r#return
            && (force_patch_types.is_some() || method.return_type.is_none())
        {
            self.set_return_type(
                doc_return,
                class,
                &method.name,
                &method_file,
                parent,
                method.return_type.as_deref(),
                &templates,
            );
            // fixReturnStatements(): not ported.
            if method.is_private() {
                st(|s| {
                    if let Some(types) = s.return_types.get_mut(class) {
                        types.retain(|(m, _)| *m != method.name);
                    }
                });
            }
        }

        self.patch_types().force = force_patch_types;

        if method.is_private() {
            return Ok(());
        }

        let mut final_or_internal = false;

        for annotation in ["final", "internal"] {
            if let Some(description) = doc.first(annotation) {
                let value = (
                    class.to_owned(),
                    if description.is_empty() {
                        ".".to_owned()
                    } else if description.ends_with(|c: char| c.is_ascii_punctuation()) {
                        format!(" {description}")
                    } else {
                        format!(" {description}.")
                    },
                );
                st(|s| {
                    let map = if annotation == "final" {
                        &mut s.final_methods
                    } else {
                        &mut s.internal_methods
                    };
                    map_set(
                        map.entry(class.to_owned()).or_default(),
                        &method.name,
                        value,
                    );
                });
                final_or_internal = true;
            }
        }

        let Some(params) = &doc.params else {
            return Ok(());
        };
        if final_or_internal || method.is_constructor() || class == STATELESS_INVOCATION {
            return Ok(());
        }
        let defined_parameters = &method.parameters;
        let kind = if engine::exists(class_name, ClassKind::Interface)? {
            "interface"
        } else {
            "parent class"
        };
        for (parameter_name, parameter_type) in params {
            if !defined_parameters.contains(parameter_name) {
                let message = format!(
                    "The \"%s::{}()\" method will require a new \"{}${parameter_name}\" argument in the next major version of its {kind} \"{class_name}\", not defining it is deprecated.",
                    method.name,
                    if parameter_type.is_empty() {
                        String::new()
                    } else {
                        format!("{parameter_type} ")
                    },
                );
                st(|s| {
                    let methods = s.annotated_parameters.entry(class.to_owned()).or_default();
                    if map_get(methods, &method.name).is_none() {
                        methods.push((method.name.clone(), Vec::new()));
                    }
                    if let Some((_, parameters)) =
                        methods.iter_mut().find(|(m, _)| *m == method.name)
                    {
                        map_set(parameters, parameter_name, message);
                    }
                });
            }
        }
        Ok(())
    }

    /// `checkCase($refl, $file, $class)`: the class's and the file's
    /// names when they differ only by case.
    pub fn check_case(refl: &ClassEntry, file: &str, class: &str) -> Option<[String; 3]> {
        let sep = std::path::MAIN_SEPARATOR_STR;
        let extension = file.rfind('.').map_or("", |i| &file[i..]);
        let class_file = format!("{class}{extension}");
        let class_parts: Vec<&str> = class_file.split('\\').collect();
        let normalized = file.replace('/', sep);
        let mut tail: Vec<&str> = normalized.split(sep).collect();

        let mut i = tail.len();
        let mut j = class_parts.len();
        while i > 0 && j > 0 && tail[i - 1] == class_parts[j - 1] {
            i -= 1;
            j -= 1;
        }
        tail.drain(..i);
        if tail.is_empty() {
            return None;
        }
        let tail = format!("{sep}{}", tail.join(sep));
        let tail_len = tail.len();
        let declared = refl.file.clone().unwrap_or_default();
        if declared.len() < tail_len || !declared.is_char_boundary(declared.len() - tail_len) {
            return None;
        }
        let real_tail = &declared[declared.len() - tail_len..];
        if real_tail.eq_ignore_ascii_case(&tail) && real_tail != tail {
            return Some([
                tail[1..].to_owned(),
                real_tail[1..].to_owned(),
                declared[..=declared.len() - tail_len].to_owned(),
            ]);
        }
        None
    }

    /// `getOwnInterfaces($class, $parent)`.
    fn get_own_interfaces(class: &str, parent: Option<&str>) -> Vec<String> {
        let mut own = engine::class_implements(class);
        if let Some(parent) = parent {
            let inherited = engine::class_implements(parent);
            own.retain(|i| !inherited.contains(i));
        }
        for interface in own.clone() {
            let extended = engine::class_implements(&interface);
            own.retain(|i| !extended.contains(i));
        }
        own
    }

    /// `areFromTheSameVendor($class, $use)`.
    fn are_from_the_same_vendor(class: &str, r#use: &str) -> bool {
        let vendor = Self::get_vendor_entry(class);
        vendor == Vendor::Root || vendor == Self::get_vendor_entry(r#use)
    }

    /// `getVendorEntry($class)`.
    fn get_vendor_entry(class: &str) -> Vendor {
        if let Some(vendor) = st(|s| s.vendor_prefix_cache.get(class).cloned()) {
            return vendor;
        }
        let lookup_key = if class.contains("@anonymous\0") {
            engine::class(class)
                .and_then(|c| c.file)
                .and_then(|file| php2rs_compatibility_tools::value::path::to_path(file.as_bytes()))
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|source| declared_namespace(&String::from_utf8_lossy(&source)))
                .unwrap_or_default()
        } else {
            class.to_owned()
        };

        let vendor = st(|s| {
            let remappings = s.namespace_remappings.as_ref()?;
            let mut mapped = lookup_key.as_str();
            loop {
                if let Some(value) = map_get(remappings, mapped) {
                    return Some(Vendor::Prefix(value.clone()));
                }
                let pos = mapped.rfind('\\')?;
                mapped = &mapped[..pos];
            }
        });
        let vendor = vendor.unwrap_or_else(|| {
            let sep = lookup_key
                .find('\\')
                .filter(|&p| p > 0)
                .or_else(|| lookup_key.find('_').filter(|&p| p > 0));
            sep.map_or(Vendor::Root, |sep| {
                Vendor::Prefix(lookup_key[..sep].to_owned())
            })
        });
        st(|s| {
            s.vendor_prefix_cache
                .insert(class.to_owned(), vendor.clone())
        });
        vendor
    }

    /// `setReturnType($types, $class, $method, $filename, $parent,
    /// $returnType, $templates)`: `return_type` is the method's native
    /// return type, if any.
    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "one upstream method with its parameters"
    )]
    fn set_return_type(
        &self,
        types: &str,
        class: &str,
        method: &str,
        filename: &str,
        parent: Option<&str>,
        return_type: Option<&str>,
        templates: &[String],
    ) {
        if method == "__construct" {
            return;
        }
        let set = |entry: Option<ReturnType>| {
            st(|s| {
                map_set(
                    s.return_types.entry(class.to_owned()).or_default(),
                    method,
                    entry,
                );
            });
        };
        if types == "null" {
            set(Some(ReturnType {
                php: "null".to_owned(),
                doc: "null".to_owned(),
                class: class.to_owned(),
                file: filename.to_owned(),
            }));
            return;
        }
        let existing = || {
            st(|s| {
                s.return_types
                    .get(class)
                    .and_then(|m| map_get(m, method))
                    .is_some_and(Option::is_some)
            })
        };

        let mut nullable = false;
        let mut types = types;
        if let Some(rest) = types.strip_prefix("null|") {
            types = rest;
            nullable = true;
        } else if let Some(rest) = types.strip_suffix("|null") {
            types = rest;
            nullable = true;
        }
        let named_return_type = return_type
            .filter(|t| !t.contains(['|', '&']))
            .map(|t| t.trim_start_matches('?'));
        let has_return_type = return_type.is_some();
        let glue = if types.contains('&') { '&' } else { '|' };
        let mut types_map: Map<Vec<String>> = Vec::new();
        for t in types.split(glue) {
            if templates.iter().any(|template| template == t) {
                // there is no native type for a template, but $class remains the declaring class for its child classes
                if existing() {
                    st(|s| {
                        if let Some(Some(entry)) = s
                            .return_types
                            .get_mut(class)
                            .and_then(|m| m.iter_mut().find(|(k, _)| k == method))
                            .map(|(_, v)| v)
                        {
                            class.clone_into(&mut entry.class);
                        }
                    });
                } else {
                    // a null entry hides the types that child classes get from their own interfaces
                    set(None);
                }
                return;
            }
            let t =
                special_return_type(&t.to_lowercase()).map_or_else(|| t.to_owned(), str::to_owned);
            let normalized = normalize_type(&t, class, parent, named_return_type);
            match types_map.iter_mut().find(|(k, _)| *k == normalized) {
                Some((_, values)) => {
                    if !values.contains(&t) {
                        values.push(t);
                    }
                }
                None => types_map.push((normalized, vec![t])),
            }
        }

        let array_type = vec!["array".to_owned()];
        if let Some(array) = map_get(&types_map, "array").cloned() {
            if map_get(&types_map, "Traversable").is_some()
                || map_get(&types_map, "\\Traversable").is_some()
            {
                let iterable = if array == array_type {
                    vec!["iterable".to_owned()]
                } else {
                    array
                };
                map_set(&mut types_map, "iterable", iterable);
                types_map
                    .retain(|(k, _)| k != "array" && k != "Traversable" && k != "\\Traversable");
            } else if array != array_type && existing() && !has_return_type {
                return;
            }
        }

        if let Some(array) = map_get(&types_map, "array").cloned()
            && map_get(&types_map, "iterable").is_some()
        {
            if array != array_type {
                map_set(&mut types_map, "iterable", array);
            }
            types_map.retain(|(k, _)| k != "array");
        }

        let mut iterable = true;
        let mut object = true;
        for (n, _) in &types_map {
            if n != "null" {
                iterable = iterable && (n == "array" || n == "iterable" || n.contains("Iterator"));
                object = object
                    && (["callable", "object", "$this", "static"].contains(&n.as_str())
                        || special_return_type(n).is_none());
            }
        }

        let mut php_types: Vec<String> = Vec::new();
        let mut exclusive = false;
        let mut doc_types: Vec<String> = Vec::new();

        for (n, t) in &types_map {
            let mut n = n.clone();
            if let Some((defining_class, constant_name)) = n.split_once("::") {
                let defining_class = match defining_class {
                    "self" | "static" | "parent" => class.to_owned(),
                    other => other.to_owned(),
                };
                // don't autoload here: the class that holds the constant might extend a class that is still being loaded
                if !engine::class_exists(&defining_class, ClassKind::Class)
                    && !engine::class_exists(&defining_class, ClassKind::Interface)
                {
                    return;
                }
                let Some((_, constant)) = engine::get_constant(&defining_class, constant_name)
                else {
                    return;
                };
                n = match &constant.r#type {
                    Some(constant_type) if constant_type.contains(['|', '&']) => return,
                    Some(constant_type) => constant_type.trim_start_matches('?').to_owned(),
                    None => gettype(&constant.value).to_owned(),
                };
            }

            if n == "null" {
                nullable = true;
                continue;
            }

            for t in t {
                if !doc_types.contains(t) {
                    doc_types.push(t.clone());
                }
            }

            if n == "mixed" || n == "void" {
                nullable = false;
                php_types = vec![n];
                exclusive = true;
                continue;
            }

            if n == "resource" {
                // there is no native type for "resource"
                return;
            }

            if !is_class_name(&n) {
                // exclude any invalid PHP class name (e.g. `Cookie::SAMESITE_*`)
                continue;
            }

            if !exclusive && !php_types.contains(&n) {
                php_types.push(n);
            }
        }

        if php_types.is_empty() {
            return;
        }

        let patch_types = self.patch_types().clone();
        if php_types.len() > 1 {
            if iterable && version_lt(&patch_types.php, "8.0") {
                php_types = vec!["iterable".to_owned()];
                doc_types = vec!["iterable".to_owned()];
            } else if object && patch_types.force.as_deref() == Some("object") {
                php_types = vec!["object".to_owned()];
                doc_types = vec!["object".to_owned()];
            } else if version_lt(&patch_types.php, "8.0") {
                // ignore multi-types return declarations
                return;
            }
        }

        let glue = glue.to_string();
        let php_type = if nullable {
            if php_types.len() > 1 {
                format!("{}|null", php_types.join(&glue))
            } else {
                format!("?{}", php_types.join(&glue))
            }
        } else {
            php_types.join(&glue)
        };
        let doc_type = if nullable {
            format!("{}|null", doc_types.join(&glue))
        } else {
            doc_types.join(&glue)
        };

        set(Some(ReturnType {
            php: php_type,
            doc: doc_type,
            class: class.to_owned(),
            file: filename.to_owned(),
        }));
    }

    /// `self::$namespaceRemappings` (read through reflection upstream).
    #[doc(hidden)]
    pub fn namespace_remappings() -> Option<Vec<(String, String)>> {
        st(|s| s.namespace_remappings.clone())
    }

    /// `self::$vendorPrefixCache` (read through reflection upstream).
    #[doc(hidden)]
    pub fn vendor_prefix_cache() -> Vec<(String, Vendor)> {
        st(|s| {
            s.vendor_prefix_cache
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
    }

    /// Sets `self::$vendorPrefixCache` (written through reflection
    /// upstream).
    #[doc(hidden)]
    pub fn set_vendor_prefix_cache(cache: Vec<(String, Vendor)>) {
        st(|s| s.vendor_prefix_cache = cache.into_iter().collect());
    }
}

impl ClassFinder for DebugClassLoader {
    fn load_class(&self, class: &str) -> Result<(), Thrown> {
        Self::load_class(self, class)
    }

    fn find_file(&self, class: &str) -> Result<Option<String>, Thrown> {
        Self::find_file(self, class)
    }
}

/// The attributes of the constants and the properties (`$name`) of the
/// traits that a class uses.
fn attributes_of_traits(class: &str, found: &mut Vec<(String, String)>) {
    for name in engine::class_uses(class) {
        for (_, constant) in engine::get_constants(&name) {
            for attribute in constant.attributes {
                found.push((constant.name.clone(), attribute));
            }
        }
        for (_, property) in engine::get_properties(&name) {
            for attribute in property.attributes {
                found.push((format!("${}", property.name), attribute));
            }
        }
        attributes_of_traits(&name, found);
    }
}

/// `self::$x[$class] = self::$x[$class] ? self::$x[$use] + self::$x[$class]
/// : self::$x[$use]` when `self::$x[$use]` is set.
fn inherit<V: Clone>(map: &mut HashMap<String, Map<V>>, class: &str, r#use: &str) {
    let Some(inherited) = map.get(r#use).cloned() else {
        return;
    };
    let own = map.get(class).cloned().unwrap_or_default();
    let merged = if own.is_empty() {
        inherited
    } else {
        map_union(&inherited, &own)
    };
    map.insert(class.to_owned(), merged);
}

/// `' '.$description.(preg_match('/[.!]$/', ...) ? '' : '.')`, or `.`.
fn annotation_description(description: &str, ends: &[char]) -> String {
    if description.is_empty() {
        ".".to_owned()
    } else if description.ends_with(ends) {
        format!(" {description}")
    } else {
        format!(" {description}.")
    }
}

/// `class_exists($class, false) ? 'class' : (interface_exists($class,
/// false) ? 'interface' : 'trait')`.
fn kind_name(class: &str) -> &'static str {
    if engine::class_exists(class, ClassKind::Class) {
        "class"
    } else if engine::class_exists(class, ClassKind::Interface) {
        "interface"
    } else {
        "trait"
    }
}

/// `substr($a, 0, strrpos($b, '\\'))`.
fn substr_to_last<'a>(a: &'a str, b: &str) -> &'a str {
    let length = b.rfind('\\').unwrap_or(0);
    a.get(..length.min(a.len())).unwrap_or(a)
}

/// `normalizeType($type, $class, $parent, $returnType)`.
fn normalize_type(
    r#type: &str,
    class: &str,
    parent: Option<&str>,
    return_type: Option<&str>,
) -> String {
    if let Some(special) = special_return_type(&r#type.to_lowercase()) {
        return match special {
            "parent" => parent.map_or_else(|| "parent".to_owned(), |p| format!("\\{p}")),
            "self" => format!("\\{class}"),
            other => other.to_owned(),
        };
    }

    // We could resolve "use" statements to return the FQDN
    // but this would be too expensive for a runtime checker

    if !r#type.ends_with("[]") {
        return r#type.to_owned();
    }

    if let Some(name) = return_type
        && name != "mixed"
    {
        return if special_return_type(name).is_some() {
            name.to_owned()
        } else {
            format!("\\{name}")
        };
    }

    "array".to_owned()
}

/// `preg_match('/^(?:\\\\?[a-zA-Z_\x80-\xff][a-zA-Z0-9_\x80-\xff]*)+$/', $n)`:
/// name characters, each backslash followed by a name's first character.
fn is_class_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let starts = |b: u8| b.is_ascii_alphabetic() || b == b'_' || b >= 0x80;
    match bytes.first() {
        Some(&b) if b == b'\\' || starts(b) => {}
        _ => return false,
    }
    bytes.iter().enumerate().all(|(i, &b)| {
        if b == b'\\' {
            bytes.get(i + 1).is_some_and(|&next| starts(next))
        } else {
            starts(b) || b.is_ascii_digit()
        }
    })
}

/// `gettype($value)`.
const fn gettype(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(_) => "resource",
    }
}

/// `$a < $b` for version strings PHP compares numerically.
fn version_lt(a: &str, b: &str) -> bool {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) => a < b,
        _ => a < b,
    }
}

/// A string's truth value in PHP.
fn truthy(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

/// `parse_str()` for `name=value&name=value`.
fn parse_str(query: &str) -> Map<String> {
    let mut map = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        map_set(&mut map, &url_decode(name), url_decode(value));
    }
    map
}

fn url_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match u8::from_str_radix(&text[i + 1..i + 3], 16) {
                Ok(byte) => {
                    out.push(byte);
                    i += 2;
                }
                Err(_) => out.push(b'%'),
            },
            byte => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `preg_match('/^namespace ([^;\\\\\s]++)[;\\\\]/m', $source, $m) ? $m[1] : ''`.
fn declared_namespace(source: &str) -> Option<String> {
    source.lines().find_map(|line| {
        let rest = line.strip_prefix("namespace ")?;
        let end = rest.find(|c: char| c == ';' || c == '\\' || c.is_whitespace())?;
        let name = &rest[..end];
        (!name.is_empty() && matches!(rest[end..].chars().next(), Some(';' | '\\')))
            .then(|| name.to_owned())
    })
}

/// The constructor's `self::$caseCheck`: 0 on a case-sensitive file
/// system, 1 where `realpath()` normalizes the case, 2 on macOS where it
/// does not.
fn case_check() -> u8 {
    let Ok(cwd) = std::env::current_dir().and_then(std::fs::canonicalize) else {
        return 0;
    };
    let (Some(dir), Some(file)) = (cwd.parent(), cwd.file_name()) else {
        return 0;
    };
    let file = file.to_string_lossy();
    let upper = file.to_uppercase();
    let test = if upper == file {
        file.to_lowercase()
    } else {
        upper
    };
    let Ok(real) = std::fs::canonicalize(dir.join(&test)) else {
        return 0;
    };
    if real.to_string_lossy().ends_with(file.as_ref()) {
        1
    } else if cfg!(target_os = "macos") {
        2
    } else {
        0
    }
}

/// An `@method` annotation: `[$static, $returnType, $signature,
/// $description]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MethodTag {
    is_static: bool,
    return_type: String,
    signature: String,
    description: Option<String>,
}

/// What `parsePhpDoc()` gives: the tags, and the `@method`, `@param`,
/// template, `@var` and `@return` ones read further.
#[derive(Debug, Default)]
struct PhpDoc {
    tags: Map<Vec<String>>,
    methods: Option<Map<MethodTag>>,
    params: Option<Map<String>>,
    template: Option<Vec<String>>,
    template_covariant: Option<Vec<String>>,
    /// `$doc['return']` when it is set: its first word. The key stays
    /// in `tags` (without values) while it is there, set or `null`.
    r#return: Option<String>,
}

impl PhpDoc {
    /// `!$doc`.
    fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.methods.is_none()
            && self.params.is_none()
            && self.template.is_none()
            && self.template_covariant.is_none()
    }

    /// `unset($doc['return'])`.
    fn unset_return(&mut self) {
        self.r#return = None;
        self.tags.retain(|(k, _)| k != "return");
    }

    /// `isset($doc[$tag])`.
    fn has(&self, tag: &str) -> bool {
        map_get(&self.tags, tag).is_some()
    }

    /// `$doc[$tag][0] ?? null`.
    fn first(&self, tag: &str) -> Option<&str> {
        map_get(&self.tags, tag)
            .and_then(|v| v.first())
            .map(String::as_str)
    }

    /// `[...$doc['template'] ?? [], ...$doc['template-covariant'] ?? []]`.
    fn templates(&self) -> Vec<String> {
        self.template
            .iter()
            .flatten()
            .chain(self.template_covariant.iter().flatten())
            .cloned()
            .collect()
    }
}

/// `trim()`'s characters.
const PHP_WHITESPACE: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

/// `parsePhpDoc($reflector)`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in one piece to follow it"
)]
fn parse_php_doc(doc: Option<&str>) -> PhpDoc {
    let mut result = PhpDoc::default();
    let Some(doc) = doc.filter(|d| !d.is_empty()) else {
        return result;
    };

    let mut tag_name = String::new();
    let mut tag_content = String::new();
    let mut tags: Map<Vec<String>> = Vec::new();
    let push = |tags: &mut Map<Vec<String>>, name: &str, content: String| match tags
        .iter_mut()
        .find(|(k, _)| k == name)
    {
        Some((_, values)) => values.push(content),
        None => tags.push((name.to_owned(), vec![content])),
    };

    let inner = doc.get(3..doc.len().saturating_sub(2)).unwrap_or_default();
    for line in inner.split('\n') {
        let line = line.trim_start_matches(PHP_WHITESPACE);
        let line = line.trim_start_matches('*');
        let line = line.trim_matches(PHP_WHITESPACE);
        if line.is_empty() {
            if !tag_name.is_empty() {
                push(&mut tags, &tag_name, std::mem::take(&mut tag_content));
            }
            tag_name.clear();
            tag_content.clear();
            continue;
        }

        if let Some(tag) = line.strip_prefix('@') {
            if !tag_name.is_empty() {
                push(&mut tags, &tag_name, std::mem::take(&mut tag_content));
            }
            let name_len = tag
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
                .count();
            let after = line[1 + name_len..].chars().next();
            if name_len > 0 && after.is_none_or(char::is_whitespace) {
                tag[..name_len].clone_into(&mut tag_name);
                let rest = line
                    .get(1 + name_len + after.map_or(0, char::len_utf8)..)
                    .unwrap_or_default();
                tag_content = rest.trim_start_matches(PHP_WHITESPACE).replace('\t', " ");
            } else {
                tag_name.clear();
            }
        } else if !tag_name.is_empty() {
            tag_content.push(' ');
            tag_content.push_str(&line.replace('\t', " "));
        }
    }

    if !tag_name.is_empty() {
        push(&mut tags, &tag_name, tag_content);
    }

    let mut take = |name: &str| -> Option<Vec<String>> {
        let index = tags.iter().position(|(k, _)| k == name)?;
        Some(tags.remove(index).1)
    };

    if let Some(methods) = take("method") {
        let mut parsed: Map<MethodTag> = Vec::new();
        for method in methods {
            if let Some((name, tag)) = parse_method_tag(&method) {
                map_set(&mut parsed, &name, tag);
            }
        }
        result.methods = Some(parsed);
    }

    if let Some(params) = take("param") {
        let mut parsed: Map<String> = Vec::new();
        for param in params {
            let param = if param.contains(['<', '{', '(']) {
                remove_balanced(&param)
            } else {
                param
            };
            let Some(i) = param.find('$') else {
                continue;
            };
            let r#type = if i == 0 {
                String::new()
            } else {
                param[..i].trim_end_matches([' ', '&']).to_owned()
            };
            let end = param[i..].find(' ').map_or(param.len(), |p| i + p);
            let name = param[i + 1..end.max(i + 1)].to_owned();
            map_set(&mut parsed, &name, r#type);
        }
        result.params = Some(parsed);
    }

    let phpstan_template = take("phpstan-template");
    let psalm_template = take("psalm-template");
    let phpstan_covariant = take("phpstan-template-covariant");
    let psalm_covariant = take("psalm-template-covariant");
    let first_word = |v: &String| v.split(' ').next().unwrap_or_default().to_owned();
    for (own, phpstan, psalm, slot) in [
        (take("template"), phpstan_template, psalm_template, 0),
        (
            take("template-covariant"),
            phpstan_covariant,
            psalm_covariant,
            1,
        ),
    ] {
        let all: Vec<String> = own
            .iter()
            .flatten()
            .chain(phpstan.iter().flatten())
            .chain(psalm.iter().flatten())
            .map(first_word)
            .collect();
        if !all.is_empty() {
            if slot == 0 {
                result.template = Some(all);
            } else {
                result.template_covariant = Some(all);
            }
        }
    }

    // `@var` is read the same way upstream, and not used: its raw values stay.
    if let Some(values) = take("return") {
        if let Some(v) = values.into_iter().next() {
            let v = if v.contains(['<', '{', '(']) {
                remove_balanced(&v)
            } else {
                v
            };
            let word = v.split(' ').next().unwrap_or_default();
            result.r#return = (!word.is_empty() && word != "0").then(|| word.to_owned());
        }
        tags.push(("return".to_owned(), Vec::new()));
    }

    result.tags = tags;
    result
}

/// A part `preg_split()` gives with `PREG_SPLIT_DELIM_CAPTURE` on
/// upstream's `@method` pattern: whitespace, a balanced `(...)` with an
/// optional `: type`, `<...>` or `{...}`.
fn split_method_tag(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut i = 0;
    while i < text.len() {
        if let Some(end) = delimiter_at(text, i, true) {
            parts.push(std::mem::take(&mut current));
            parts.push(text[i..end].to_owned());
            i = end;
        } else {
            let c = text[i..].chars().next().unwrap_or_default();
            current.push(c);
            i += c.len_utf8().max(1);
        }
    }
    parts.push(current);
    parts
}

/// Upstream's `preg_replace()` of balanced groups in `@param`, `@var`
/// and `@return` contents.
fn remove_balanced(text: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < text.len() {
        if let Some(end) = delimiter_at(text, i, false) {
            i = end;
        } else {
            let c = text[i..].chars().next().unwrap_or_default();
            out.push(c);
            i += c.len_utf8().max(1);
        }
    }
    out
}

/// The end of the delimiter that starts at `i`, if one does.
fn delimiter_at(text: &str, i: usize, whitespace: bool) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes[i] {
        b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\x0C' if whitespace => {
            let mut end = i;
            while end < bytes.len()
                && matches!(bytes[end], b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\x0C')
            {
                end += 1;
            }
            Some(end)
        }
        b'(' => {
            let mut end = balanced(bytes, i, b'(', b')')?;
            // (?: *: *[^ ]++)?
            let mut j = end;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && bytes[j] == b' ' {
                    j += 1;
                }
                let start = j;
                while j < bytes.len() && bytes[j] != b' ' {
                    j += 1;
                }
                if j > start {
                    end = j;
                }
            }
            Some(end)
        }
        b'<' => balanced(bytes, i, b'<', b'>'),
        b'{' => balanced(bytes, i, b'{', b'}'),
        _ => None,
    }
}

/// The end of the balanced group that opens at `i`.
fn balanced(bytes: &[u8], i: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, &byte) in bytes[i..].iter().enumerate() {
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Some(i + offset + 1);
            }
        }
    }
    None
}

/// One `@method` tag: its name and what it says.
fn parse_method_tag(method: &str) -> Option<(String, MethodTag)> {
    let parts = split_method_tag(method);
    let mut return_type = String::new();
    let mut is_static = parts.first().is_some_and(|p| p == "static");

    let mut i = if is_static { 2 } else { 0 };
    while let Some(p) = parts.get(i) {
        if p.is_empty()
            || p == "callable"
            || return_type.ends_with(['|', '&'])
            || p.starts_with(['|', '&'])
        {
            let before = if i == 0 {
                ""
            } else {
                parts[i - 1].trim_matches(PHP_WHITESPACE)
            };
            return_type.push_str(before);
            return_type.push_str(p);
            i += 2;
            continue;
        }

        let next = parts.get(i + 1);
        let signature = match next {
            None => Some("()".to_owned()),
            Some(next) if next.starts_with('(') => Some(next.clone()),
            Some(_) => None,
        };

        if signature.is_none() && return_type.is_empty() {
            return_type.clone_from(p);
            i += 2;
            continue;
        }

        if is_static && i == 2 {
            is_static = false;
            "static".clone_into(&mut return_type);
        }

        let description = parts.get(2 + i..).unwrap_or_default().concat();
        let description = description.trim_matches(PHP_WHITESPACE);
        let description = if description.is_empty() || description == "." {
            None
        } else if description.ends_with(['.', '!']) {
            Some(description.to_owned())
        } else {
            Some(format!("{description}."))
        };

        return Some((
            p.clone(),
            MethodTag {
                is_static,
                return_type,
                signature: signature.unwrap_or_else(|| "()".to_owned()),
                description,
            },
        ));
    }
    None
}

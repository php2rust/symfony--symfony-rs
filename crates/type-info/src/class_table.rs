//! The classes, interfaces, enums and functions a PHP program declares,
//! as PHP knows them at run time: what `class_exists()`, `is_a()`,
//! `is_subclass_of()`, `get_parent_class()`, `ReflectionEnum` and
//! `is_callable()` on a function name answer.
//!
//! PHP loads classes as code asks for them; a Rust program declares
//! them here once, before it resolves types (a converter generates the
//! declarations). PHP's own classes and interfaces that the component
//! meets are known from the start.
//!
//! Upstream: none

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo};
use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::TypeIdentifier;

/// What a declared name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    Trait,
    /// An enum; `backing` is `int` or `string` for a backed enum.
    Enum {
        backing: Option<TypeIdentifier>,
    },
}

/// A declared class, interface, trait or enum.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassEntry {
    pub info: ClassInfo,
    pub kind: ClassKind,
    pub source: ClassSource,
}

/// What PHP reads from a class's source file and doc comments, which
/// [`ClassInfo`] does not hold. A converter fills it at build time
/// (the use statements with
/// [`crate::type_context_factory::collect_uses`] on the file).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClassSource {
    /// `getFileName()`: `None` for a class PHP defines.
    pub file_name: Option<String>,
    /// The file's use statements, alias to class name, in file order.
    pub uses: Vec<(String, String)>,
    /// `getTraits()`: the traits the class uses itself.
    pub traits: Vec<String>,
    /// The doc comments in front of the class's `use` statements for
    /// traits, which can hold `@use` tags.
    pub trait_use_doc_comments: Vec<String>,
    /// The methods that are written in a trait, with that trait (the inner
    /// one when a trait uses another): a class that uses a trait is the
    /// declaring class of its methods, so PHP finds the trait by the lines.
    pub method_traits: Vec<(String, String)>,
    /// The names of the abstract methods.
    pub abstract_methods: Vec<String>,
    /// `getDocComment()` of the class.
    pub doc_comment: Option<String>,
    /// `getDocComment()` of methods, by name.
    pub method_doc_comments: Vec<(String, String)>,
    /// `getDocComment()` of properties, by name.
    pub property_doc_comments: Vec<(String, String)>,
    /// `isPromoted()`: the constructor-promoted properties.
    pub promoted_properties: Vec<String>,
    /// `getTentativeReturnType()` of PHP's own methods, by name.
    pub tentative_return_types: Vec<(String, php2rs_compatibility_tools::value::reflection::Type)>,
    /// `isAbstract()` of a class (not of an interface or a trait).
    pub is_abstract: bool,
    /// The `set` hooks of properties that declare their parameter
    /// (`getHook(PropertyHookType::Set)`), by property name: the method
    /// is named `$name::set` and takes the one parameter.
    pub set_hooks: Vec<(
        String,
        php2rs_compatibility_tools::value::reflection::MethodInfo,
    )>,
    /// `getReflectionConstants()`: name and value of each constant,
    /// inherited ones included, in PHP's order.
    pub constants: Vec<(String, php2rs_compatibility_tools::value::Value)>,
    /// `getAttributes()` of properties, by property name, in source order.
    pub property_attributes: Vec<(String, AttributeSource)>,
}

/// A `ReflectionAttribute`: `getName()` and `getArguments()`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AttributeSource {
    /// The class name of the attribute.
    pub name: String,
    /// The arguments: positional ones with their index, named ones with
    /// their name.
    pub arguments: php2rs_compatibility_tools::value::PhpArray,
}

impl ClassSource {
    /// The doc comment of method `name` (matched without case).
    pub fn method_doc_comment(&self, name: &str) -> Option<&str> {
        self.method_doc_comments
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(name))
            .map(|(_, d)| d.as_str())
    }

    /// The trait where method `name` is written (matched without case).
    pub fn method_trait(&self, name: &str) -> Option<&str> {
        self.method_traits
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(name))
            .map(|(_, t)| t.as_str())
    }

    /// The doc comment of property `name`.
    pub fn property_doc_comment(&self, name: &str) -> Option<&str> {
        self.property_doc_comments
            .iter()
            .find(|(p, _)| p == name)
            .map(|(_, d)| d.as_str())
    }

    /// The first attribute of class `attribute` on property `name`
    /// (`getAttributes($attribute)[0] ?? null`).
    pub fn property_attribute(&self, name: &str, attribute: &str) -> Option<&AttributeSource> {
        self.property_attributes
            .iter()
            .find(|(p, a)| p == name && a.name.eq_ignore_ascii_case(attribute))
            .map(|(_, a)| a)
    }

    /// The tentative return type of method `name`.
    pub fn tentative_return_type(
        &self,
        name: &str,
    ) -> Option<&php2rs_compatibility_tools::value::reflection::Type> {
        self.tentative_return_types
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(name))
            .map(|(_, t)| t)
    }

    /// The `set` hook of property `name`, when it declares one.
    pub fn set_hook(
        &self,
        name: &str,
    ) -> Option<&php2rs_compatibility_tools::value::reflection::MethodInfo> {
        self.set_hooks
            .iter()
            .find(|(p, _)| p == name)
            .map(|(_, m)| m)
    }
}

#[derive(Default)]
struct Table {
    /// By lowercase name: PHP matches class names without case.
    classes: HashMap<String, Arc<ClassEntry>>,
    /// Lowercase function names.
    functions: HashSet<String>,
}

/// PHP's own interfaces and classes the component meets, with their
/// parents and interfaces (PHP manual, "Predefined Interfaces and
/// Classes" and the SPL and date chapters).
const INTERNAL: &[(&str, ClassKind, &[&str], &[&str])] = &[
    ("Traversable", ClassKind::Interface, &[], &[]),
    ("Iterator", ClassKind::Interface, &[], &["Traversable"]),
    (
        "IteratorAggregate",
        ClassKind::Interface,
        &[],
        &["Traversable"],
    ),
    (
        "SeekableIterator",
        ClassKind::Interface,
        &[],
        &["Iterator", "Traversable"],
    ),
    ("ArrayAccess", ClassKind::Interface, &[], &[]),
    ("Countable", ClassKind::Interface, &[], &[]),
    ("Stringable", ClassKind::Interface, &[], &[]),
    ("Serializable", ClassKind::Interface, &[], &[]),
    ("JsonSerializable", ClassKind::Interface, &[], &[]),
    ("UnitEnum", ClassKind::Interface, &[], &[]),
    ("BackedEnum", ClassKind::Interface, &[], &["UnitEnum"]),
    ("Throwable", ClassKind::Interface, &[], &["Stringable"]),
    ("DateTimeInterface", ClassKind::Interface, &[], &[]),
    ("stdClass", ClassKind::Class, &[], &[]),
    ("Closure", ClassKind::Class, &[], &[]),
    (
        "Generator",
        ClassKind::Class,
        &[],
        &["Iterator", "Traversable"],
    ),
    (
        "ArrayObject",
        ClassKind::Class,
        &[],
        &[
            "IteratorAggregate",
            "Traversable",
            "ArrayAccess",
            "Serializable",
            "Countable",
        ],
    ),
    (
        "ArrayIterator",
        ClassKind::Class,
        &[],
        &[
            "SeekableIterator",
            "Iterator",
            "Traversable",
            "ArrayAccess",
            "Serializable",
            "Countable",
        ],
    ),
    ("DateTime", ClassKind::Class, &[], &["DateTimeInterface"]),
    (
        "DateTimeImmutable",
        ClassKind::Class,
        &[],
        &["DateTimeInterface"],
    ),
    ("DateInterval", ClassKind::Class, &[], &[]),
    ("DateTimeZone", ClassKind::Class, &[], &[]),
    ("GMP", ClassKind::Class, &[], &[]),
    ("BcMath\\Number", ClassKind::Class, &[], &["Stringable"]),
    ("SplFileInfo", ClassKind::Class, &[], &["Stringable"]),
    (
        "SplFileObject",
        ClassKind::Class,
        &["SplFileInfo"],
        &[
            "RecursiveIterator",
            "Traversable",
            "Iterator",
            "SeekableIterator",
            "Stringable",
        ],
    ),
    (
        "SplTempFileObject",
        ClassKind::Class,
        &["SplFileObject", "SplFileInfo"],
        &[
            "RecursiveIterator",
            "Traversable",
            "Iterator",
            "SeekableIterator",
            "Stringable",
        ],
    ),
    (
        "Exception",
        ClassKind::Class,
        &[],
        &["Throwable", "Stringable"],
    ),
    ("Error", ClassKind::Class, &[], &["Throwable", "Stringable"]),
];

/// PHP functions known from the start, for `is_callable('name')`.
const INTERNAL_FUNCTIONS: &[&str] = &[
    "strtoupper",
    "strtolower",
    "ucfirst",
    "lcfirst",
    "trim",
    "substr",
    "strlen",
    "sprintf",
    "implode",
    "explode",
    "count",
    "array_map",
    "array_filter",
    "is_string",
    "is_int",
    "is_array",
    "intval",
    "strval",
];
fn internal_table() -> Table {
    let mut table = Table::default();
    for (name, kind, parents, interfaces) in INTERNAL {
        let mut info = ClassInfo::new(name).internal();
        info.parents = parents.iter().map(|p| (*p).to_owned()).collect();
        info.interfaces = interfaces.iter().map(|i| (*i).to_owned()).collect();
        table.classes.insert(
            name.to_ascii_lowercase(),
            Arc::new(ClassEntry {
                info,
                kind: *kind,
                source: ClassSource::default(),
            }),
        );
    }
    table.functions = INTERNAL_FUNCTIONS.iter().map(|f| (*f).to_owned()).collect();
    table
}

static TABLE: LazyLock<RwLock<Table>> = LazyLock::new(|| RwLock::new(internal_table()));

fn key(name: &str) -> String {
    name.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares a class, interface, trait or enum (a later declaration of the
/// same name replaces it).
pub fn declare(info: ClassInfo, kind: ClassKind) {
    declare_with_source(info, kind, ClassSource::default());
}

/// Declares a class, interface, trait or enum with what its source file
/// says.
pub fn declare_with_source(info: ClassInfo, kind: ClassKind, source: ClassSource) {
    let name = key(&info.name);
    TABLE
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .classes
        .insert(name, Arc::new(ClassEntry { info, kind, source }));
}

/// `class_alias($original, $alias)`: `alias` names the declaration of
/// `original` too. Gives false, as PHP warns, when `original` is not
/// declared or `alias` is.
pub fn class_alias(original: &str, alias: &str) -> bool {
    let mut table = TABLE.write().unwrap_or_else(PoisonError::into_inner);
    let Some(entry) = table.classes.get(&key(original)).cloned() else {
        return false;
    };
    if table.classes.contains_key(&key(alias)) {
        return false;
    }
    table.classes.insert(key(alias), entry);
    true
}

/// Declares a class.
pub fn declare_class(info: ClassInfo) {
    declare(info, ClassKind::Class);
}

/// Declares an interface; `parents` are the interfaces it extends.
pub fn declare_interface(name: &str, parents: &[&str]) {
    let mut info = ClassInfo::new(name);
    info.interfaces = parents.iter().map(|p| (*p).to_owned()).collect();
    declare(info, ClassKind::Interface);
}

/// Declares an enum (`backing`: `int` or `string` for a backed enum) and
/// the interfaces it implements.
pub fn declare_enum(name: &str, backing: Option<TypeIdentifier>, interfaces: &[&str]) {
    let mut info = ClassInfo::new(name);
    info.interfaces = interfaces.iter().map(|i| (*i).to_owned()).collect();
    info.interfaces.push("UnitEnum".to_owned());
    if backing.is_some() {
        info.interfaces.push("BackedEnum".to_owned());
    }
    declare(info, ClassKind::Enum { backing });
}

/// Declares a function, for `is_callable('name')`.
pub fn declare_function(name: &str) {
    TABLE
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .functions
        .insert(key(name));
}

/// The declaration of `name`, if any.
pub fn get(name: &str) -> Option<Arc<ClassEntry>> {
    TABLE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .classes
        .get(&key(name))
        .cloned()
}

/// `class_exists($name)`: a class or an enum (PHP counts enums as
/// classes), not an interface or a trait.
pub fn class_exists(name: &str) -> bool {
    get(name).is_some_and(|e| matches!(e.kind, ClassKind::Class | ClassKind::Enum { .. }))
}

/// `interface_exists($name)`.
pub fn interface_exists(name: &str) -> bool {
    get(name).is_some_and(|e| e.kind == ClassKind::Interface)
}

/// `function_exists($name)`.
pub fn function_exists(name: &str) -> bool {
    TABLE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .functions
        .contains(&key(name))
}

/// `is_a($class, $parent, allow_string: true)`: false when `class` is
/// not declared. The parents and interfaces of a declared parent or
/// interface count too.
pub fn is_a(class: &str, parent: &str) -> bool {
    get(class).is_some_and(|e| entry_is_a(&e, parent, 0))
}

fn entry_is_a(entry: &ClassEntry, parent: &str, depth: usize) -> bool {
    if entry.info.is_a(parent) {
        return true;
    }
    // A cycle is a broken declaration; stop as PHP never gets there.
    depth < 64
        && entry
            .info
            .parents
            .iter()
            .chain(&entry.info.interfaces)
            .filter_map(|name| get(name))
            .any(|e| entry_is_a(&e, parent, depth + 1))
}

/// `is_subclass_of($class, $parent)`: a parent or an interface, not the
/// class itself.
pub fn is_subclass_of(class: &str, parent: &str) -> bool {
    get(class).is_some_and(|e| {
        !e.info
            .name
            .eq_ignore_ascii_case(parent.trim_start_matches('\\'))
            && entry_is_a(&e, parent, 0)
    })
}

/// Whether `name` is declared (`class_exists()`, `interface_exists()`,
/// `trait_exists()` or `enum_exists()`: `new \ReflectionClass($name)`
/// works).
pub fn exists(name: &str) -> bool {
    get(name).is_some()
}

/// `get_parent_class($class)`.
pub fn get_parent_class(class: &str) -> Option<String> {
    get(class).and_then(|e| e.info.parent().map(str::to_owned))
}

/// `new \ReflectionMethod($class, $name)`: the method that the class
/// declares or inherits. A private method of a parent is found too, which
/// [`ClassInfo::get_method`] of the child does not have.
pub fn method(class: &str, name: &str) -> Option<MethodInfo> {
    let mut entry = get(class)?;
    // More steps than any real class has parents: a cycle ends.
    for _ in 0..256 {
        if let Some(method) = entry.info.get_method(name) {
            return Some(method.clone());
        }
        entry = get(entry.info.parent()?)?;
    }
    None
}

/// `class_implements($class)`: all the interfaces of the class or the
/// interface, those of its parents and of other interfaces too.
pub fn class_implements(class: &str) -> Vec<String> {
    let mut interfaces = Vec::new();
    if let Some(entry) = get(class) {
        add_interfaces(&entry, &mut interfaces);
    }
    interfaces
}

fn add_interfaces(entry: &ClassEntry, interfaces: &mut Vec<String>) {
    for name in &entry.info.interfaces {
        if interfaces.iter().any(|i| i.eq_ignore_ascii_case(name)) {
            continue;
        }
        interfaces.push(name.clone());
        if let Some(interface) = get(name) {
            add_interfaces(&interface, interfaces);
        }
    }
    if let Some(parent) = entry.info.parent().and_then(get) {
        add_interfaces(&parent, interfaces);
    }
}

/// The interfaces that the class or the interface names itself: without
/// those that come from its parent class or from another interface.
pub(crate) fn own_interfaces(class: &str) -> Vec<String> {
    let mut interfaces = class_implements(class);
    let mut inherited = get_parent_class(class).map_or_else(Vec::new, |p| class_implements(&p));
    for interface in &interfaces {
        inherited.extend(class_implements(interface));
    }
    interfaces.retain(|i| !inherited.iter().any(|n| n.eq_ignore_ascii_case(i)));
    interfaces
}

/// `(new \ReflectionEnum($class))->getBackingType()`, for a backed enum.
pub fn enum_backing_type(class: &str) -> Option<TypeIdentifier> {
    match get(class)?.kind {
        ClassKind::Enum { backing } => backing,
        _ => None,
    }
}

thread_local! {
    /// The values assigned to static properties, by declaring class and
    /// property name. A thread is one PHP program run: each test thread
    /// has its own statics, as each PHP process has.
    static STATIC_VALUES: std::cell::RefCell<HashMap<(String, String), Value>> =
        std::cell::RefCell::new(HashMap::new());
}

/// `$class::$name = $value` for a static property that `class` declares.
pub fn set_static_property(class: &str, name: &str, value: Value) {
    STATIC_VALUES.with(|values| {
        values
            .borrow_mut()
            .insert((key(class), name.to_owned()), value);
    });
}

/// The value assigned to the static property `name` of `class` (its
/// declaring class), if one was; its default otherwise lives in the
/// declaration.
pub fn static_property(class: &str, name: &str) -> Option<Value> {
    STATIC_VALUES.with(|values| values.borrow().get(&(key(class), name.to_owned())).cloned())
}

/// The Rust code of a static PHP method.
pub type StaticCode = Arc<dyn Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync>;

static STATIC_METHODS: LazyLock<RwLock<HashMap<(String, String), StaticCode>>> =
    LazyLock::new(RwLock::default);

/// Gives the code of `$class::$method()`, for a program that has the method
/// only by its name, such as a Twig function with the callable
/// `[Names::class, 'upper']`.
pub fn declare_static_method(
    class: &str,
    method: &str,
    code: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
) {
    let name = (key(class), method.to_ascii_lowercase());
    STATIC_METHODS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name, Arc::new(code));
}

/// The code of `$class::$method()`, which a parent can have; `None` when no
/// code was given for it.
pub fn static_method(class: &str, method: &str) -> Option<StaticCode> {
    let methods = STATIC_METHODS
        .read()
        .unwrap_or_else(PoisonError::into_inner);
    let name = method.to_ascii_lowercase();
    let mut class = Some(class.to_owned());
    while let Some(current) = class {
        if let Some(code) = methods.get(&(key(&current), name.clone())) {
            return Some(Arc::clone(code));
        }
        class = get_parent_class(&current);
    }
    None
}

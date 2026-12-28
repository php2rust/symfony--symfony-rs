//! Where a class is declared: the file and start line that PHP's
//! `ReflectionClass::getFileName()` and `getStartLine()` give for a
//! user class. Rust classes have no PHP file, so an application or a test
//! registers the location it wants shown (the casters' `file` and `line`
//! attributes); an unregistered class has none, as an internal class.
//!
//! The same holds for functions and methods: `ArgsStub` and the source
//! excerpts of `ExceptionCaster` name the parameters and show the
//! signature of a function that was registered with [`register_function`]
//! (`new ReflectionMethod()`/`new ReflectionFunction()`); for any other
//! function they act as PHP does on a `ReflectionException`.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::MethodInfo;

/// A class's declaring file and start line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassLocation {
    pub file: Vec<u8>,
    pub line: i64,
}

static LOCATIONS: RwLock<Option<HashMap<String, ClassLocation>>> = RwLock::new(None);

/// Records that `class` is declared at `file`:`line`.
pub fn register_class(class: &str, file: &[u8], line: i64) {
    LOCATIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(
            class.trim_start_matches('\\').to_ascii_lowercase(),
            ClassLocation {
                file: file.to_vec(),
                line,
            },
        );
}

/// Where `class` is declared, when it was registered.
pub fn class_location(class: &str) -> Option<ClassLocation> {
    LOCATIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(&class.trim_start_matches('\\').to_ascii_lowercase())
        .cloned()
}

/// A function or method as `ReflectionFunctionAbstract` gives it: its
/// parameters and return type, the parameters taken by reference (which
/// `ParameterInfo` does not hold), and where it is declared.
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionInfo {
    pub info: MethodInfo,
    /// The names of the parameters declared `&$name`.
    pub by_reference: Vec<String>,
    /// `getFileName()` and `getStartLine()`; `None` for an internal
    /// function.
    pub location: Option<ClassLocation>,
}

impl FunctionInfo {
    /// A function without by-reference parameters or location.
    pub const fn new(info: MethodInfo) -> Self {
        Self {
            info,
            by_reference: Vec::new(),
            location: None,
        }
    }

    /// The parameter `name` as taken by reference.
    #[must_use]
    pub fn by_reference(mut self, name: &str) -> Self {
        self.by_reference.push(name.to_owned());
        self
    }

    /// The function as declared at `file`:`line`.
    #[must_use]
    pub fn declared_at(mut self, file: &[u8], line: i64) -> Self {
        self.location = Some(ClassLocation {
            file: file.to_vec(),
            line,
        });
        self
    }

    /// Whether the parameter `name` is taken by reference.
    pub fn is_passed_by_reference(&self, name: &str) -> bool {
        self.by_reference.iter().any(|p| p == name)
    }
}

static FUNCTIONS: RwLock<Option<HashMap<String, FunctionInfo>>> = RwLock::new(None);

fn function_key(class: Option<&str>, function: &str) -> String {
    match class {
        Some(class) => format!(
            "{}::{}",
            class.trim_start_matches('\\').to_ascii_lowercase(),
            function.to_ascii_lowercase()
        ),
        None => function.trim_start_matches('\\').to_ascii_lowercase(),
    }
}

/// Records the method `function` of `class`, or the function `function`
/// when `class` is `None`.
pub fn register_function(class: Option<&str>, function: &str, info: FunctionInfo) {
    FUNCTIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(function_key(class, function), info);
}

/// `new ReflectionMethod($class, $function)` (or `ReflectionFunction`),
/// when the function was registered.
pub fn function(class: Option<&str>, function: &str) -> Option<FunctionInfo> {
    FUNCTIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(&function_key(class, function))
        .cloned()
}

/// Creates an instance of a compiled Twig template class without its
/// constructor (`unserialize('O:...:{}')` in PHP).
pub type TemplateFactory = fn() -> php2rs_compatibility_tools::value::Object;

static TEMPLATES: RwLock<Option<HashMap<String, TemplateFactory>>> = RwLock::new(None);

/// Records that `class` is an instantiable subclass of `Twig\Template`,
/// created by `create`: `ExceptionCaster` shows a frame of it from the
/// template's source.
pub fn register_twig_template(class: &str, create: TemplateFactory) {
    TEMPLATES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(class.trim_start_matches('\\').to_ascii_lowercase(), create);
}

/// A new instance of the Twig template class `class`, when it was
/// registered.
pub fn twig_template(class: &str) -> Option<php2rs_compatibility_tools::value::Object> {
    let create = *TEMPLATES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(&class.trim_start_matches('\\').to_ascii_lowercase())?;
    Some(create())
}

/// A `\Closure` as `new \ReflectionFunction($closure)` describes it: an
/// anonymous function with its parameters, return type and declaring
/// place (`function`), its end line (`getEndLine()`) and the class it was
/// created in (`getClosureCalledClass()`). Rust closures have no PHP
/// source, so a program gives these, as it registers class locations.
/// `ReflectionCaster::castClosure()` dumps it.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureObject {
    pub function: FunctionInfo,
    /// `getEndLine()`.
    pub end_line: i64,
    /// `getClosureCalledClass()`.
    pub called_class: Option<String>,
    /// The function's name when it is not anonymous (a closure made from
    /// a method or function, `$object->method(...)`).
    pub name: Option<String>,
    /// `getClosureThis()`.
    pub this: Option<php2rs_compatibility_tools::value::Value>,
}

impl ClosureObject {
    /// A closure created in `called_class`, declared from
    /// `function.location`'s line to `end_line`.
    pub const fn new(function: FunctionInfo, end_line: i64, called_class: Option<String>) -> Self {
        Self {
            function,
            end_line,
            called_class,
            name: None,
            this: None,
        }
    }

    /// The closure of the function or method `name` (not anonymous).
    #[must_use]
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.to_owned());
        self
    }

    /// The closure bound to the object `this`.
    #[must_use]
    pub fn bound_to(mut self, this: php2rs_compatibility_tools::value::Value) -> Self {
        self.this = Some(this);
        self
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ClosureObject {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }
}

//! PHP attributes (`#[...]`) as data: what `ReflectionClass`,
//! `ReflectionProperty` and `ReflectionMethod::getAttributes()` give for
//! the classes a program declares, and `ReflectionAttribute::newInstance()`
//! argument binding.
//!
//! Rust has no attributes to reflect at run time, so a program declares
//! them with [`declare`] (the tests declare the fixtures' attributes as
//! PHP recorded them).
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::args::{self, Parameter};
use php2rs_compatibility_tools::value::reflection::Type;
use php2rs_compatibility_tools::value::reflection::types::{self, Scope};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

/// An attribute: `ReflectionAttribute`.
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    /// `getName()`: the attribute's class.
    pub name: String,
    /// `getArguments()`: int keys are positional arguments, string keys
    /// named ones.
    pub arguments: PhpArray,
}

impl Attribute {
    /// An attribute of class `name` with `arguments`.
    pub fn new(name: &str, arguments: PhpArray) -> Self {
        Self {
            name: name.trim_start_matches('\\').to_owned(),
            arguments,
        }
    }
}

/// The attributes of a class: on the class, and on each property and
/// method the class itself declares, in reflection order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClassAttributes {
    pub class: Vec<Attribute>,
    pub properties: Vec<(String, Vec<Attribute>)>,
    pub methods: Vec<(String, Vec<Attribute>)>,
}

impl ClassAttributes {
    /// The attributes of property `name`.
    pub fn property(&self, name: &str) -> &[Attribute] {
        self.properties
            .iter()
            .find(|(p, _)| p == name)
            .map_or(&[], |(_, a)| a.as_slice())
    }

    /// The attributes of method `name` (matched without case).
    pub fn method(&self, name: &str) -> &[Attribute] {
        self.methods
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(name))
            .map_or(&[], |(_, a)| a.as_slice())
    }
}

static DECLARED: LazyLock<RwLock<HashMap<String, Arc<ClassAttributes>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares the attributes of `class`.
pub fn declare(class: &str, attributes: ClassAttributes) {
    DECLARED
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class), Arc::new(attributes));
}

/// The constructor of a user attribute class that extends one of the
/// component's attribute classes: from the arguments of the attribute,
/// the arguments its `parent::__construct()` call passes on (PHP runs
/// the subclass's constructor; Rust cannot, so a program declares what
/// it does).
pub type ParentConstructor = Arc<dyn Fn(&PhpArray) -> Result<PhpArray, Thrown> + Send + Sync>;

static CONSTRUCTORS: LazyLock<RwLock<HashMap<String, ParentConstructor>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Declares the constructor of the user attribute class `class`.
pub fn declare_constructor(class: &str, constructor: ParentConstructor) {
    CONSTRUCTORS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class), constructor);
}

/// The constructor declared for `class`, if any.
pub fn constructor(class: &str) -> Option<ParentConstructor> {
    CONSTRUCTORS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class))
        .cloned()
}

/// The attributes of `class` (empty when it declared none).
pub fn get(class: &str) -> Arc<ClassAttributes> {
    DECLARED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class))
        .cloned()
        .unwrap_or_default()
}

/// A constructor parameter of an attribute class: name, declared type
/// and default value (`None`: required).
pub type AttributeParameter = (&'static str, &'static str, Option<Value>);

/// The arguments `new $class(...$arguments)` passes to the constructor
/// `parameters` of an attribute class, bound and checked as PHP does in
/// coercive mode.
///
/// # Errors
///
/// PHP's `Error` (unknown named parameter, ...), `ArgumentCountError`
/// and `TypeError`.
pub fn bind(
    class: &str,
    parameters: &[AttributeParameter],
    arguments: &PhpArray,
) -> Result<Vec<Value>, Thrown> {
    let function = format!("{class}::__construct");
    let declared: Vec<Parameter> = parameters
        .iter()
        .map(|(name, _, default)| Parameter {
            name: (*name).to_owned(),
            default: default.clone(),
        })
        .collect();
    let values = args::bind(&function, &declared, arguments)?;
    let scope = Scope {
        declaring_class: class,
        parent_class: None,
        called_class: class,
    };
    let mut checked = Vec::with_capacity(values.len());
    for (index, (value, (name, ty, _))) in values.into_iter().zip(parameters).enumerate() {
        let ty = Type::parse(ty).map_err(|e| Thrown::new("Error", e.0, 0))?;
        match types::coerce(&ty, &value, scope) {
            Ok(value) => checked.push(value),
            Err(Ok(thrown)) => return Err(thrown),
            Err(Err(_)) => {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{function}(): Argument #{} (${name}) must be of type {}, {} given",
                        index + 1,
                        ty.for_messages(scope),
                        value.value_name()
                    ),
                    0,
                ));
            }
        }
    }
    Ok(checked)
}

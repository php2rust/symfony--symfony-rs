//! The class table: the declared classes, interfaces and traits, their
//! aliases, and what reflection reads of them (`ReflectionClass`,
//! `ReflectionMethod`, `ReflectionClassConstant`, `ReflectionProperty`,
//! `class_implements()`, `class_uses()`).
//!
//! Written from the PHP manual and the order PHP's class linking gives:
//! a class's methods are its own, then those of its traits, then the
//! ones it inherits; its interfaces are its parent's, then each of its
//! own followed by the ones that interface extends.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::{autoload, with};

/// What a class-like name is (`class_exists()`, `interface_exists()`,
/// `trait_exists()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    Trait,
}

/// The visibility of a member.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Visibility {
    #[default]
    Public,
    Protected,
    Private,
}

/// The `static`, `final` and `abstract` modifiers of a declaration, and
/// whether it is a promoted property.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers(u8);

impl Modifiers {
    /// `static`.
    pub const STATIC: Self = Self(1);
    /// `final`.
    pub const FINAL: Self = Self(2);
    /// `abstract`.
    pub const ABSTRACT: Self = Self(4);
    /// A property that a constructor parameter declares.
    pub const PROMOTED: Self = Self(8);

    /// Whether `other` is among them.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Adds `other`.
    pub const fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// Where a class comes from (`ReflectionClass::isInternal()`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Origin {
    /// Declared by the application.
    #[default]
    User,
    /// Declared by PHP itself.
    Internal,
}

/// A declared method: what `ReflectionMethod` gives of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MethodEntry {
    pub name: String,
    /// `getDocComment()`.
    pub doc: Option<String>,
    pub visibility: Visibility,
    pub modifiers: Modifiers,
    /// The native return type as reflection prints it (`?iterable`,
    /// `string`, `\Foo|int` with class names resolved), if any.
    pub return_type: Option<String>,
    /// The parameter names, without `$`.
    pub parameters: Vec<String>,
    /// `getAttributes()`: the class names of its attributes.
    pub attributes: Vec<String>,
    /// The parameters that have attributes, with their class names.
    pub parameter_attributes: Vec<(String, Vec<String>)>,
    /// `getFileName()`: the file of the class or trait that declares it.
    pub file: Option<String>,
    /// `getStartLine()`.
    pub start_line: u32,
}

impl MethodEntry {
    /// A public method with no doc comment, type or parameters.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    /// `isStatic()`.
    pub const fn is_static(&self) -> bool {
        self.modifiers.contains(Modifiers::STATIC)
    }

    /// `isFinal()`.
    pub const fn is_final(&self) -> bool {
        self.modifiers.contains(Modifiers::FINAL)
    }

    /// `isAbstract()`.
    pub const fn is_abstract(&self) -> bool {
        self.modifiers.contains(Modifiers::ABSTRACT)
    }

    /// `isPublic()`.
    pub fn is_public(&self) -> bool {
        self.visibility == Visibility::Public
    }

    /// `isPrivate()`.
    pub fn is_private(&self) -> bool {
        self.visibility == Visibility::Private
    }

    /// `isConstructor()`.
    pub fn is_constructor(&self) -> bool {
        self.name.eq_ignore_ascii_case("__construct")
    }

    /// `getReturnType()` when it is a `ReflectionNamedType`: its
    /// `getName()` (without `?`).
    pub fn named_return_type(&self) -> Option<&str> {
        let return_type = self.return_type.as_deref()?;
        if return_type.contains(['|', '&']) {
            return None;
        }
        Some(return_type.trim_start_matches('?'))
    }
}

/// A declared class constant: what `ReflectionClassConstant` gives of it.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstantEntry {
    pub name: String,
    pub doc: Option<String>,
    pub visibility: Visibility,
    /// `getType()` (PHP 8.3 typed constants), as written.
    pub r#type: Option<String>,
    /// `getValue()`.
    pub value: Value,
    /// `getAttributes()`: the class names of its attributes.
    pub attributes: Vec<String>,
}

/// A declared property: what `ReflectionProperty` gives of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PropertyEntry {
    pub name: String,
    pub doc: Option<String>,
    pub visibility: Visibility,
    /// `static` or promoted.
    pub modifiers: Modifiers,
    /// `hasType()`.
    pub has_type: bool,
    /// `getAttributes()`: the class names of its attributes.
    pub attributes: Vec<String>,
}

impl PropertyEntry {
    /// `isPromoted()`.
    pub const fn is_promoted(&self) -> bool {
        self.modifiers.contains(Modifiers::PROMOTED)
    }
}

/// A declared class: what reflection gives of it.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassEntry {
    pub name: String,
    pub kind: ClassKind,
    pub parent: Option<String>,
    /// The interfaces it implements (an interface: the ones it extends),
    /// as declared.
    pub interfaces: Vec<String>,
    /// The traits it uses, as declared (`class_uses()`).
    pub traits: Vec<String>,
    /// Its own methods in declaration order; once declared, those of its
    /// traits follow.
    pub methods: Vec<MethodEntry>,
    pub constants: Vec<ConstantEntry>,
    pub properties: Vec<PropertyEntry>,
    /// `getDocComment()`.
    pub doc: Option<String>,
    /// `getAttributes()`: the class names of its attributes.
    pub attributes: Vec<String>,
    /// `abstract` or `final`.
    pub modifiers: Modifiers,
    /// `isInternal()`.
    pub origin: Origin,
    /// `getFileName()`.
    pub file: Option<String>,
}

impl ClassEntry {
    /// A class with no parent, interfaces or methods.
    pub fn class(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            kind: ClassKind::Class,
            parent: None,
            interfaces: Vec::new(),
            traits: Vec::new(),
            methods: Vec::new(),
            constants: Vec::new(),
            properties: Vec::new(),
            doc: None,
            attributes: Vec::new(),
            modifiers: Modifiers::default(),
            origin: Origin::User,
            file: None,
        }
    }

    /// With `extends $parent`.
    #[must_use]
    pub fn extends(mut self, parent: &str) -> Self {
        self.parent = Some(parent.to_owned());
        self
    }

    /// With these public methods.
    #[must_use]
    pub fn with_methods(mut self, methods: &[&str]) -> Self {
        self.methods = methods.iter().map(|&m| MethodEntry::new(m)).collect();
        self
    }

    /// As an interface or a trait.
    #[must_use]
    pub const fn of_kind(mut self, kind: ClassKind) -> Self {
        self.kind = kind;
        self
    }

    /// `isInterface()`.
    pub fn is_interface(&self) -> bool {
        self.kind == ClassKind::Interface
    }

    /// `isAbstract()`: an interface is abstract too, and so is a class
    /// with an abstract method.
    pub fn is_abstract(&self) -> bool {
        self.modifiers.contains(Modifiers::ABSTRACT)
            || self.is_interface()
            || self.methods.iter().any(MethodEntry::is_abstract)
    }

    /// `isFinal()`.
    pub const fn is_final(&self) -> bool {
        self.modifiers.contains(Modifiers::FINAL)
    }

    /// `isInternal()`.
    pub fn is_internal(&self) -> bool {
        self.origin == Origin::Internal
    }
}

/// Declares a class (as the converter compiles it in). The methods of
/// its traits that are declared already follow its own.
pub fn declare_class(mut entry: ClassEntry) {
    let leading = entry.name.len() - entry.name.trim_start_matches('\\').len();
    entry.name.drain(..leading);
    for name in entry.traits.clone() {
        let Some(r#trait) = class(&name) else {
            continue;
        };
        for method in r#trait.methods {
            if !entry
                .methods
                .iter()
                .any(|m| m.name.eq_ignore_ascii_case(&method.name))
            {
                entry.methods.push(method);
            }
        }
    }
    with(|e| {
        e.classes
            .retain(|c| !c.name.eq_ignore_ascii_case(&entry.name));
        e.classes.push(entry);
    });
}

/// Declares a class as PHP links it: its parent, then its traits, then
/// its interfaces are autoloaded first; one that cannot be found is the
/// `Error` PHP throws.
pub fn link_class(entry: ClassEntry) -> Result<(), Thrown> {
    let dependencies = entry
        .parent
        .iter()
        .map(|p| (p, "Class"))
        .chain(entry.traits.iter().map(|t| (t, "Trait")))
        .chain(entry.interfaces.iter().map(|i| (i, "Interface")));
    for (name, what) in dependencies {
        autoload::lookup(name)?;
        if class(name).is_none() {
            return Err(Thrown::new(
                "Error",
                format!("{what} \"{}\" not found", name.trim_start_matches('\\')),
                0,
            ));
        }
    }
    declare_class(entry);
    Ok(())
}

/// `class_alias($class, $alias, false)`: `false` when `$class` is not
/// declared or `$alias` is taken.
pub fn class_alias(original: &str, alias: &str) -> bool {
    let Some(entry) = class(original) else {
        return false;
    };
    if class(alias).is_some() {
        return false;
    }
    with(|e| {
        e.aliases.push((
            alias.trim_start_matches('\\').to_owned(),
            entry.name.clone(),
        ));
    });
    true
}

/// The declared class named `name` (or aliased so), case-insensitively.
pub fn class(name: &str) -> Option<ClassEntry> {
    let name = name.trim_start_matches('\\');
    with(|e| {
        let name = e
            .aliases
            .iter()
            .find(|(alias, _)| alias.eq_ignore_ascii_case(name))
            .map_or(name, |(_, original)| original.as_str());
        e.classes
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name))
            .cloned()
    })
}

/// `class_exists($name, false)` (or `interface_exists()`,
/// `trait_exists()` for `kind`).
pub fn class_exists(name: &str, kind: ClassKind) -> bool {
    class(name).is_some_and(|c| c.kind == kind)
}

/// `get_declared_classes()`, `get_declared_interfaces()` or
/// `get_declared_traits()` for `kind`, in declaration order.
pub fn get_declared(kind: ClassKind) -> Vec<String> {
    with(|e| {
        e.classes
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.name.clone())
            .collect()
    })
}

/// `get_parent_class($name)`.
pub fn get_parent_class(name: &str) -> Option<String> {
    class(name)
        .and_then(|c| c.parent)
        .map(|parent| class(&parent).map_or(parent, |c| c.name))
}

/// `class_parents($name)`, nearest first.
pub fn class_parents(name: &str) -> Vec<String> {
    let mut parents = Vec::new();
    let mut current = get_parent_class(name);
    while let Some(parent) = current {
        current = get_parent_class(&parent);
        parents.push(parent);
    }
    parents
}

/// `class_implements($name, false)`: the parent's interfaces, then each
/// of its own followed by the ones that interface extends.
pub fn class_implements(name: &str) -> Vec<String> {
    let Some(entry) = class(name) else {
        return Vec::new();
    };
    let mut interfaces = entry
        .parent
        .as_deref()
        .map_or_else(Vec::new, class_implements);
    for interface in &entry.interfaces {
        let interface = class(interface)
            .map_or_else(|| interface.trim_start_matches('\\').to_owned(), |c| c.name);
        let inherited = class_implements(&interface);
        for interface in std::iter::once(interface).chain(inherited) {
            if !interfaces.contains(&interface) {
                interfaces.push(interface);
            }
        }
    }
    interfaces
}

/// `class_uses($name, false)`: its own traits.
pub fn class_uses(name: &str) -> Vec<String> {
    class(name).map_or_else(Vec::new, |c| {
        c.traits
            .iter()
            .map(|t| class(t).map_or_else(|| t.trim_start_matches('\\').to_owned(), |c| c.name))
            .collect()
    })
}

/// `is_a($class, $of, true)` over the declared classes.
pub fn is_a(class_name: &str, of: &str) -> bool {
    let of = of.trim_start_matches('\\');
    let class_name = class_name.trim_start_matches('\\');
    if class_name.eq_ignore_ascii_case(of) {
        return true;
    }
    class_parents(class_name)
        .iter()
        .chain(class_implements(class_name).iter())
        .any(|c| c.eq_ignore_ascii_case(of))
}

/// `is_subclass_of($class, $of)`.
pub fn is_subclass_of(class_name: &str, of: &str) -> bool {
    !class_name
        .trim_start_matches('\\')
        .eq_ignore_ascii_case(of.trim_start_matches('\\'))
        && is_a(class_name, of)
}

/// `get_class_methods($name)`: `None` when the class is not declared.
pub fn get_class_methods(name: &str) -> Option<Vec<String>> {
    class(name).map(|c| c.methods.into_iter().map(|m| m.name).collect())
}

/// `ReflectionClass::getMethods()`: each method with the class it
/// belongs to (`$method->class`); a trait's method belongs to the class
/// that uses it.
pub fn get_methods(name: &str) -> Vec<(String, MethodEntry)> {
    let mut methods: Vec<(String, MethodEntry)> = Vec::new();
    let mut add = |class_name: &str, entry: &ClassEntry, inherited: bool| {
        for method in &entry.methods {
            if inherited && method.is_private() {
                continue;
            }
            if !methods
                .iter()
                .any(|(_, m)| m.name.eq_ignore_ascii_case(&method.name))
            {
                methods.push((class_name.to_owned(), method.clone()));
            }
        }
    };
    let Some(entry) = class(name) else {
        return methods;
    };
    add(&entry.name, &entry, false);
    let mut parent = entry.parent.as_deref().and_then(class);
    while let Some(p) = parent {
        add(&p.name, &p, true);
        parent = p.parent.as_deref().and_then(class);
    }
    for interface in class_implements(name) {
        if let Some(i) = class(&interface) {
            add(&i.name, &i, true);
        }
    }
    methods
}

/// `ReflectionClass::getMethod($method)`, case-insensitively.
pub fn get_method(name: &str, method: &str) -> Option<(String, MethodEntry)> {
    get_methods(name)
        .into_iter()
        .find(|(_, m)| m.name.eq_ignore_ascii_case(method))
}

/// `ReflectionClass::hasMethod($method)`.
pub fn has_method(name: &str, method: &str) -> bool {
    get_method(name, method).is_some()
}

/// `ReflectionClass::getReflectionConstants()`: each constant with the
/// class that declares it; private ones are not inherited.
pub fn get_constants(name: &str) -> Vec<(String, ConstantEntry)> {
    let mut constants: Vec<(String, ConstantEntry)> = Vec::new();
    let Some(entry) = class(name) else {
        return constants;
    };
    let mut add = |entry: &ClassEntry, inherited: bool| {
        for constant in &entry.constants {
            if inherited && constant.visibility == Visibility::Private {
                continue;
            }
            if !constants.iter().any(|(_, c)| c.name == constant.name) {
                constants.push((entry.name.clone(), constant.clone()));
            }
        }
    };
    add(&entry, false);
    let mut parent = entry.parent.as_deref().and_then(class);
    while let Some(p) = parent {
        add(&p, true);
        parent = p.parent.as_deref().and_then(class);
    }
    for interface in class_implements(name) {
        if let Some(i) = class(&interface) {
            add(&i, true);
        }
    }
    constants
}

/// `defined("$class::$constant")` and its `ReflectionClassConstant`.
pub fn get_constant(name: &str, constant: &str) -> Option<(String, ConstantEntry)> {
    get_constants(name)
        .into_iter()
        .find(|(_, c)| c.name == constant)
}

/// `ReflectionClass::getProperties()`: each property with the class
/// that declares it; private ones are not inherited.
pub fn get_properties(name: &str) -> Vec<(String, PropertyEntry)> {
    let mut properties: Vec<(String, PropertyEntry)> = Vec::new();
    let mut current = class(name);
    let mut inherited = false;
    while let Some(entry) = current {
        for property in &entry.properties {
            if inherited && property.visibility == Visibility::Private {
                continue;
            }
            if !properties.iter().any(|(_, p)| p.name == property.name) {
                properties.push((entry.name.clone(), property.clone()));
            }
        }
        current = entry.parent.as_deref().and_then(class);
        inherited = true;
    }
    properties
}

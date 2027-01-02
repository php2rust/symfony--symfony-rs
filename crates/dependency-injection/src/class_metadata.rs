//! Build-time class metadata: what `ContainerBuilder` and the compiler
//! passes learn from PHP's reflection (`class_exists()`,
//! `\ReflectionClass`, `\ReflectionMethod`, `\ReflectionFunction`).
//!
//! A build-time port runs no PHP, so the classes a container names are
//! described as data: a [`ClassRegistry`] of [`ClassMetadata`] (kind,
//! parent, interfaces, traits, file, methods with their parameters and
//! types, attributes) and of [`FunctionMetadata`]. The converter fills it
//! from the application's sources; tests fill it with their fixture
//! classes. `ContainerBuilder::getReflectionClass()` reads it, and
//! [`FunctionReflector`] is what `getConstructor()` and
//! `getReflectionMethod()` return.
//!
//! A class, a static method or a function may also carry its Rust
//! [`Implementation`]: what `ContainerBuilder` calls where PHP runs `new
//! $class(...$arguments)`, `$class::$method(...$arguments)` or
//! `$function(...$arguments)` to create a service.
//!
//! Class and function names compare case-insensitively, as PHP's do; a
//! leading `\` is ignored. A class whose parent, interface or trait is
//! not registered fails to load, as autoloading it fails in PHP
//! ([`ClassRegistry::reflect`]).
//!
//! Upstream: none

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::Result;

type Callable = dyn Fn(&PhpArray) -> Result<Value> + Send + Sync;

/// The Rust code of a constructor, a static method or a function: called
/// with the arguments as PHP spreads them (`...$arguments`: positional
/// ones under integer keys, named ones under their names).
#[derive(Clone)]
pub struct Implementation(Arc<Callable>);

impl Implementation {
    pub fn new(f: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    /// Runs it with `arguments`.
    pub fn call(&self, arguments: &PhpArray) -> Result<Value> {
        (self.0)(arguments)
    }
}

impl fmt::Debug for Implementation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Implementation")
    }
}

/// The same code: the same closure.
impl PartialEq for Implementation {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What a lazy ghost's initializer does with the ghost, given as the
/// value of its class: the `$initializer` of `newLazyGhost($initializer)`.
pub type GhostInitializer = Arc<dyn Fn(&Value) -> Result<()> + Send + Sync>;

type GhostCallable = dyn Fn(&PhpArray, GhostInitializer) -> Result<Value> + Send + Sync;

/// The Rust code of `(new \ReflectionClass($class))->newLazyGhost($initializer)`:
/// an uninitialized lazy ghost of the class that runs the initializer, with
/// itself, the first time it is used.
///
/// Rust has no object without its parts, so the ghost is made over the
/// arguments of its constructor (spread as for an [`Implementation`]),
/// which PHP's initializer passes to `__construct()`: the ghost stands for
/// the instance `new $class(...$arguments)` gives, and the initializer does
/// what follows the construction.
#[derive(Clone)]
pub struct LazyGhost(Arc<GhostCallable>);

impl LazyGhost {
    pub fn new(
        f: impl Fn(&PhpArray, GhostInitializer) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(f))
    }

    /// The ghost over `arguments`, initialized by `initializer`.
    pub fn new_lazy_ghost(
        &self,
        arguments: &PhpArray,
        initializer: GhostInitializer,
    ) -> Result<Value> {
        (self.0)(arguments, initializer)
    }
}

impl fmt::Debug for LazyGhost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LazyGhost")
    }
}

/// The same code: the same closure.
impl PartialEq for LazyGhost {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What a class-like declares itself as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClassKind {
    #[default]
    Class,
    Interface,
    Trait,
    Enum,
}

/// A member's visibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    #[default]
    Public,
    Protected,
    Private,
}

/// An attribute on a class, method, property or parameter: its class
/// and its arguments (named ones under string keys).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AttributeMetadata {
    pub class: String,
    pub arguments: PhpArray,
}

/// A parameter of a method or function (`\ReflectionParameter`).
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct ParameterMetadata {
    pub name: String,
    /// The declared type as PHP prints it (`?Foo`, `int|string`), if any.
    pub type_: Option<String>,
    /// The default value, when the parameter has one that is a constant
    /// expression the port can represent.
    pub default: Option<Value>,
    pub is_optional: bool,
    pub is_variadic: bool,
    pub is_by_reference: bool,
    pub attributes: Vec<AttributeMetadata>,
}

impl ParameterMetadata {
    /// A required parameter `$name` of type `type_`.
    pub fn new(name: &str, type_: Option<&str>) -> Self {
        Self {
            name: name.to_string(),
            type_: type_.map(String::from),
            ..Self::default()
        }
    }

    /// The same parameter, optional with this default.
    #[must_use]
    pub fn with_default(mut self, default: Value) -> Self {
        self.default = Some(default);
        self.is_optional = true;
        self
    }
}

/// A method (`\ReflectionMethod`), as declared by its class.
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct MethodMetadata {
    pub name: String,
    pub visibility: Visibility,
    pub is_static: bool,
    pub is_abstract: bool,
    pub parameters: Vec<ParameterMetadata>,
    pub return_type: Option<String>,
    pub doc_comment: Option<String>,
    pub attributes: Vec<AttributeMetadata>,
    /// What calling it returns, for the static methods a compiler pass
    /// calls at build time (`getDefaultName()`, `getSubscribedServices()`);
    /// `None` when unknown, and the pass refuses to call it.
    pub returns: Option<Value>,
    /// The Rust code of a static method, for `ContainerBuilder` to call
    /// it as a factory or a configurator.
    pub implementation: Option<Implementation>,
}

impl MethodMetadata {
    /// A public method without parameters.
    pub fn public(name: &str) -> Self {
        Self {
            name: name.to_string(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_visibility(mut self, visibility: Visibility) -> Self {
        self.visibility = visibility;
        self
    }

    #[must_use]
    pub fn with_static(mut self, is_static: bool) -> Self {
        self.is_static = is_static;
        self
    }

    #[must_use]
    pub fn with_parameters(mut self, parameters: Vec<ParameterMetadata>) -> Self {
        self.parameters = parameters;
        self
    }

    /// The same method, returning `value` when called.
    #[must_use]
    pub fn with_returns(mut self, value: Value) -> Self {
        self.returns = Some(value);
        self
    }

    #[must_use]
    pub fn with_return_type(mut self, return_type: &str) -> Self {
        self.return_type = Some(return_type.to_string());
        self
    }

    /// The same static method, run by `f`.
    #[must_use]
    pub fn with_implementation(
        mut self,
        f: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.implementation = Some(Implementation::new(f));
        self
    }

    pub fn is_public(&self) -> bool {
        self.visibility == Visibility::Public
    }
}

/// A property (`\ReflectionProperty`).
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct PropertyMetadata {
    pub name: String,
    pub visibility: Visibility,
    pub is_static: bool,
    pub is_readonly: bool,
    /// The asymmetric set visibility (`private(set)`, `protected(set)`),
    /// when declared; a readonly property without one is
    /// `protected(set)`.
    pub set_visibility: Option<Visibility>,
    pub type_: Option<String>,
    pub attributes: Vec<AttributeMetadata>,
    /// The default value (`getDefaultValue()`), when it has one.
    pub default: Option<Value>,
}

/// A class, interface, trait or enum (`\ReflectionClass`).
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct ClassMetadata {
    pub name: String,
    pub kind: ClassKind,
    pub is_abstract: bool,
    pub is_final: bool,
    /// Defined by PHP or an extension (no file).
    pub is_internal: bool,
    /// The file that declares it, as PHP's `getFileName()` gives it.
    pub file: Option<String>,
    pub parent: Option<String>,
    /// The interfaces it implements (an interface: those it extends),
    /// as declared.
    pub interfaces: Vec<String>,
    pub traits: Vec<String>,
    /// The methods it declares, including those its traits import.
    pub methods: Vec<MethodMetadata>,
    pub properties: Vec<PropertyMetadata>,
    pub doc_comment: Option<String>,
    pub attributes: Vec<AttributeMetadata>,
    /// The Rust code of `new $class(...$arguments)`: what creates an
    /// instance. A class that declares no `__construct()` needs none (its
    /// instance has the class's public property defaults).
    pub constructor: Option<Implementation>,
    /// The Rust code of `newLazyGhost()` for the class: how a lazy
    /// service that PHP makes a ghost is made. Without it, such a service
    /// is a lazy proxy of the class.
    pub lazy_ghost: Option<LazyGhost>,
    /// The constants it declares, in order (`getReflectionConstants()`
    /// of the class itself), with their values.
    pub constants: Vec<(String, Value)>,
    /// The attributes of its constants (of its cases, for an enum), in
    /// order: the constant's name and the attribute.
    pub constant_attributes: Vec<(String, AttributeMetadata)>,
}

/// A class constant (`\ReflectionClassConstant`).
#[derive(Debug, Clone, PartialEq)]
pub struct ConstantMetadata {
    /// The class that declares it.
    pub class: String,
    pub name: String,
    pub value: Value,
    pub attributes: Vec<AttributeMetadata>,
}

impl ClassMetadata {
    /// A concrete class named `name`.
    pub fn class(name: &str) -> Self {
        Self {
            name: name.to_string(),
            ..Self::default()
        }
    }

    /// An interface named `name`.
    pub fn interface(name: &str) -> Self {
        Self {
            name: name.to_string(),
            kind: ClassKind::Interface,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_parent(mut self, parent: &str) -> Self {
        self.parent = Some(parent.to_string());
        self
    }

    #[must_use]
    pub fn with_interfaces(mut self, interfaces: &[&str]) -> Self {
        self.interfaces = interfaces.iter().map(|s| (*s).to_string()).collect();
        self
    }

    #[must_use]
    pub fn with_abstract(mut self, is_abstract: bool) -> Self {
        self.is_abstract = is_abstract;
        self
    }

    #[must_use]
    pub fn with_file(mut self, file: &str) -> Self {
        self.file = Some(file.to_string());
        self
    }

    #[must_use]
    pub fn with_method(mut self, method: MethodMetadata) -> Self {
        self.methods.push(method);
        self
    }

    /// The same class, instantiated by `f`.
    #[must_use]
    pub fn with_constructor(
        mut self,
        f: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.constructor = Some(Implementation::new(f));
        self
    }

    /// The same class, whose lazy ghosts `f` makes ([`LazyGhost`]).
    #[must_use]
    pub fn with_lazy_ghost(
        mut self,
        f: impl Fn(&PhpArray, GhostInitializer) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.lazy_ghost = Some(LazyGhost::new(f));
        self
    }

    /// The same class, declaring the constant `name`.
    #[must_use]
    pub fn with_constant(mut self, name: &str, value: Value) -> Self {
        self.constants.push((name.to_string(), value));
        self
    }

    /// The same class, with `attribute` on its constant (or case) `name`.
    #[must_use]
    pub fn with_constant_attribute(mut self, name: &str, attribute: AttributeMetadata) -> Self {
        self.constant_attributes.push((name.to_string(), attribute));
        self
    }

    #[must_use]
    pub fn with_doc_comment(mut self, doc_comment: &str) -> Self {
        self.doc_comment = Some(doc_comment.to_string());
        self
    }

    #[must_use]
    pub fn with_property(mut self, property: PropertyMetadata) -> Self {
        self.properties.push(property);
        self
    }

    /// `isInterface()`.
    pub fn is_interface(&self) -> bool {
        self.kind == ClassKind::Interface
    }

    /// The method this class itself declares.
    pub fn declared_method(&self, name: &str) -> Option<&MethodMetadata> {
        self.methods
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(name))
    }
}

/// A function (`\ReflectionFunction`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FunctionMetadata {
    pub name: String,
    pub file: Option<String>,
    pub parameters: Vec<ParameterMetadata>,
    pub return_type: Option<String>,
    pub doc_comment: Option<String>,
    pub attributes: Vec<AttributeMetadata>,
    /// The Rust code of the function, for `ContainerBuilder` to call it
    /// as a factory or a configurator.
    pub implementation: Option<Implementation>,
}

/// What `getConstructor()` and `getReflectionMethod()` return
/// (`\ReflectionFunctionAbstract`).
#[derive(Debug, Clone, PartialEq)]
pub enum FunctionReflector {
    /// A `\ReflectionMethod`: `class` is the declaring class
    /// (`$r->class`).
    Method {
        class: String,
        method: MethodMetadata,
    },
    /// A `\ReflectionFunction` of a named function.
    Function(FunctionMetadata),
    /// `static function (...$args) {}`, which upstream returns for
    /// expression factories (`\ReflectionFunction`, `is_method` false)
    /// and for `__call()`/`__callStatic()` (its `__invoke`
    /// `\ReflectionMethod` of class `Closure`, `is_method` true).
    VariadicClosure { is_method: bool },
}

impl FunctionReflector {
    /// `$r->name`.
    pub fn name(&self) -> &str {
        match self {
            Self::Method { method, .. } => &method.name,
            Self::Function(function) => &function.name,
            Self::VariadicClosure { is_method: true } => "__invoke",
            Self::VariadicClosure { is_method: false } => "{closure}",
        }
    }

    /// `$r->class` of a `\ReflectionMethod`.
    pub fn class(&self) -> Option<&str> {
        match self {
            Self::Method { class, .. } => Some(class),
            Self::VariadicClosure { is_method: true } => Some("Closure"),
            _ => None,
        }
    }

    /// `$r instanceof \ReflectionMethod`.
    pub fn is_method(&self) -> bool {
        matches!(
            self,
            Self::Method { .. } | Self::VariadicClosure { is_method: true }
        )
    }

    /// `getParameters()`.
    pub fn parameters(&self) -> Vec<ParameterMetadata> {
        match self {
            Self::Method { method, .. } => method.parameters.clone(),
            Self::Function(function) => function.parameters.clone(),
            Self::VariadicClosure { .. } => vec![ParameterMetadata {
                name: "args".to_string(),
                is_optional: true,
                is_variadic: true,
                ..ParameterMetadata::default()
            }],
        }
    }
}

/// The reflector an attribute was found on (`\Reflector`), passed to an
/// attribute autoconfigurator.
#[derive(Debug, Clone, PartialEq)]
pub enum Reflector {
    Class(Arc<ClassMetadata>),
    Method {
        class: Arc<ClassMetadata>,
        method: MethodMetadata,
    },
    Property {
        class: Arc<ClassMetadata>,
        property: PropertyMetadata,
    },
    Parameter {
        function: FunctionReflector,
        parameter: ParameterMetadata,
    },
}

fn key(name: &str) -> String {
    name.trim_start_matches('\\').to_ascii_lowercase()
}

thread_local! {
    static CURRENT: std::cell::RefCell<Vec<Arc<ClassRegistry>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The class registry of the service creation, or of the attribute
/// autoconfigurator, that runs on this thread: what a constructor or a
/// configurator that reflects PHP classes (as upstream's attribute route
/// loaders do) reads, `None` outside of them.
pub fn current_class_registry() -> Option<Arc<ClassRegistry>> {
    CURRENT.with(|current| current.borrow().last().cloned())
}

/// Runs `f` with `classes` as [`current_class_registry()`].
pub fn with_class_registry<T>(classes: &Arc<ClassRegistry>, f: impl FnOnce() -> T) -> T {
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            CURRENT.with(|current| current.borrow_mut().pop());
        }
    }
    CURRENT.with(|current| current.borrow_mut().push(Arc::clone(classes)));
    let _pop = Pop;
    f()
}

/// `$_ENV`, `$_SERVER` and `getenv()`, shared: those a kernel reads and
/// writes.
pub type SharedGlobals = Arc<std::sync::Mutex<symfony_dotenv::Globals>>;

thread_local! {
    static CURRENT_GLOBALS: std::cell::RefCell<Vec<SharedGlobals>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// PHP's superglobals for a constructor that reads them: those of the
/// kernel whose container creates a service on this thread, else a copy of
/// the process's.
pub fn current_globals() -> SharedGlobals {
    CURRENT_GLOBALS
        .with(|current| current.borrow().last().cloned())
        .unwrap_or_else(|| {
            Arc::new(std::sync::Mutex::new(
                symfony_dotenv::Globals::from_process(true),
            ))
        })
}

/// Runs `f` with `globals` as [`current_globals()`].
pub fn with_globals<T>(globals: &SharedGlobals, f: impl FnOnce() -> T) -> T {
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            CURRENT_GLOBALS.with(|current| current.borrow_mut().pop());
        }
    }
    CURRENT_GLOBALS.with(|current| current.borrow_mut().push(Arc::clone(globals)));
    let _pop = Pop;
    f()
}

/// The classes and functions a build knows.
#[derive(Debug, Clone, Default)]
pub struct ClassRegistry {
    classes: HashMap<String, Arc<ClassMetadata>>,
    /// `class_alias()`: the class each alias names.
    aliases: HashMap<String, String>,
    functions: HashMap<String, Arc<FunctionMetadata>>,
    /// The PSR-4 prefixes of the Composer autoloader and their
    /// directories (`ClassLoader::getPrefixesPsr4()`); `None`: an
    /// autoloader that is not Composer's.
    psr4: Option<Vec<(String, Vec<String>)>>,
    /// Composer's vendor directories (`ComposerResource::getVendors()`).
    vendors: Vec<String>,
}

impl ClassRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the Composer autoloader's PSR-4 prefixes and directories.
    pub fn set_psr4(&mut self, prefixes: Vec<(String, Vec<String>)>) -> &mut Self {
        self.psr4 = Some(prefixes);
        self
    }

    /// The Composer autoloader's PSR-4 prefixes, when the autoloader is
    /// Composer's.
    pub fn psr4(&self) -> Option<&[(String, Vec<String>)]> {
        self.psr4.as_deref()
    }

    /// Sets Composer's vendor directories.
    pub fn set_vendors(&mut self, vendors: Vec<String>) -> &mut Self {
        self.vendors = vendors;
        self
    }

    /// Composer's vendor directories.
    pub fn vendors(&self) -> &[String] {
        &self.vendors
    }

    /// Declares a class (replacing one of the same name).
    pub fn add_class(&mut self, class: ClassMetadata) -> &mut Self {
        self.classes.insert(key(&class.name), Arc::new(class));
        self
    }

    /// `class_alias($class, $alias)`: `alias` is another name of `class`.
    /// An alias of a class that this registry lacks names no class.
    pub fn add_class_alias(&mut self, class: &str, alias: &str) -> &mut Self {
        self.aliases.insert(key(alias), key(class));
        self
    }

    /// The key of the class that `name` names.
    pub(crate) fn resolve(&self, name: &str) -> String {
        let name = key(name);
        self.aliases.get(&name).cloned().unwrap_or(name)
    }

    /// Declares `class` when this registry lacks it; otherwise gives the
    /// declared class the Rust code `class` has (as
    /// [`Self::adopt_implementations`]), keeping its other metadata (the
    /// recorded static method values, for example).
    pub fn add_implementation(&mut self, class: ClassMetadata) -> &mut Self {
        if self.class(&class.name).is_none() {
            return self.add_class(class);
        }
        let mut from = Self::new();
        from.add_class(class);
        self.adopt_implementations(&from);
        self
    }

    /// Declares the classes of `from` that this registry lacks, for a
    /// program that makes objects of classes that no service has.
    pub fn add_missing_classes(&mut self, from: &Self) -> &mut Self {
        for (name, class) in &from.classes {
            if !self.aliases.contains_key(name) {
                let missing = self.classes.entry(name.clone());
                missing.or_insert_with(|| Arc::clone(class));
            }
        }
        self
    }

    /// Gives the classes of this registry the Rust code `from` has for
    /// them: the constructor, the lazy ghost, and the static method
    /// implementations and return values they lack.
    /// A class `from` has and this registry has not stays undeclared.
    /// The functions `from` implements (PHP's internal functions, which
    /// always exist) replace this registry's that have no implementation.
    pub fn adopt_implementations(&mut self, from: &Self) {
        for (name, source) in &from.functions {
            if source.implementation.is_some()
                && self
                    .functions
                    .get(name)
                    .is_none_or(|target| target.implementation.is_none())
            {
                self.functions.insert(name.clone(), Arc::clone(source));
            }
        }
        for (name, source) in &from.classes {
            let Some(target) = self.classes.get(name) else {
                continue;
            };
            let mut adopted = (**target).clone();
            let mut changed = adopted.constructor.is_none() && source.constructor.is_some();
            if changed {
                adopted.constructor.clone_from(&source.constructor);
            }
            if adopted.lazy_ghost.is_none() && source.lazy_ghost.is_some() {
                adopted.lazy_ghost.clone_from(&source.lazy_ghost);
                changed = true;
            }
            for method in &source.methods {
                if method.implementation.is_none() && method.returns.is_none() {
                    continue;
                }
                if let Some(m) = adopted
                    .methods
                    .iter_mut()
                    .find(|m| m.name.eq_ignore_ascii_case(&method.name))
                {
                    if m.implementation.is_none() && method.implementation.is_some() {
                        m.implementation.clone_from(&method.implementation);
                        changed = true;
                    }
                    if m.returns.is_none() && method.returns.is_some() {
                        m.returns.clone_from(&method.returns);
                        changed = true;
                    }
                } else {
                    adopted.methods.push(method.clone());
                    changed = true;
                }
            }
            if changed {
                self.classes.insert(name.clone(), Arc::new(adopted));
            }
        }
    }

    /// Declares a function.
    pub fn add_function(&mut self, function: FunctionMetadata) -> &mut Self {
        self.functions
            .insert(key(&function.name), Arc::new(function));
        self
    }

    /// The class-like named `name`, without loading its ancestors.
    pub fn class(&self, name: &str) -> Option<Arc<ClassMetadata>> {
        self.classes.get(&self.resolve(name)).cloned()
    }

    /// `function_exists($name)`, with the function.
    pub fn function(&self, name: &str) -> Option<Arc<FunctionMetadata>> {
        self.functions.get(&key(name)).cloned()
    }

    /// `new \ReflectionClass($name)` after the autoloader ran: the
    /// class, `Ok(None)` when it does not exist, or the
    /// `\ReflectionException` message when an ancestor is missing
    /// (`ClassExistenceResource`'s `Class "%s" not found while loading
    /// "%s".`).
    pub fn reflect(&self, name: &str) -> Result<Option<Arc<ClassMetadata>>, String> {
        let Some(class) = self.class(name) else {
            return Ok(None);
        };
        let mut pending = vec![class.clone()];
        let mut seen = Vec::new();
        while let Some(current) = pending.pop() {
            if seen.contains(&key(&current.name)) {
                continue;
            }
            seen.push(key(&current.name));
            let ancestors = current
                .parent
                .iter()
                .chain(&current.interfaces)
                .chain(&current.traits);
            for ancestor in ancestors {
                match self.class(ancestor) {
                    Some(found) => pending.push(found),
                    None => {
                        return Err(format!(
                            "Class \"{}\" not found while loading \"{}\".",
                            ancestor.trim_start_matches('\\'),
                            class.name
                        ));
                    }
                }
            }
        }
        Ok(Some(class))
    }

    /// `$r->hasMethod($name)` and `$r->getMethod($name)`: the method with
    /// its declaring class, searched in the class, its parents, then the
    /// interfaces (abstract methods an abstract class inherits).
    pub fn find_method(
        &self,
        class: &ClassMetadata,
        name: &str,
    ) -> Option<(String, MethodMetadata)> {
        let mut current = Some(Arc::new(class.clone()));
        while let Some(c) = current {
            if let Some(method) = c.declared_method(name) {
                return Some((c.name.clone(), method.clone()));
            }
            // PHP copies a trait's methods to the class that uses it
            if let Some(method) = self.trait_method(&c, name) {
                return Some((c.name.clone(), method));
            }
            current = c.parent.as_deref().and_then(|p| self.class(p));
        }
        self.interface_names(class)
            .into_iter()
            .find_map(|interface| {
                let i = self.class(&interface)?;
                i.declared_method(name).map(|m| (i.name.clone(), m.clone()))
            })
    }

    /// The method `name` of the traits that `class` uses, and of the traits
    /// that these use.
    fn trait_method(&self, class: &ClassMetadata, name: &str) -> Option<MethodMetadata> {
        class.traits.iter().find_map(|used| {
            let used = self.class(used)?;
            if used.name.eq_ignore_ascii_case(&class.name) {
                return None;
            }
            used.declared_method(name)
                .cloned()
                .or_else(|| self.trait_method(&used, name))
        })
    }

    /// `getInterfaceNames()`: every interface the class implements,
    /// inherited ones included, in PHP's order.
    ///
    /// The interfaces of the parent come first, then the declared ones,
    /// then the ones that each of those extends, in the reverse order. PHP
    /// also reverses the interfaces of the parent for a class that declares
    /// none itself, and for its own (internal) classes.
    pub fn interface_names(&self, class: &ClassMetadata) -> Vec<String> {
        let parent = class.parent.as_deref().and_then(|p| self.class(p));
        let mut names = parent.map_or_else(Vec::new, |parent| self.interface_names(&parent));
        if class.interfaces.is_empty() || class.is_internal {
            names.reverse();
        }
        let declared: Vec<_> = class
            .interfaces
            .iter()
            .filter_map(|name| self.class(name))
            .collect();
        let extended: Vec<_> = declared
            .iter()
            .flat_map(|interface| self.interface_names(interface).into_iter().rev())
            .collect();
        for name in declared.iter().map(|i| i.name.clone()).chain(extended) {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                names.push(name);
            }
        }
        names
    }

    /// `getConstants()`: the constants the class declares, then those of
    /// its parents, then those of its interfaces, each name once (the
    /// first declaration wins, as a redeclaration overrides).
    pub fn constants(&self, class: &ClassMetadata) -> Vec<(String, Value)> {
        self.reflection_constants(class)
            .into_iter()
            .map(|constant| (constant.name, constant.value))
            .collect()
    }

    /// `getReflectionConstants()`: the constants of [`Self::constants`],
    /// each with its declaring class and its attributes.
    pub fn reflection_constants(&self, class: &ClassMetadata) -> Vec<ConstantMetadata> {
        let mut constants: Vec<ConstantMetadata> = Vec::new();
        let mut add = |c: &ClassMetadata| {
            for (name, value) in &c.constants {
                if !constants.iter().any(|constant| constant.name == *name) {
                    constants.push(ConstantMetadata {
                        class: c.name.clone(),
                        name: name.clone(),
                        value: value.clone(),
                        attributes: c
                            .constant_attributes
                            .iter()
                            .filter(|(n, _)| n == name)
                            .map(|(_, attribute)| attribute.clone())
                            .collect(),
                    });
                }
            }
        };
        let mut current = Some(Arc::new(class.clone()));
        while let Some(c) = current {
            add(&c);
            current = c.parent.as_deref().and_then(|p| self.class(p));
        }
        for interface in self.interface_names(class) {
            if let Some(i) = self.class(&interface) {
                add(&i);
            }
        }
        constants
    }

    /// `is_a($class, $parent, true)`: the same class, a subclass, or an
    /// implementation.
    pub fn is_a(&self, class: &str, parent: &str) -> bool {
        let parent = self.resolve(parent);
        if self.resolve(class) == parent {
            return true;
        }
        let Some(metadata) = self.class(class) else {
            return false;
        };
        let mut current = metadata.parent.clone();
        while let Some(name) = current {
            if self.resolve(&name) == parent {
                return true;
            }
            current = self.class(&name).and_then(|c| c.parent.clone());
        }
        self.interface_names(&metadata)
            .iter()
            .any(|i| self.resolve(i) == parent)
    }
}

/// The registry answers what the autoloader would (PLAN.md decision 17):
/// for `ClassExistenceResource` and `ReflectionClassResource`.
impl symfony_config::resource::class_index::ClassIndex for ClassRegistry {
    fn class_state(&self, class: &str) -> symfony_config::resource::class_index::ClassState {
        use symfony_config::resource::class_index::ClassState;
        match self.reflect(class) {
            Ok(Some(_)) => ClassState::Exists,
            Ok(None) => ClassState::Missing,
            Err(message) => ClassState::Fails {
                class: "ReflectionException".to_owned(),
                exception: true,
                message,
            },
        }
    }
}

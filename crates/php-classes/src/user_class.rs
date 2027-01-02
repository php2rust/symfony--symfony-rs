//! A class a program declares: its description as PHP
//! reflects it ([`ClassInfo`]), its attributes, and the bodies of its
//! methods. A body is a few plain statements (`return $this->foo;`,
//! `$this->foo = $foo;`, `parent::__construct(...)`) or a Rust function.
//! The constructor assigns its promoted parameters first, as PHP does.
//!
//! Upstream: none

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::types::{self, Scope};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterKind, display_class_name,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::user_object::UserObject;

/// A method body written in Rust: `$this` (none for a static method) and
/// the arguments, one per parameter, defaults filled in.
pub type RustBody = Arc<dyn Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> + Send + Sync>;

/// Makes the default value of a parameter that holds a new object
/// (`new Foo()` in an initializer).
pub type CreateDefault = Arc<dyn Fn() -> Result<Value, Thrown> + Send + Sync>;

/// An expression of a plain body.
#[derive(Debug, Clone)]
pub enum Expr {
    /// `$this->name`.
    This(String),
    /// `$name` (`$this` included).
    Var(String),
    /// A constant expression's value.
    Value(Value),
}

/// A statement of a plain body.
#[derive(Debug, Clone)]
pub enum Stmt {
    /// `return;` or `return <expr>;`.
    Return(Option<Expr>),
    /// `$this->name = <expr>;`.
    Assign(String, Expr),
    /// `$this->name[] = <expr>;`.
    Push(String, Expr),
    /// `parent::method(<expr>, ...);`.
    Parent(String, Vec<Expr>),
}

/// How a method runs.
#[derive(Clone)]
pub enum Body {
    Statements(Vec<Stmt>),
    Rust(RustBody),
}

impl Body {
    /// A Rust body.
    pub fn rust(
        f: impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        Self::Rust(Arc::new(f))
    }
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Statements(statements) => f.debug_tuple("Statements").field(statements).finish(),
            Self::Rust(_) => f.write_str("Rust"),
        }
    }
}

/// An attribute (`ReflectionAttribute`): its class and arguments (int
/// keys positional, string keys named).
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub name: String,
    pub arguments: PhpArray,
}

impl Attribute {
    pub fn new(name: &str, arguments: PhpArray) -> Self {
        Self {
            name: name.trim_start_matches('\\').to_owned(),
            arguments,
        }
    }
}

/// The attributes a class declares: on the class, and on each property
/// and method it declares itself (a promoted constructor parameter's
/// attributes are its property's too).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Attributes {
    pub class: Vec<Attribute>,
    pub properties: Vec<(String, Vec<Attribute>)>,
    pub methods: Vec<(String, Vec<Attribute>)>,
}

impl Attributes {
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

/// A declared class.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "ReflectionClass's isAbstract() and isInterface() answers"
)]
pub struct UserClass {
    pub info: ClassInfo,
    pub attributes: Attributes,
    /// `isAbstract()`, `isInterface()` or `isTrait()`: no objects.
    pub is_abstract: bool,
    /// `isInterface()` (or a trait): `class_exists()` is false.
    pub is_interface: bool,
    /// The bodies of the methods the class declares, by lower-case name.
    bodies: HashMap<String, Body>,
    /// The constructor-promoted properties the class declares.
    promoted: Vec<String>,
    /// The defaults of constructor parameters that create objects.
    created_defaults: HashMap<String, CreateDefault>,
}

impl fmt::Debug for UserClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserClass")
            .field("info", &self.info)
            .field("attributes", &self.attributes)
            .field("is_abstract", &self.is_abstract)
            .field("is_interface", &self.is_interface)
            .field("bodies", &self.bodies)
            .field("promoted", &self.promoted)
            .finish_non_exhaustive()
    }
}

impl UserClass {
    /// The class `info` describes, without bodies or attributes.
    pub fn new(info: ClassInfo) -> Self {
        Self {
            info,
            attributes: Attributes::default(),
            is_abstract: false,
            is_interface: false,
            bodies: HashMap::new(),
            promoted: Vec::new(),
            created_defaults: HashMap::new(),
        }
    }

    /// The body of the method `name` the class declares.
    #[must_use]
    pub fn body(mut self, name: &str, body: Body) -> Self {
        self.bodies.insert(name.to_ascii_lowercase(), body);
        self
    }

    /// The class's attributes.
    #[must_use]
    pub fn attributes(mut self, attributes: Attributes) -> Self {
        self.attributes = attributes;
        self
    }

    /// The `get` hook (`set` false) or the `set` hook of the property
    /// `name` the class declares (PHP 8.4): a Rust body; a `set` hook
    /// takes the value.
    #[must_use]
    pub fn hook(mut self, name: &str, set: bool, body: Body) -> Self {
        self.bodies.insert(hook_key(name, set), body);
        self
    }

    /// The constructor parameters the class promotes to properties.
    #[must_use]
    pub fn promoted(mut self, names: &[&str]) -> Self {
        self.promoted = names.iter().map(|n| (*n).to_owned()).collect();
        self
    }

    /// The default of the constructor parameter `name` when it holds a new
    /// object (`new Foo()` in an initializer): `create` runs each time the
    /// constructor is called without the argument. The parameter's
    /// `default` in [`Self::info`] must not be `None`.
    #[must_use]
    pub fn created_default(
        mut self,
        name: &str,
        create: impl Fn() -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        self.created_defaults
            .insert(name.to_owned(), Arc::new(create));
        self
    }

    /// The class as abstract (or an interface): it has no objects.
    #[must_use]
    pub const fn abstract_class(mut self) -> Self {
        self.is_abstract = true;
        self
    }

    /// The class as an interface or a trait.
    #[must_use]
    pub const fn interface(mut self) -> Self {
        self.is_abstract = true;
        self.is_interface = true;
        self
    }

    /// The class name.
    pub fn name(&self) -> &str {
        &self.info.name
    }

    /// Whether the class declares a body for `method`.
    pub fn has_body(&self, method: &str) -> bool {
        self.bodies.contains_key(&method.to_ascii_lowercase())
    }

    /// Whether the constructor the class declares promotes its parameter
    /// `name` to a property (`ReflectionParameter::isPromoted()`).
    pub fn promotes(&self, name: &str) -> bool {
        self.promoted.iter().any(|p| p == name)
    }

    /// What makes the default of the constructor parameter `name`, when
    /// the default holds a new object.
    pub fn creates_default(&self, name: &str) -> Option<&CreateDefault> {
        self.created_defaults.get(name)
    }

    /// The body of `method` and the class that declares it.
    pub(crate) fn find_body(self: &Arc<Self>, method: &str) -> Option<(Arc<Self>, Body)> {
        let info = self.info.get_method(method)?;
        let declaring = if info.class.eq_ignore_ascii_case(&self.info.name) {
            self.clone()
        } else {
            crate::class(&info.class)?
        };
        let body = declaring
            .bodies
            .get(&info.name.to_ascii_lowercase())?
            .clone();
        Some((declaring, body))
    }

    /// The hook of the property `name` (the class's or a parent's) and
    /// the class that declares it.
    pub(crate) fn find_hook(self: &Arc<Self>, name: &str, set: bool) -> Option<(Arc<Self>, Body)> {
        let key = hook_key(name, set);
        if let Some(body) = self.bodies.get(&key) {
            return Some((self.clone(), body.clone()));
        }
        let parent = crate::class(self.info.parent()?)?;
        parent.find_hook(name, set)
    }
}

fn hook_key(name: &str, set: bool) -> String {
    format!("${name}::{}", if set { "set" } else { "get" })
}

/// `$this` and `self` inside a method body.
pub struct This<'a> {
    pub(crate) object: Option<&'a UserObject>,
    /// The class whose method runs (`self`).
    pub(crate) class: &'a Arc<UserClass>,
}

impl This<'_> {
    fn user(&self) -> Result<&UserObject, Thrown> {
        self.object
            .ok_or_else(|| Thrown::new("Error", "Using $this when not in object context", 0))
    }

    /// `self::class`.
    pub fn class_name(&self) -> &str {
        self.class.name()
    }

    /// `$this`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` in a static method.
    pub fn object(&self) -> Result<Object, Thrown> {
        Ok(self.user()?.handle())
    }

    /// `$this->$name` from inside the class.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for a typed property read before initialization.
    pub fn get(&self, name: &str) -> Result<Value, Thrown> {
        let object = self.user()?;
        if let Some(value) = object.store().get(name) {
            return Ok(value);
        }
        if let Some(property) = object.declared_property(name)
            && property.ty.is_some()
        {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Typed property {}::${name} must not be accessed before initialization",
                    display_class_name(&property.class)
                ),
                0,
            ));
        }
        if object.class.info.has_method("__get") && !object.store().contains(name) {
            return self.call("__get", &[Value::string(name)]);
        }
        Ok(Value::Null)
    }

    /// `isset($this->$name)` from inside the class.
    ///
    /// # Errors
    ///
    /// PHP's `Error` in a static method.
    pub fn isset(&self, name: &str) -> Result<bool, Thrown> {
        Ok(self.user()?.store().get(name).is_some_and(|v| !v.is_null()))
    }

    /// `$this->$name = $value` from inside the class, through the
    /// property's type.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the value does not fit the type.
    pub fn set(&self, name: &str, value: Value) -> Result<(), Thrown> {
        let object = self.user()?;
        let value = match object.declared_property(name) {
            Some(property) => match &property.ty {
                Some(ty) => {
                    let parent = crate::class(&property.class)
                        .and_then(|c| c.info.parent().map(str::to_owned));
                    let scope = Scope {
                        declaring_class: &property.class,
                        parent_class: parent.as_deref(),
                        called_class: &object.class.info.name,
                    };
                    match types::coerce(ty, &value, scope) {
                        Ok(value) => value,
                        Err(Ok(thrown)) => return Err(thrown),
                        Err(Err(_)) => {
                            return Err(Thrown::new(
                                "TypeError",
                                format!(
                                    "Cannot assign {} to property {}::${name} of type {}",
                                    value.value_name(),
                                    display_class_name(&property.class),
                                    ty.for_messages(scope)
                                ),
                                0,
                            ));
                        }
                    }
                }
                None => value,
            },
            None => value,
        };
        object.store().set(name, value);
        Ok(())
    }

    /// `$this->$name(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the method throws; PHP's `Error` for an undefined method.
    pub fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let object = self.user()?;
        object
            .run(name, arguments)
            .unwrap_or_else(|| Err(undefined(&object.class.info.name, name)))
    }

    /// `self::$name(...$arguments)` or `static::$name(...)` for a static
    /// method.
    ///
    /// # Errors
    ///
    /// What the method throws.
    pub fn call_static(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        crate::callable::call_static(self.class.name(), name, arguments)
    }

    /// `parent::$name(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the method throws; PHP's `Error` when the parent has none.
    pub fn parent(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let Some(parent) = self.class.info.parent().and_then(crate::class) else {
            return Err(undefined(self.class.name(), name));
        };
        let Some((declaring, body)) = parent.find_body(name) else {
            return Err(undefined(&parent.info.name, name));
        };
        let method = parent
            .info
            .get_method(name)
            .cloned()
            .unwrap_or_else(|| MethodInfo::new(name));
        run_body(self.object, &declaring, &body, &method, arguments, &[])
    }
}

pub(crate) fn undefined(class: &str, method: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!(
            "Call to undefined method {}::{method}()",
            display_class_name(class)
        ),
        0,
    )
}

/// The arguments with the defaults of the parameters they leave out, a
/// variadic parameter's rest as one array. The last arguments are the named
/// ones a variadic parameter collects, `names` their names.
fn bind(
    class: &UserClass,
    method: &MethodInfo,
    arguments: &[Value],
    names: &[String],
) -> Result<Vec<Value>, Thrown> {
    let is_constructor = method.name.eq_ignore_ascii_case("__construct");
    let mut bound = Vec::with_capacity(method.parameters.len());
    for (index, parameter) in method.parameters.iter().enumerate() {
        if parameter.kind == ParameterKind::Variadic {
            let rest = arguments.get(index..).unwrap_or(&[]);
            let (positional, keyed) = rest.split_at(rest.len().saturating_sub(names.len()));
            let mut values = PhpArray::list(positional.iter().cloned());
            for (name, value) in names.iter().zip(keyed) {
                values.insert(name.as_str(), value.clone());
            }
            bound.push(Value::Array(values));
            break;
        }
        let created = class
            .creates_default(&parameter.name)
            .filter(|_| is_constructor);
        bound.push(match (arguments.get(index), created) {
            (Some(argument), _) => argument.clone(),
            (None, Some(create)) => create()?,
            (None, None) => parameter.default.clone().unwrap_or(Value::Null),
        });
    }
    Ok(bound)
}

/// Runs `body` of `method` (declared by `class`) on `object`.
pub(crate) fn run_body(
    object: Option<&UserObject>,
    class: &Arc<UserClass>,
    body: &Body,
    method: &MethodInfo,
    arguments: &[Value],
    names: &[String],
) -> Result<Value, Thrown> {
    let this = This { object, class };
    let bound = bind(class, method, arguments, names)?;
    if method.name.eq_ignore_ascii_case("__construct") {
        for (parameter, value) in method.parameters.iter().zip(&bound) {
            if class.promoted.contains(&parameter.name) {
                // The assignment runs the property's set hook, if any.
                let hooked = object.and_then(|o| o.hook(&parameter.name, Some(value.clone())));
                match hooked {
                    Some(result) => drop(result?),
                    None => this.set(&parameter.name, value.clone())?,
                }
            }
        }
    }
    match body {
        Body::Rust(f) => f(&this, &bound),
        Body::Statements(statements) => {
            let eval = |expr: &Expr| -> Result<Value, Thrown> {
                Ok(match expr {
                    Expr::This(name) => this.get(name)?,
                    Expr::Var(name) if name == "this" => Value::Object(this.object()?),
                    Expr::Var(name) => method
                        .parameters
                        .iter()
                        .position(|p| &p.name == name)
                        .and_then(|i| bound.get(i).cloned())
                        .unwrap_or(Value::Null),
                    Expr::Value(value) => value.clone(),
                })
            };
            for statement in statements {
                match statement {
                    Stmt::Return(None) => return Ok(Value::Null),
                    Stmt::Return(Some(expr)) => return eval(expr),
                    Stmt::Assign(name, expr) => this.set(name, eval(expr)?)?,
                    Stmt::Push(name, expr) => {
                        let value = eval(expr)?;
                        let mut list = match this.get(name)? {
                            Value::Array(list) => list,
                            _ => PhpArray::new(),
                        };
                        list.push(value).ok();
                        this.set(name, Value::Array(list))?;
                    }
                    Stmt::Parent(name, arguments) => {
                        let arguments =
                            arguments.iter().map(eval).collect::<Result<Vec<_>, _>>()?;
                        this.parent(name, &arguments)?;
                    }
                }
            }
            Ok(Value::Null)
        }
    }
}

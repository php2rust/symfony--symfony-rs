//! Port of `MapEntity`: indicates that a controller argument should
//! receive an entity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Attribute/MapEntity.php

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_persistence::php_reflection::{class_exists, interface_exists};
use symfony_http_kernel::argument_resolver::VALUE_RESOLVER_CLASS;

use crate::argument_resolver::entity_value_resolver::ENTITY_VALUE_RESOLVER;

/// `MapEntity::class`.
pub const MAP_ENTITY: &str = "Symfony\\Bridge\\Doctrine\\Attribute\\MapEntity";

/// The `$expr` of a [`MapEntity`]: how to fetch the entity.
#[derive(Debug, Clone)]
pub enum MapEntityExpr {
    /// An expression of the `ExpressionLanguage` component: any request
    /// attribute is a variable, and the entity repository is `repository`.
    Expression(String),
    /// A closure: it gets the request (a `RequestObject`) or the console
    /// input (an `InputObject`), then the entity repository.
    Closure(Closure, Value),
}

impl MapEntityExpr {
    /// `static fn ($context, $repository) => ...`.
    pub fn closure(
        closure: impl Fn(&Value, &Value) -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        Self::of_closure(Closure::throwing(move |arguments| {
            let argument = |index: usize| arguments.get(index).unwrap_or(&Value::Null);
            closure(argument(0), argument(1))
        }))
    }

    /// A PHP closure.
    #[must_use]
    pub fn of_closure(closure: Closure) -> Self {
        let object = Value::new_object(closure.clone());
        Self::Closure(closure, object)
    }

    /// `string|\Closure $expr` of a PHP value.
    fn of(value: &Value) -> Option<Self> {
        if let Some(closure) = value
            .as_object()
            .and_then(|object| object.downcast_ref::<Closure>())
        {
            return Some(Self::Closure(closure.clone(), value.clone()));
        }
        string(value).map(Self::Expression)
    }

    fn to_value(&self) -> Value {
        match self {
            Self::Expression(expression) => Value::string(expression.as_str()),
            Self::Closure(_, object) => object.clone(),
        }
    }
}

impl PartialEq for MapEntityExpr {
    /// `===`: closures are equal when they are the same object.
    fn eq(&self, other: &Self) -> bool {
        self.to_value().identical(&other.to_value())
    }
}

impl From<&str> for MapEntityExpr {
    fn from(expression: &str) -> Self {
        Self::Expression(expression.to_owned())
    }
}

/// `#[MapEntity]` (`extends ValueResolver`).
#[derive(Debug, Clone, PartialEq)]
pub struct MapEntity {
    /// The entity class.
    pub class: Option<String>,
    /// The object manager used to retrieve the entity.
    pub object_manager: Option<String>,
    /// An expression or a closure to fetch the entity.
    pub expr: Option<MapEntityExpr>,
    /// Route placeholder name => Doctrine property name, for `findOneBy()`
    /// or `findBy()`.
    pub mapping: Option<PhpArray>,
    /// The properties that are not used in `findOneBy()` or `findBy()`.
    pub exclude: Option<Vec<String>>,
    /// Whether to prevent null values from being used as parameters.
    pub strip_null: Option<bool>,
    /// `array|string|null $id`.
    pub id: Value,
    /// Whether to always fetch the entity from the database.
    pub evict_cache: Option<bool>,
    /// `ValueResolver::$disabled`.
    pub disabled: bool,
    /// `ValueResolver::$resolver`.
    pub resolver: String,
    /// The message of the `NotFoundHttpException`.
    pub message: Option<String>,
}

impl Default for MapEntity {
    fn default() -> Self {
        Self {
            class: None,
            object_manager: None,
            expr: None,
            mapping: None,
            exclude: None,
            strip_null: None,
            id: Value::Null,
            evict_cache: None,
            disabled: false,
            resolver: ENTITY_VALUE_RESOLVER.to_owned(),
            message: None,
        }
    }
}

/// The parameters of the constructor, in order.
const PARAMETERS: [&str; 11] = [
    "class",
    "objectManager",
    "expr",
    "mapping",
    "exclude",
    "stripNull",
    "id",
    "evictCache",
    "disabled",
    "resolver",
    "message",
];

impl MapEntity {
    /// `new MapEntity(...)` with these options.
    ///
    /// # Errors
    ///
    /// A `LogicException` when `id` is used with `mapping` or `exclude`.
    pub fn validated(mut self) -> Result<Self, Thrown> {
        self.self_validate()?;
        Ok(self)
    }

    /// `new MapEntity(...$arguments)`: positional or named arguments.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an argument of a wrong type, or what
    /// [`Self::new`] throws.
    pub fn from_arguments(arguments: &PhpArray) -> Result<Self, Thrown> {
        let mut map_entity = Self::default();
        for (position, name) in PARAMETERS.iter().enumerate() {
            let value = arguments
                .get(&Key::from(*name))
                .or_else(|| arguments.get(&Key::Int(i64::try_from(position).unwrap_or(i64::MAX))))
                .cloned()
                .unwrap_or_default();
            if value.is_null() {
                continue;
            }
            let wrong = || type_error(position, name, &value);
            match *name {
                "class" => map_entity.class = Some(string(&value).ok_or_else(wrong)?),
                "objectManager" => {
                    map_entity.object_manager = Some(string(&value).ok_or_else(wrong)?);
                }
                "expr" => map_entity.expr = Some(MapEntityExpr::of(&value).ok_or_else(wrong)?),
                "mapping" => match &value {
                    Value::Array(array) => map_entity.mapping = Some(array.clone()),
                    _ => return Err(wrong()),
                },
                "exclude" => match &value {
                    Value::Array(array) => {
                        map_entity.exclude = Some(
                            array
                                .iter()
                                .map(|(_, value)| string(value).unwrap_or_default())
                                .collect(),
                        );
                    }
                    _ => return Err(wrong()),
                },
                "stripNull" => map_entity.strip_null = Some(value.is_truthy()),
                "id" => match &value {
                    Value::Array(_) | Value::String(_) => map_entity.id = value.clone(),
                    _ => return Err(wrong()),
                },
                "evictCache" => map_entity.evict_cache = Some(value.is_truthy()),
                "disabled" => map_entity.disabled = value.is_truthy(),
                "resolver" => map_entity.resolver = string(&value).ok_or_else(wrong)?,
                _ => map_entity.message = Some(string(&value).ok_or_else(wrong)?),
            }
        }
        map_entity.validated()
    }

    /// `withDefaults($defaults, $class)`.
    ///
    /// # Errors
    ///
    /// What [`Self::new`] throws.
    pub fn with_defaults(&self, defaults: &Self, class: Option<&str>) -> Result<Self, Thrown> {
        let mut clone = self.clone();
        if clone.class.is_none() {
            let class = class.unwrap_or_default();
            clone.class =
                (class_exists(class) || interface_exists(class)).then(|| class.to_owned());
        }
        if clone.object_manager.is_none() {
            clone.object_manager.clone_from(&defaults.object_manager);
        }
        if clone.expr.is_none() {
            clone.expr.clone_from(&defaults.expr);
        }
        if clone.mapping.is_none() {
            clone.mapping.clone_from(&defaults.mapping);
        }
        if clone.exclude.is_none() {
            clone.exclude = Some(defaults.exclude.clone().unwrap_or_default());
        }
        if clone.strip_null.is_none() {
            clone.strip_null = Some(defaults.strip_null.unwrap_or(false));
        }
        if clone.id.is_null() {
            clone.id = defaults.id.clone();
        }
        if clone.evict_cache.is_none() {
            clone.evict_cache = Some(defaults.evict_cache.unwrap_or(false));
        }
        if clone.message.is_none() {
            clone.message.clone_from(&defaults.message);
        }
        clone.self_validate()?;

        Ok(clone)
    }

    /// `selfValidate()`.
    fn self_validate(&mut self) -> Result<(), Thrown> {
        if !self.id.is_truthy() {
            return Ok(());
        }
        if self
            .mapping
            .as_ref()
            .is_some_and(|mapping| !mapping.is_empty())
        {
            return Err(Thrown::new(
                "LogicException",
                "The \"id\" and \"mapping\" options cannot be used together on #[MapEntity] attributes.",
                0,
            ));
        }
        if self
            .exclude
            .as_ref()
            .is_some_and(|exclude| !exclude.is_empty())
        {
            return Err(Thrown::new(
                "LogicException",
                "The \"id\" and \"exclude\" options cannot be used together on #[MapEntity] attributes.",
                0,
            ));
        }
        self.mapping = Some(PhpArray::new());
        Ok(())
    }

    /// The attribute as a PHP object.
    #[must_use]
    pub fn object(self) -> Value {
        Value::new_object(self)
    }

    /// The `MapEntity` a value is.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }
}

/// `(string) $value` of a string or a number.
fn string(value: &Value) -> Option<String> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) => value
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn type_error(position: usize, name: &str, value: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{MAP_ENTITY}::__construct(): Argument #{} (${name}) is not of the expected type, {} given",
            position + 1,
            value.debug_type()
        ),
        0,
    )
}

fn optional_string(value: Option<&String>) -> Value {
    value.map_or(Value::Null, |s| Value::string(s.as_str()))
}

fn optional_bool(value: Option<bool>) -> Value {
    value.map_or(Value::Null, Value::Bool)
}

impl PhpObject for MapEntity {
    fn class(&self) -> &str {
        MAP_ENTITY
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("resolver", Value::string(self.resolver.as_str()));
        properties.insert("disabled", Value::Bool(self.disabled));
        properties.insert("class", optional_string(self.class.as_ref()));
        properties.insert(
            "objectManager",
            optional_string(self.object_manager.as_ref()),
        );
        properties.insert(
            "expr",
            self.expr
                .as_ref()
                .map_or(Value::Null, MapEntityExpr::to_value),
        );
        properties.insert(
            "mapping",
            self.mapping.clone().map_or(Value::Null, Value::Array),
        );
        properties.insert(
            "exclude",
            self.exclude.as_ref().map_or(Value::Null, |exclude| {
                Value::Array(PhpArray::list(
                    exclude.iter().map(|s| Value::string(s.as_str())),
                ))
            }),
        );
        properties.insert("stripNull", optional_bool(self.strip_null));
        properties.insert("id", self.id.clone());
        properties.insert("evictCache", optional_bool(self.evict_cache));
        properties.insert("message", optional_string(self.message.as_ref()));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(MAP_ENTITY) || class.eq_ignore_ascii_case(VALUE_RESOLVER_CLASS)
    }
}

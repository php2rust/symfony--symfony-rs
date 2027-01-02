//! The methods of a type and the factory methods of `Type`, called by
//! name by PHP-style code.
//!
//! Not there: `getMismatches()`, and a callable that is not a closure.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::{Closure, EnumCase};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::{BuiltinType, Identifier, IsList, ShapeItem, Traversal, Type};
use crate::{Exception, TypeIdentifier, TypeValue};

/// What a PHP method gives or throws.
type Outcome = Result<Value, Thrown>;

const NAMESPACE: &str = "Symfony\\Component\\TypeInfo\\";
const TYPE: &str = "Symfony\\Component\\TypeInfo\\Type";

/// The exception as PHP code sees it.
pub(crate) fn to_thrown(exception: &Exception) -> Thrown {
    match exception {
        Exception::Thrown(thrown) => thrown.clone(),
        other => Thrown::new(other.class(), other.message(), 0),
    }
}

/// A type as a PHP value.
pub(crate) fn value(ty: Type) -> Value {
    TypeValue(ty).value()
}

fn values<'a>(types: impl IntoIterator<Item = &'a Type>) -> Value {
    PhpArray::list(types.into_iter().cloned().map(value)).into()
}

fn made(ty: Result<Type, Exception>) -> Outcome {
    ty.map(value).map_err(|error| to_thrown(&error))
}

/// The arguments of a method for its errors.
struct Arguments<'a> {
    method: &'a str,
    given: &'a [Value],
}

impl<'a> Arguments<'a> {
    fn wrong(&self, index: usize, expected: &str) -> Thrown {
        let given = self.given.get(index).unwrap_or(&Value::Null);
        let message = format!(
            "{TYPE}::{}(): Argument #{} must be of type {expected}, {} given",
            self.method,
            index + 1,
            given.debug_type()
        );
        Thrown::new("TypeError", message, 0)
    }

    /// `?Type $type = null`.
    fn optional(&self, index: usize) -> Result<Option<Type>, Thrown> {
        match self.given.get(index) {
            None | Some(Value::Null) => Ok(None),
            Some(given) => match TypeValue::of(given) {
                Some(ty) => Ok(Some(ty.clone())),
                None => Err(self.wrong(index, &format!("?{TYPE}"))),
            },
        }
    }

    /// `Type $type`.
    fn ty(&self, index: usize) -> Result<Type, Thrown> {
        let given = self.given.get(index).and_then(TypeValue::of);
        given.cloned().ok_or_else(|| self.wrong(index, TYPE))
    }

    /// `Type ...$types`.
    fn rest(&self, from: usize) -> Result<Vec<Type>, Thrown> {
        (from..self.given.len())
            .map(|index| self.ty(index))
            .collect()
    }

    fn truthy(&self, index: usize, default: bool) -> bool {
        self.given.get(index).map_or(default, Value::is_truthy)
    }

    fn text(&self, index: usize) -> Result<String, Thrown> {
        let text = self.given.get(index).and_then(Value::to_php_string);
        text.map(|text| text.to_string_lossy().into_owned())
            .ok_or_else(|| self.wrong(index, "string"))
    }

    fn closure(&self, index: usize) -> Result<&'a Closure, Thrown> {
        let given = self.given.get(index).and_then(Value::as_object);
        given
            .and_then(|closure| closure.downcast_ref())
            .ok_or_else(|| self.wrong(index, "callable"))
    }

    /// `array<array-key, array{type: Type, optional?: bool}|Type> $shape`.
    fn shape(&self, index: usize) -> Result<Vec<(Key, ShapeItem)>, Thrown> {
        let given = self.given.get(index).and_then(Value::as_array);
        let shape = given.ok_or_else(|| self.wrong(index, "array"))?;
        let item = |given: &Value| {
            if let Some(ty) = TypeValue::of(given) {
                return Some(ShapeItem::new(ty.clone(), false));
            }
            let item = given.as_array()?;
            let ty = TypeValue::of(item.get(&"type".into())?)?;
            let optional = item.get(&"optional".into()).is_some_and(Value::is_truthy);
            Some(ShapeItem::new(ty.clone(), optional))
        };
        shape
            .iter()
            .map(|(key, given)| {
                let item = item(given).ok_or_else(|| self.wrong(index, "array"))?;
                Ok((key.clone(), item))
            })
            .collect()
    }
}

const fn as_list(given: bool) -> IsList {
    if given { IsList::Yes } else { IsList::No }
}

/// The identifier of a case of the enum `TypeIdentifier`.
fn identifier_of(value: &Value) -> Option<TypeIdentifier> {
    let case = value.as_object()?.downcast_ref::<EnumCase>()?;
    let text = case.value()?.to_php_string()?;
    TypeIdentifier::try_from_value(&text.to_string_lossy())
}

/// `Type::$method(...$arguments)`; `None` when `Type` has not the method.
pub(crate) fn call_static(method: &str, given: &[Value]) -> Option<Outcome> {
    let arguments = Arguments { method, given };
    let name = method.to_ascii_lowercase();
    if name != "object"
        && given.is_empty()
        && let Some(identifier) = TypeIdentifier::try_from_value(&name)
        && !matches!(identifier, TypeIdentifier::Array | TypeIdentifier::Iterable)
    {
        return Some(Ok(value(Type::builtin(identifier))));
    }
    factory(&name, &arguments).transpose()
}

fn factory(method: &str, arguments: &Arguments<'_>) -> Result<Option<Value>, Thrown> {
    let given = arguments.given;
    let ty = match method {
        "builtin" => match given.first().and_then(identifier_of) {
            Some(identifier) => Ok(Type::builtin(identifier)),
            None => Type::builtin_named(&arguments.text(0)?)
                .map_err(|error| Exception::Thrown(Thrown::new("ValueError", error.0, 0))),
        },
        "collection" => Type::collection(
            arguments.ty(0)?,
            arguments.optional(1)?,
            arguments.optional(2)?,
            as_list(arguments.truthy(3, false)),
        ),
        "array" => Type::array(
            arguments.optional(0)?,
            arguments.optional(1)?,
            as_list(arguments.truthy(2, false)),
        ),
        "iterable" => Type::iterable(arguments.optional(0)?, arguments.optional(1)?),
        "list" => Type::list(arguments.optional(0)?),
        "dict" => Type::dict(arguments.optional(0)?),
        "arrayshape" => Type::array_shape(
            arguments.shape(0)?,
            arguments.truthy(1, true),
            arguments.optional(2)?,
            arguments.optional(3)?,
        ),
        "arraykey" => Ok(Type::array_key()),
        "object" if given.first().is_none_or(Value::is_null) => Ok(Type::object()),
        "object" => Ok(Type::object_of(&arguments.text(0)?)),
        "objectshape" => Ok(Type::object_shape(arguments.shape(0)?)),
        "enum" => {
            let backing_type = match arguments.optional(1)? {
                None => None,
                Some(Type::Builtin(ty)) => Some(ty),
                Some(_) => return Err(arguments.wrong(1, "?BuiltinType")),
            };
            Type::enum_of(&arguments.text(0)?, backing_type)
        }
        "generic" => Type::generic(arguments.ty(0)?, arguments.rest(1)?),
        "template" => Ok(Type::template(&arguments.text(0)?, arguments.optional(1)?)),
        "union" => Type::union(arguments.rest(0)?),
        "intersection" => Type::intersection(arguments.rest(0)?),
        "nullable" => Type::nullable(arguments.ty(0)?),
        "fromvalue" => Type::from_value(given.first().unwrap_or(&Value::Null)),
        _ => return Ok(None),
    };
    made(ty).map(Some)
}

/// `TypeIdentifier::$method(...$arguments)`.
pub(crate) fn call_identifier(method: &str) -> Option<Value> {
    let case = |identifier: &TypeIdentifier| {
        TypeIdentifier::php_case(&identifier.value().to_ascii_uppercase())
    };
    match method.to_ascii_lowercase().as_str() {
        "values" => {
            Some(PhpArray::list(TypeIdentifier::values().into_iter().map(Value::from)).into())
        }
        "cases" => Some(PhpArray::list(TypeIdentifier::CASES.iter().filter_map(case)).into()),
        _ => None,
    }
}

impl Type {
    /// The parents and the interfaces of the PHP class.
    const fn php_parents(&self) -> &'static [&'static str] {
        match self {
            Self::Builtin(_) | Self::Object(_) | Self::ObjectShape(_) => &[],
            Self::Enum(_) => &["Type\\ObjectType"],
            Self::BackedEnum(_) => &["Type\\EnumType", "Type\\ObjectType"],
            Self::Generic(_) | Self::Collection(_) | Self::Template(_) => {
                &["Type\\WrappingTypeInterface"]
            }
            Self::ArrayShape(_) => &["Type\\CollectionType", "Type\\WrappingTypeInterface"],
            Self::Union(_) | Self::Intersection(_) => &["Type\\CompositeTypeInterface"],
            Self::Nullable(_) => &[
                "Type\\UnionType",
                "Type\\CompositeTypeInterface",
                "Type\\WrappingTypeInterface",
            ],
        }
    }

    /// `$type instanceof $class`.
    pub(crate) fn php_instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let parents = self.php_parents().iter();
        ["Stringable", TYPE, self.php_class()]
            .iter()
            .any(|name| name.eq_ignore_ascii_case(class))
            || class
                .get(..NAMESPACE.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(NAMESPACE))
                && parents
                    .clone()
                    .any(|name| name.eq_ignore_ascii_case(&class[NAMESPACE.len()..]))
    }

    /// The names of the methods of the PHP class.
    pub(crate) fn php_methods(&self) -> Vec<&'static str> {
        let mut methods = vec![
            "isSatisfiedBy",
            "isIdentifiedBy",
            "isNullable",
            "accepts",
            "map",
            "traverse",
            "__toString",
        ];
        if self.get_type_identifier().is_some() {
            methods.push("getTypeIdentifier");
        }
        if self.get_class_name().is_some() {
            methods.push("getClassName");
        }
        if self.is_composite() {
            methods.extend(["getTypes", "composedTypesAreSatisfiedBy"]);
        }
        if self.get_wrapped_type().is_some() {
            methods.extend(["getWrappedType", "wrappedTypeIsSatisfiedBy"]);
        }
        if self.as_collection().is_some() {
            methods.extend(["isList", "getCollectionKeyType", "getCollectionValueType"]);
        }
        methods.extend(match self {
            Self::BackedEnum(_) => &["getBackingType"][..],
            Self::Generic(_) => &["getVariableTypes"],
            Self::Template(_) => &["getName", "getBound"],
            Self::ObjectShape(_) => &["getShape"],
            Self::ArrayShape(_) => &[
                "getShape",
                "isSealed",
                "getExtraKeyType",
                "getExtraValueType",
            ],
            _ => &[],
        });
        methods
    }

    /// `$type->$method(...$arguments)`; `None` when the class has not the
    /// method.
    pub(crate) fn php_call(&self, method: &str, given: &[Value]) -> Option<Outcome> {
        let method = self
            .php_methods()
            .into_iter()
            .find(|name| name.eq_ignore_ascii_case(method))?;
        let arguments = Arguments { method, given };
        Some(match method {
            "isSatisfiedBy" | "composedTypesAreSatisfiedBy" | "wrappedTypeIsSatisfiedBy" => {
                self.satisfies(method, &arguments)
            }
            "isIdentifiedBy" => self.identified_by(&arguments),
            "accepts" => self
                .accepts(given.first().unwrap_or(&Value::Null))
                .map(Value::from),
            "map" => self.mapped(&arguments),
            _ => Ok(self.part(method, &arguments)),
        })
    }

    fn satisfies(&self, method: &str, arguments: &Arguments<'_>) -> Outcome {
        let specification = arguments.closure(0)?;
        let mut specification = |ty: &Self| {
            let given = value(ty.clone());
            specification.call(&[given]).map(|is| is.is_truthy())
        };
        match method {
            "isSatisfiedBy" => self.satisfied(&mut specification),
            "composedTypesAreSatisfiedBy" => self.composed_satisfied(&mut specification),
            _ => self.wrapped_satisfied(&mut specification),
        }
        .map(Value::from)
    }

    fn identified_by(&self, arguments: &Arguments<'_>) -> Outcome {
        let mut names = Vec::new();
        for (index, given) in arguments.given.iter().enumerate() {
            names.push(match identifier_of(given) {
                Some(identifier) => Err(identifier),
                None => Ok(arguments.text(index)?),
            });
        }
        let identifiers: Vec<Identifier<'_>> = names
            .iter()
            .map(|name| match name {
                Ok(name) => Identifier::Name(name),
                Err(identifier) => Identifier::Type(*identifier),
            })
            .collect();
        Ok(self.is_identified_by(&identifiers).into())
    }

    fn mapped(&self, arguments: &Arguments<'_>) -> Outcome {
        let mapper = arguments.closure(0)?;
        let mut failure = None;
        let result = self.map(&mut |ty| {
            if failure.is_some() {
                return ty;
            }
            match mapper.call(&[value(ty.clone())]) {
                Ok(given) => TypeValue::of(&given).cloned().unwrap_or(ty),
                Err(thrown) => {
                    failure = Some(thrown);
                    ty
                }
            }
        });
        failure.map_or_else(|| made(result), Err)
    }

    /// The methods that give a part of the type.
    fn part(&self, method: &str, arguments: &Arguments<'_>) -> Value {
        let optional = |ty: Option<&Self>| ty.cloned().map_or(Value::Null, value);
        match (method, self) {
            ("__toString", _) => self.to_string().into(),
            ("isNullable", _) => self.is_nullable().into(),
            ("traverse", _) => {
                let traversal = match (arguments.truthy(0, true), arguments.truthy(1, true)) {
                    (true, true) => Traversal::All,
                    (true, false) => Traversal::Composite,
                    (false, true) => Traversal::Wrapped,
                    (false, false) => Traversal::None,
                };
                values(&self.traverse(traversal))
            }
            ("getTypeIdentifier", _) => self
                .get_type_identifier()
                .and_then(|identifier| {
                    TypeIdentifier::php_case(&identifier.value().to_ascii_uppercase())
                })
                .unwrap_or_default(),
            ("getClassName", _) => self.get_class_name().map_or(Value::Null, Value::from),
            ("getTypes", _) => values(self.get_types().unwrap_or_default()),
            ("getWrappedType", _) => optional(self.get_wrapped_type()),
            ("getBackingType", Self::BackedEnum(ty)) => value(Self::Builtin(ty.get_backing_type())),
            ("getVariableTypes", Self::Generic(ty)) => values(ty.get_variable_types()),
            ("getName", Self::Template(ty)) => ty.get_name().into(),
            ("getBound", Self::Template(ty)) => value(ty.get_bound().clone()),
            ("getShape", Self::ObjectShape(ty)) => crate::php_state::shape(ty.get_shape()),
            ("getShape", Self::ArrayShape(ty)) => crate::php_state::shape(ty.get_shape()),
            ("isSealed", Self::ArrayShape(ty)) => ty.is_sealed().into(),
            ("getExtraKeyType", Self::ArrayShape(ty)) => optional(ty.get_extra_key_type()),
            ("getExtraValueType", Self::ArrayShape(ty)) => optional(ty.get_extra_value_type()),
            _ => self.as_collection().map_or(Value::Null, |ty| match method {
                "isList" => ty.is_list().into(),
                "getCollectionKeyType" => value(ty.get_collection_key_type()),
                _ => value(ty.get_collection_value_type()),
            }),
        }
    }
}

/// `new $class(...$arguments)` of a type class; `None` for another class.
pub(crate) fn construct(class: &str, given: &[Value]) -> Option<Outcome> {
    let class = class.trim_start_matches('\\');
    let short = class.strip_prefix(NAMESPACE)?.strip_prefix("Type\\")?;
    let arguments = Arguments {
        method: short,
        given,
    };
    let make = || -> Result<Option<Type>, Thrown> {
        Ok(Some(match short {
            "BuiltinType" => {
                let identifier = given.first().and_then(identifier_of);
                let identifier = identifier.ok_or_else(|| arguments.wrong(0, "TypeIdentifier"))?;
                Type::Builtin(BuiltinType::new(identifier))
            }
            "ObjectType" => Type::object_of(&arguments.text(0)?),
            "CollectionType" => Type::collection(
                arguments.ty(0)?,
                None,
                None,
                as_list(arguments.truthy(1, false)),
            )
            .map_err(|error| to_thrown(&error))?,
            _ => return Ok(None),
        }))
    };
    make().map(|ty| ty.map(value)).transpose()
}

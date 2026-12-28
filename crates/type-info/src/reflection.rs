//! The subjects a type resolver takes (`mixed $subject`): PHP's
//! reflection objects as views of [`php2rs_compatibility_tools::value::reflection`]
//! declarations, a type string, or any other value.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Type,
};

/// A function or a method (`ReflectionFunctionAbstract`).
#[derive(Debug, Clone, Copy)]
pub enum Function<'a> {
    /// `ReflectionMethod`: `method.class` is its declaring class.
    Method(&'a MethodInfo),
    /// `ReflectionFunction`: a function, or a closure and the class it
    /// is bound to (`getClosureScopeClass()`).
    Function {
        function: &'a MethodInfo,
        scope_class: Option<&'a str>,
    },
}

impl<'a> Function<'a> {
    pub const fn info(self) -> &'a MethodInfo {
        match self {
            Self::Method(method)
            | Self::Function {
                function: method, ..
            } => method,
        }
    }

    /// `getName()`.
    pub fn name(self) -> &'a str {
        &self.info().name
    }

    /// The declaring class of a method.
    pub fn declaring_class(self) -> Option<&'a str> {
        match self {
            Self::Method(method) => Some(&method.class),
            Self::Function { .. } => None,
        }
    }
}

/// A subject of `TypeResolverInterface::resolve()`.
#[derive(Debug, Clone, Copy)]
pub enum Subject<'a> {
    /// A type string, for `StringTypeResolver`.
    String(&'a str),
    /// A `ReflectionType`: `ReflectionNamedType`, `ReflectionUnionType`
    /// or `ReflectionIntersectionType`.
    Type(&'a Type),
    /// `ReflectionClass`.
    Class(&'a ClassInfo),
    /// `ReflectionProperty`: `property.class` is its declaring class.
    Property(&'a PropertyInfo),
    /// `ReflectionParameter` of a function or method.
    Parameter {
        function: Function<'a>,
        parameter: &'a ParameterInfo,
    },
    /// `ReflectionMethod` or `ReflectionFunction`.
    Function(Function<'a>),
    /// Any other value.
    Value(&'a Value),
}

impl Subject<'_> {
    /// `get_debug_type($subject)`.
    pub fn debug_type(&self) -> String {
        match self {
            Self::String(_) => "string".to_owned(),
            Self::Type(ty) => reflection_type_class(ty).to_owned(),
            Self::Class(_) => "ReflectionClass".to_owned(),
            Self::Property(_) => "ReflectionProperty".to_owned(),
            Self::Parameter { .. } => "ReflectionParameter".to_owned(),
            Self::Function(Function::Method(_)) => "ReflectionMethod".to_owned(),
            Self::Function(Function::Function { .. }) => "ReflectionFunction".to_owned(),
            Self::Value(value) => value.debug_type(),
        }
    }
}

/// The class of `ReflectionType` PHP gives for a declared type:
/// `?T` and `T|null` are a `ReflectionNamedType`.
pub fn reflection_type_class(ty: &Type) -> &'static str {
    match ty {
        Type::Named(_) => "ReflectionNamedType",
        Type::Intersection(_) => "ReflectionIntersectionType",
        Type::Union(_) if named(ty).is_some() => "ReflectionNamedType",
        Type::Union(_) => "ReflectionUnionType",
    }
}

/// `ReflectionNamedType::getName()` and `allowsNull()` of a type PHP
/// reflects as a named type; `None` for a union or an intersection.
pub fn named(ty: &Type) -> Option<(&str, bool)> {
    match ty {
        Type::Named(name) => Some((name, name == "null" || name == "mixed")),
        Type::Intersection(_) => None,
        Type::Union(members) => {
            let others: Vec<&Type> = members
                .iter()
                .filter(|m| !matches!(m, Type::Named(n) if n == "null"))
                .collect();
            match others.as_slice() {
                [Type::Named(name)] => Some((name, true)),
                _ => None,
            }
        }
    }
}

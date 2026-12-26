//! Port of Symfony\Component\Console\Attribute\Reflection\ReflectionMember.php:
//! a parameter or a property, as the console attributes read it.
//!
//! PHP reflects the parameters of a command's callable. Here the callable
//! declares what reflection would report ([`Function`]: its name, its
//! class, the object it is bound to and its [`Parameter`]s, each a
//! [`ParameterInfo`] with the attributes on it), and the member reads
//! that declaration. A declared attribute is the attribute object PHP's
//! `newInstance()` makes ([`MemberAttribute`]). A property of a
//! `#[MapInput]` class is a member too ([`ReflectionMember::property`]):
//! its declaration is a [`Parameter`] of the property's name, type,
//! default value and attributes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/Reflection/ReflectionMember.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::{ParameterInfo, ParameterKind, Type};
use symfony_string::{AbstractString, UnicodeString};

use super::doc_block_type_resolver::FileContext;
use crate::attribute::argument::Argument;
use crate::attribute::ask::Ask;
use crate::attribute::ask_choice::AskChoice;
use crate::attribute::map_input::MapInput;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::value_resolver::ValueResolver;

/// An attribute on a parameter, as its `newInstance()`.
#[derive(Clone)]
pub enum MemberAttribute {
    /// `#[Argument]`.
    Argument(Argument),
    /// `#[Option]`.
    Option(OptionAttribute),
    /// `#[ValueResolver]` (or a subclass of it).
    ValueResolver(ValueResolver),
    /// `#[MapInput]`.
    MapInput(MapInput),
    /// `#[Ask]`.
    Ask(Ask),
    /// `#[AskChoice]`.
    AskChoice(AskChoice),
    /// Another attribute: its class and its object.
    Other {
        /// The attribute's class.
        class: String,
        /// The attribute object.
        object: Value,
    },
}

impl std::fmt::Debug for MemberAttribute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Argument(_) => f.write_str("#[Argument]"),
            Self::Option(_) => f.write_str("#[Option]"),
            Self::ValueResolver(r) => write!(f, "#[ValueResolver({:?})]", r.resolver),
            Self::MapInput(_) => f.write_str("#[MapInput]"),
            Self::Ask(_) => f.write_str("#[Ask]"),
            Self::AskChoice(_) => f.write_str("#[AskChoice]"),
            Self::Other { class, .. } => write!(f, "#[{class}]"),
        }
    }
}

/// A declared parameter of a command's callable: what
/// `ReflectionParameter` reports, and its attributes.
#[derive(Debug, Clone)]
pub struct Parameter {
    /// Its name, type, kind and default value.
    pub info: ParameterInfo,
    /// Its attributes, in declaration order.
    pub attributes: Vec<MemberAttribute>,
    /// The doc comment that has its type: the function's (`@param`), or
    /// the property's (`@var`).
    pub doc_comment: Option<String>,
    /// For a promoted property, the constructor's doc comment (`@param`).
    pub constructor_doc_comment: Option<String>,
    /// The namespace and the imports of the file that declares it.
    pub file: Option<Arc<FileContext>>,
}

impl Parameter {
    /// A required parameter without a type or attributes.
    pub fn new(name: &str) -> Self {
        Self {
            info: ParameterInfo::new(name),
            attributes: Vec::new(),
            doc_comment: None,
            constructor_doc_comment: None,
            file: None,
        }
    }

    /// The parameter with the declared type `ty` (`int`, `?string`,
    /// `bool|string`, a class name).
    ///
    /// # Panics
    ///
    /// When `ty` is not a type declaration: declarations are written in
    /// source, so this is a programming error.
    #[must_use]
    pub fn typed(mut self, ty: &str) -> Self {
        self.info = self.info.typed(ty);
        self
    }

    /// The parameter with the default value `default`.
    #[must_use]
    pub fn optional(mut self, default: impl Into<Value>) -> Self {
        self.info = self.info.optional(default.into());
        self
    }

    /// The parameter as `...$name`.
    #[must_use]
    pub fn variadic(mut self) -> Self {
        self.info = self.info.variadic();
        self
    }

    /// The parameter with the doc comment of its function, or the
    /// property with its own: `/** @param list<Suit> $suits */`.
    #[must_use]
    pub fn documented(mut self, doc_comment: &str) -> Self {
        self.doc_comment = Some(doc_comment.to_owned());
        self
    }

    /// The promoted property with the doc comment of the constructor.
    #[must_use]
    pub fn promoted_by(mut self, constructor_doc_comment: &str) -> Self {
        self.constructor_doc_comment = Some(constructor_doc_comment.to_owned());
        self
    }

    /// The parameter as a file of this namespace and these imports
    /// declares it, which the names in the doc comment are read with.
    #[must_use]
    pub fn in_file(mut self, file: &Arc<FileContext>) -> Self {
        self.file = Some(Arc::clone(file));
        self
    }

    /// The parameter with the attribute `attribute`.
    #[must_use]
    pub fn with(mut self, attribute: impl Into<MemberAttribute>) -> Self {
        self.attributes.push(attribute.into());
        self
    }
}

impl From<Argument> for MemberAttribute {
    fn from(attribute: Argument) -> Self {
        Self::Argument(attribute)
    }
}

impl From<OptionAttribute> for MemberAttribute {
    fn from(attribute: OptionAttribute) -> Self {
        Self::Option(attribute)
    }
}

impl From<ValueResolver> for MemberAttribute {
    fn from(attribute: ValueResolver) -> Self {
        Self::ValueResolver(attribute)
    }
}

impl From<MapInput> for MemberAttribute {
    fn from(attribute: MapInput) -> Self {
        Self::MapInput(attribute)
    }
}

impl From<Ask> for MemberAttribute {
    fn from(attribute: Ask) -> Self {
        Self::Ask(attribute)
    }
}

impl From<AskChoice> for MemberAttribute {
    fn from(attribute: AskChoice) -> Self {
        Self::AskChoice(attribute)
    }
}

/// What reflection reports of a command's callable: its name, the class
/// that declares it (a method), the object a closure is bound to and the
/// class it is called in.
#[derive(Debug, Clone, Default)]
pub struct FunctionSource {
    /// `$function->name`: a method's name, `{closure}` for a closure.
    pub name: String,
    /// The class that declares the method, `None` for a closure.
    pub class: Option<String>,
    /// `getClosureThis()`: the object the callable runs on.
    pub this: Option<Value>,
    /// The class of `getClosureThis()`, also when the object is not a PHP
    /// value (the command itself).
    pub this_class: Option<String>,
}

/// Which kind of attribute [`ReflectionMember::get_attribute`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeKind {
    /// `Argument::class`.
    Argument,
    /// `Option::class`.
    Option,
    /// `ValueResolver::class` (`IS_INSTANCEOF`).
    ValueResolver,
    /// `MapInput::class`.
    MapInput,
    /// `Ask::class`.
    Ask,
    /// `AskChoice::class`.
    AskChoice,
}

/// What declares a member: a function (a parameter) or a class (a
/// property).
#[derive(Debug, Clone, Copy)]
enum Source<'a> {
    Function(&'a FunctionSource),
    Property(&'a str),
}

/// `ReflectionMember`: a parameter of a declared function, or a property
/// of a declared class.
#[derive(Debug, Clone, Copy)]
pub struct ReflectionMember<'a> {
    parameter: &'a Parameter,
    source: Source<'a>,
}

impl<'a> ReflectionMember<'a> {
    /// `new ReflectionMember($parameter)`.
    pub fn new(parameter: &'a Parameter, function: &'a FunctionSource) -> Self {
        Self {
            parameter,
            source: Source::Function(function),
        }
    }

    /// `new ReflectionMember($property)`: the property `property` (its
    /// name, type, default value and attributes) of the class `class`.
    pub fn property(property: &'a Parameter, class: &'a str) -> Self {
        Self {
            parameter: property,
            source: Source::Property(class),
        }
    }

    /// The declared parameter (or property).
    pub fn parameter(&self) -> &'a Parameter {
        self.parameter
    }

    /// The function the parameter belongs to; `None` for a property.
    pub fn function(&self) -> Option<&'a FunctionSource> {
        match self.source {
            Source::Function(function) => Some(function),
            Source::Property(_) => None,
        }
    }

    /// `getAttribute($class)`: a new instance of the first attribute of
    /// the kind.
    pub fn get_attribute(&self, kind: AttributeKind) -> Option<MemberAttribute> {
        self.get_attributes(kind).into_iter().next()
    }

    /// `getAttributes($class)`: new instances of the attributes of the
    /// kind.
    pub fn get_attributes(&self, kind: AttributeKind) -> Vec<MemberAttribute> {
        self.parameter
            .attributes
            .iter()
            .filter(|attribute| {
                matches!(
                    (kind, attribute),
                    (AttributeKind::Argument, MemberAttribute::Argument(_))
                        | (AttributeKind::Option, MemberAttribute::Option(_))
                        | (
                            AttributeKind::ValueResolver,
                            MemberAttribute::ValueResolver(_)
                        )
                        | (AttributeKind::MapInput, MemberAttribute::MapInput(_))
                        | (AttributeKind::Ask, MemberAttribute::Ask(_))
                        | (AttributeKind::AskChoice, MemberAttribute::AskChoice(_))
                )
            })
            .cloned()
            .collect()
    }

    /// The `#[Argument]` on the parameter.
    pub fn argument_attribute(&self) -> Option<Argument> {
        match self.get_attribute(AttributeKind::Argument) {
            Some(MemberAttribute::Argument(argument)) => Some(argument),
            _ => None,
        }
    }

    /// The `#[Option]` on the parameter.
    pub fn option_attribute(&self) -> Option<OptionAttribute> {
        match self.get_attribute(AttributeKind::Option) {
            Some(MemberAttribute::Option(option)) => Some(option),
            _ => None,
        }
    }

    /// The `#[ValueResolver]`s on the parameter.
    pub fn value_resolver_attributes(&self) -> Vec<ValueResolver> {
        self.get_attributes(AttributeKind::ValueResolver)
            .into_iter()
            .filter_map(|attribute| match attribute {
                MemberAttribute::ValueResolver(resolver) => Some(resolver),
                _ => None,
            })
            .collect()
    }

    /// `getSourceName()`: `Class::method()` or `name()`; a property's
    /// class.
    pub fn get_source_name(&self) -> String {
        match self.source {
            Source::Function(function) => match &function.class {
                Some(class) => format!("{class}::{}()", function.name),
                None => format!("{}()", function.name),
            },
            Source::Property(class) => class.to_owned(),
        }
    }

    /// `getSourceThis()`: `None` for a property.
    pub fn get_source_this(&self) -> Option<&'a Value> {
        self.function()?.this.as_ref()
    }

    /// `getType()`.
    pub fn get_type(&self) -> Option<&'a Type> {
        self.parameter.info.ty.as_ref()
    }

    /// The name of a named type (`?int` gives `int`), `None` for no type
    /// or a union or intersection that is not `T|null`.
    pub fn get_type_name(&self) -> Option<&'a str> {
        named_type(self.get_type()?)
    }

    /// `getName()`.
    pub fn get_name(&self) -> &'a str {
        &self.parameter.info.name
    }

    /// `hasDefaultValue()`: `isDefaultValueAvailable()`.
    pub fn has_default_value(&self) -> bool {
        self.parameter.info.kind == ParameterKind::Optional
    }

    /// `getDefaultValue()`: a backed enum case gives its value.
    pub fn get_default_value(&self) -> Value {
        let default = self.parameter.info.default.clone().unwrap_or(Value::Null);
        crate::php::backed_enum_value(&default).unwrap_or(default)
    }

    /// The default value as declared (a backed enum case stays a case).
    pub fn get_raw_default_value(&self) -> Value {
        self.parameter.info.default.clone().unwrap_or(Value::Null)
    }

    /// `isNullable()`: `getType()?->allowsNull()`.
    pub fn is_nullable(&self) -> bool {
        self.get_type().is_some_and(Type::allows_null)
    }

    /// `getMemberName()`.
    pub fn get_member_name(&self) -> &'static str {
        if self.is_parameter() {
            "parameter"
        } else {
            "property"
        }
    }

    /// `isParameter()`.
    pub fn is_parameter(&self) -> bool {
        matches!(self.source, Source::Function(_))
    }

    /// `isVariadic()`.
    pub fn is_variadic(&self) -> bool {
        self.parameter.info.kind == ParameterKind::Variadic
    }

    /// `isProperty()`.
    pub fn is_property(&self) -> bool {
        !self.is_parameter()
    }

    /// `getInputName()`: the name in kebab case.
    pub fn get_input_name(&self) -> String {
        kebab(self.get_name())
    }
}

/// A type's name when it is a `\ReflectionNamedType` (`T` or `?T`).
pub fn named_type(ty: &Type) -> Option<&str> {
    match ty {
        Type::Named(name) => Some(name),
        Type::Union(members) => {
            let mut named = members
                .iter()
                .filter(|m| !matches!(m, Type::Named(n) if n == "null"));
            match (named.next(), named.next(), members.len()) {
                (Some(Type::Named(name)), None, 2) => Some(name),
                _ => None,
            }
        }
        Type::Intersection(_) => None,
    }
}

/// `(new UnicodeString($name))->kebab()`.
pub fn kebab(name: &str) -> String {
    UnicodeString::new(name)
        .kebab()
        .map_or_else(|_| name.to_owned(), |s| s.to_string())
}

//! PHP's reflection objects (`ReflectionClass`, `ReflectionMethod`,
//! `ReflectionProperty`, `ReflectionParameter`, `ReflectionClassConstant`,
//! `ReflectionAttribute` and the `ReflectionType` classes) as PHP objects,
//! for the casters of `ReflectionCaster`.
//!
//! php-value's [`ClassInfo`] describes a class's methods, properties and
//! types; what it does not hold (class modifiers, constants, attributes,
//! the declaring file and lines, the extension of an internal class) is
//! given with it in a [`ClassDescription`]. Each object answers the PHP
//! methods the casters call (`getModifiers()`, `getAttributes()`, ...)
//! through [`PhpObject::call_method`], as PHP's do.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::types::Type;
use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, MethodInfo, ParameterKind, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::reflection::{ClassLocation, FunctionInfo};

/// `ReflectionMethod::IS_PUBLIC` and the other member modifiers.
pub mod modifiers {
    pub const IS_PUBLIC: i64 = 1;
    pub const IS_PROTECTED: i64 = 2;
    pub const IS_PRIVATE: i64 = 4;
    pub const IS_STATIC: i64 = 16;
    pub const IS_FINAL: i64 = 32;
    pub const IS_ABSTRACT: i64 = 64;
    pub const IS_READONLY: i64 = 128;
    pub const IS_VIRTUAL: i64 = 512;
    /// `ReflectionClass::IS_IMPLICIT_ABSTRACT`.
    pub const IS_IMPLICIT_ABSTRACT: i64 = 16;
    /// `ReflectionClass::IS_EXPLICIT_ABSTRACT`.
    pub const IS_EXPLICIT_ABSTRACT: i64 = 64;
    /// `ReflectionClass::IS_READONLY`.
    pub const IS_READONLY_CLASS: i64 = 65_536;
}

/// `Reflection::getModifierNames($modifiers)`: abstract, final, virtual,
/// the visibility, static, readonly (the class flag too), in PHP's order.
pub fn modifier_names(m: i64) -> Vec<&'static str> {
    use modifiers::{
        IS_ABSTRACT, IS_EXPLICIT_ABSTRACT, IS_FINAL, IS_PRIVATE, IS_PROTECTED, IS_PUBLIC,
        IS_READONLY, IS_READONLY_CLASS, IS_STATIC, IS_VIRTUAL,
    };
    let mut names = Vec::new();
    if m & (IS_ABSTRACT | IS_EXPLICIT_ABSTRACT) != 0 {
        names.push("abstract");
    }
    if m & IS_FINAL != 0 {
        names.push("final");
    }
    if m & IS_VIRTUAL != 0 {
        names.push("virtual");
    }
    if m & IS_PUBLIC != 0 {
        names.push("public");
    } else if m & IS_PRIVATE != 0 {
        names.push("private");
    } else if m & IS_PROTECTED != 0 {
        names.push("protected");
    }
    if m & IS_STATIC != 0 {
        names.push("static");
    }
    if m & (IS_READONLY | IS_READONLY_CLASS) != 0 {
        names.push("readonly");
    }
    names
}

const fn visibility_modifier(visibility: Visibility) -> i64 {
    match visibility {
        Visibility::Public => modifiers::IS_PUBLIC,
        Visibility::Protected => modifiers::IS_PROTECTED,
        Visibility::Private => modifiers::IS_PRIVATE,
    }
}

/// An attribute as `ReflectionAttribute` gives it: its class name and
/// its arguments (named ones by name).
#[derive(Debug, Clone, PartialEq)]
pub struct AttributeDescription {
    pub name: String,
    pub arguments: PhpArray,
}

impl AttributeDescription {
    pub fn new(name: &str, arguments: PhpArray) -> Self {
        Self {
            name: name.trim_start_matches('\\').to_owned(),
            arguments,
        }
    }
}

/// A class constant: `ReflectionClassConstant`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstantDescription {
    pub name: String,
    pub modifiers: i64,
    pub value: Value,
    pub attributes: Vec<AttributeDescription>,
}

impl ConstantDescription {
    /// A public constant without attributes.
    pub fn new(name: &str, value: Value) -> Self {
        Self {
            name: name.to_owned(),
            modifiers: modifiers::IS_PUBLIC,
            value,
            attributes: Vec::new(),
        }
    }

    #[must_use]
    pub fn attribute(mut self, attribute: AttributeDescription) -> Self {
        self.attributes.push(attribute);
        self
    }
}

/// A class as `new ReflectionClass()` describes it: its [`ClassInfo`]
/// and what that does not hold.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassDescription {
    pub info: ClassInfo,
    /// `getModifiers()`: `final`, `abstract`, `readonly`.
    pub modifiers: i64,
    pub constants: Vec<ConstantDescription>,
    pub attributes: Vec<AttributeDescription>,
    /// The attributes of a method, by method name.
    pub method_attributes: HashMap<String, Vec<AttributeDescription>>,
    /// The attributes of a property, by property name.
    pub property_attributes: HashMap<String, Vec<AttributeDescription>>,
    /// The attributes of a parameter, by method and parameter name.
    pub parameter_attributes: HashMap<(String, String), Vec<AttributeDescription>>,
    /// The file and the start line of a user class, and its end line.
    pub location: Option<(ClassLocation, i64)>,
    /// `getExtensionName()` of an internal class.
    pub extension: Option<String>,
}

impl ClassDescription {
    /// A user class without modifiers, constants or attributes.
    pub fn new(info: ClassInfo) -> Self {
        Self {
            info,
            modifiers: 0,
            constants: Vec::new(),
            attributes: Vec::new(),
            method_attributes: HashMap::new(),
            property_attributes: HashMap::new(),
            parameter_attributes: HashMap::new(),
            location: None,
            extension: None,
        }
    }

    #[must_use]
    pub const fn modifiers(mut self, modifiers: i64) -> Self {
        self.modifiers = modifiers;
        self
    }

    #[must_use]
    pub fn constant(mut self, constant: ConstantDescription) -> Self {
        self.constants.push(constant);
        self
    }

    #[must_use]
    pub fn attribute(mut self, attribute: AttributeDescription) -> Self {
        self.attributes.push(attribute);
        self
    }

    #[must_use]
    pub fn method_attribute(mut self, method: &str, attribute: AttributeDescription) -> Self {
        self.method_attributes
            .entry(method.to_owned())
            .or_default()
            .push(attribute);
        self
    }

    #[must_use]
    pub fn property_attribute(mut self, property: &str, attribute: AttributeDescription) -> Self {
        self.property_attributes
            .entry(property.to_owned())
            .or_default()
            .push(attribute);
        self
    }

    #[must_use]
    pub fn parameter_attribute(
        mut self,
        method: &str,
        parameter: &str,
        attribute: AttributeDescription,
    ) -> Self {
        self.parameter_attributes
            .entry((method.to_owned(), parameter.to_owned()))
            .or_default()
            .push(attribute);
        self
    }

    /// A user class declared at `file` from `start` to `end`.
    #[must_use]
    pub fn declared_at(mut self, file: &[u8], start: i64, end: i64) -> Self {
        self.location = Some((
            ClassLocation {
                file: file.to_vec(),
                line: start,
            },
            end,
        ));
        self
    }

    /// An internal class of the extension `extension`.
    #[must_use]
    pub fn internal(mut self, extension: &str) -> Self {
        self.extension = Some(extension.to_owned());
        self
    }

    fn method_object(&self, method: &MethodInfo) -> ReflectionMethodObject {
        let parameter_attributes = method
            .parameters
            .iter()
            .map(|p| {
                self.parameter_attributes
                    .get(&(method.name.clone(), p.name.clone()))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect();
        let mut function = FunctionInfo::new(method.clone());
        if let Some((location, _)) = &self.location {
            function = function.declared_at(&location.file, location.line);
        }
        ReflectionMethodObject {
            class: self.info.name.clone(),
            function,
            attributes: self
                .method_attributes
                .get(&method.name)
                .cloned()
                .unwrap_or_default(),
            parameter_attributes,
            end_line: self.location.as_ref().map_or(0, |(_, end)| *end),
            extension: self.extension.clone(),
        }
    }

    /// `new ReflectionMethod($class, $name)`.
    pub fn method(&self, name: &str) -> Option<ReflectionMethodObject> {
        self.info
            .methods
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(name))
            .map(|m| self.method_object(m))
    }

    /// `new ReflectionProperty($class, $name)`.
    pub fn property(&self, name: &str) -> Option<ReflectionPropertyObject> {
        self.info
            .properties
            .iter()
            .find(|p| p.name == name)
            .map(|p| ReflectionPropertyObject {
                class: self.info.name.clone(),
                property: p.clone(),
                attributes: self
                    .property_attributes
                    .get(&p.name)
                    .cloned()
                    .unwrap_or_default(),
            })
    }

    /// `new ReflectionClassConstant($class, $name)`.
    pub fn constant_object(&self, name: &str) -> Option<ReflectionClassConstantObject> {
        self.constants
            .iter()
            .find(|c| c.name == name)
            .map(|c| ReflectionClassConstantObject {
                class: self.info.name.clone(),
                constant: c.clone(),
            })
    }
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn attributes_value(attributes: &[AttributeDescription]) -> Value {
    list(
        attributes
            .iter()
            .map(|a| Value::new_object(ReflectionAttributeObject(a.clone()))),
    )
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn is_one_of(class: &str, types: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    types.iter().any(|t| t.eq_ignore_ascii_case(class))
}

/// The class info of a reflection class: its public `name` (and
/// `class`) properties.
fn reflection_class_info(class: &str, with_class: bool) -> ClassInfo {
    let mut info = ClassInfo::new(class)
        .property(PropertyInfo::new("name").typed("string"))
        .internal();
    if with_class {
        info = info.property(PropertyInfo::new("class").typed("string"));
    }
    info
}

static ATTRIBUTE_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| reflection_class_info("ReflectionAttribute", false));
static CLASS_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| reflection_class_info("ReflectionClass", false));
static CONSTANT_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| reflection_class_info("ReflectionClassConstant", true));
static METHOD_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| reflection_class_info("ReflectionMethod", true));
static PROPERTY_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| reflection_class_info("ReflectionProperty", true));
static PARAMETER_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| reflection_class_info("ReflectionParameter", false));

fn name_properties(name: &str, class: Option<&str>) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert("name", Value::from(name));
    if let Some(class) = class {
        properties.insert("class", Value::from(class));
    }
    properties
}

/// A `ReflectionType`: `ReflectionNamedType` for one type (with or
/// without `null`), `ReflectionUnionType`, `ReflectionIntersectionType`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectionTypeObject(pub Type);

impl ReflectionTypeObject {
    /// The members `getTypes()` lists: in the canonical order of
    /// `(string) $type` (classes and intersections first, then the
    /// built-in types in PHP's order).
    fn types(&self) -> Vec<Type> {
        let canonical = self.0.to_string();
        let mut members: Vec<Type> = self.0.union_members().into_iter().cloned().collect();
        if let Type::Intersection(parts) = &self.0 {
            members.clone_from(parts);
        }
        if matches!(self.0, Type::Union(_)) {
            members.sort_by_key(|m| {
                canonical
                    .split('|')
                    .position(|part| part.trim_matches(['(', ')']) == m.to_string())
                    .unwrap_or(usize::MAX)
            });
        }
        members
    }
}

impl PhpObject for ReflectionTypeObject {
    fn class(&self) -> &str {
        if self.0.name().is_some() {
            "ReflectionNamedType"
        } else if matches!(self.0, Type::Intersection(_)) {
            "ReflectionIntersectionType"
        } else {
            "ReflectionUnionType"
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[self.class(), "ReflectionType", "Stringable"])
    }

    fn methods(&self) -> Vec<String> {
        if self.0.name().is_some() {
            names(&["getName", "isBuiltin", "allowsNull", "__toString"])
        } else {
            names(&["getTypes", "allowsNull", "__toString"])
        }
    }

    fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
        Some(php2rs_compatibility_tools::value::PhpString::from(
            self.0.to_string(),
        ))
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let named = self.0.name();
        Some(Ok(match (name.to_ascii_lowercase().as_str(), named) {
            ("getname", Some(n)) => Value::from(n),
            ("isbuiltin", Some(n)) => Value::Bool(Type::named(n).is_builtin()),
            ("allowsnull", _) => Value::Bool(self.0.allows_null()),
            ("gettypes", None) => {
                list(self.types().into_iter().map(|t| Value::new_object(Self(t))))
            }
            ("__tostring", _) => Value::from(self.0.to_string().as_str()),
            _ => return None,
        }))
    }
}

/// `ReflectionAttribute`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionAttributeObject(pub AttributeDescription);

impl PhpObject for ReflectionAttributeObject {
    fn class(&self) -> &'static str {
        "ReflectionAttribute"
    }

    fn properties(&self) -> PhpArray {
        name_properties(&self.0.name, None)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&ATTRIBUTE_INFO)
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &["ReflectionAttribute", "Reflector", "Stringable"])
    }

    fn methods(&self) -> Vec<String> {
        names(&["getName", "getArguments"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(self.0.name.as_str()),
            "getarguments" => Value::Array(self.0.arguments.clone()),
            _ => return None,
        }))
    }
}

/// `ReflectionClassConstant`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionClassConstantObject {
    pub class: String,
    pub constant: ConstantDescription,
}

impl PhpObject for ReflectionClassConstantObject {
    fn class(&self) -> &'static str {
        "ReflectionClassConstant"
    }

    fn properties(&self) -> PhpArray {
        name_properties(&self.constant.name, Some(&self.class))
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CONSTANT_INFO)
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(
            class,
            &["ReflectionClassConstant", "Reflector", "Stringable"],
        )
    }

    fn methods(&self) -> Vec<String> {
        names(&["getName", "getModifiers", "getValue", "getAttributes"])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(self.constant.name.as_str()),
            "getmodifiers" => Value::Int(self.constant.modifiers),
            "getvalue" => self.constant.value.clone(),
            "getattributes" => attributes_value(&self.constant.attributes),
            _ => return None,
        }))
    }
}

/// `ReflectionProperty`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionPropertyObject {
    pub class: String,
    pub property: PropertyInfo,
    pub attributes: Vec<AttributeDescription>,
}

impl ReflectionPropertyObject {
    /// `getModifiers()`.
    pub fn modifiers(&self) -> i64 {
        let mut m = visibility_modifier(self.property.visibility);
        if self.property.is_static() {
            m |= modifiers::IS_STATIC;
        }
        if self.property.is_readonly() {
            m |= modifiers::IS_READONLY;
        }
        if self.property.is_virtual() {
            m |= modifiers::IS_VIRTUAL;
        }
        m
    }
}

impl PhpObject for ReflectionPropertyObject {
    fn class(&self) -> &'static str {
        "ReflectionProperty"
    }

    fn properties(&self) -> PhpArray {
        name_properties(&self.property.name, Some(&self.class))
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&PROPERTY_INFO)
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &["ReflectionProperty", "Reflector", "Stringable"])
    }

    fn methods(&self) -> Vec<String> {
        names(&[
            "getName",
            "getModifiers",
            "getType",
            "getAttributes",
            "getDocComment",
        ])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(self.property.name.as_str()),
            "getmodifiers" => Value::Int(self.modifiers()),
            "gettype" => self
                .property
                .ty
                .clone()
                .map_or(Value::Null, |t| Value::new_object(ReflectionTypeObject(t))),
            "getattributes" => attributes_value(&self.attributes),
            "getdoccomment" => Value::Bool(false),
            _ => return None,
        }))
    }
}

/// `ReflectionParameter`: the parameter at `position` of `function`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionParameterObject {
    pub function: FunctionInfo,
    pub position: usize,
    pub attributes: Vec<AttributeDescription>,
}

impl ReflectionParameterObject {
    /// `new ReflectionParameter($function, $position)`.
    pub fn new(function: FunctionInfo, position: usize) -> Self {
        Self {
            function,
            position,
            attributes: Vec::new(),
        }
    }

    #[must_use]
    pub fn attribute(mut self, attribute: AttributeDescription) -> Self {
        self.attributes.push(attribute);
        self
    }

    fn parameter(&self) -> Option<&php2rs_compatibility_tools::value::reflection::ParameterInfo> {
        self.function.info.parameters.get(self.position)
    }
}

impl PhpObject for ReflectionParameterObject {
    fn class(&self) -> &'static str {
        "ReflectionParameter"
    }

    fn properties(&self) -> PhpArray {
        name_properties(self.parameter().map_or("", |p| p.name.as_str()), None)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&PARAMETER_INFO)
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &["ReflectionParameter", "Reflector", "Stringable"])
    }

    fn methods(&self) -> Vec<String> {
        names(&[
            "getName",
            "getPosition",
            "isVariadic",
            "isPassedByReference",
            "allowsNull",
            "getAttributes",
            "getType",
            "isOptional",
            "isDefaultValueAvailable",
            "getDefaultValue",
            "isDefaultValueConstant",
        ])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let parameter = self.parameter()?;
        let optional = parameter.kind == ParameterKind::Optional;
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(parameter.name.as_str()),
            "getposition" => Value::Int(i64::try_from(self.position).unwrap_or(i64::MAX)),
            "isvariadic" => Value::Bool(parameter.kind == ParameterKind::Variadic),
            "ispassedbyreference" => {
                Value::Bool(self.function.is_passed_by_reference(&parameter.name))
            }
            "allowsnull" => Value::Bool(parameter.ty.as_ref().is_none_or(Type::allows_null)),
            "getattributes" => attributes_value(&self.attributes),
            "gettype" => parameter
                .ty
                .clone()
                .map_or(Value::Null, |t| Value::new_object(ReflectionTypeObject(t))),
            "isoptional" => Value::Bool(optional || parameter.kind == ParameterKind::Variadic),
            "isdefaultvalueavailable" => Value::Bool(optional && parameter.default.is_some()),
            "getdefaultvalue" => match parameter.default.clone().filter(|_| optional) {
                Some(default) => default,
                None => {
                    return Some(Err(Thrown::new(
                        "ReflectionException",
                        "Internal error: Failed to retrieve the default value",
                        0,
                    )));
                }
            },
            "isdefaultvalueconstant" => Value::Bool(false),
            _ => return None,
        }))
    }
}

/// `ReflectionMethod`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionMethodObject {
    pub class: String,
    pub function: FunctionInfo,
    pub attributes: Vec<AttributeDescription>,
    /// The attributes of each parameter, in order.
    pub parameter_attributes: Vec<Vec<AttributeDescription>>,
    /// `getEndLine()` of a user method.
    pub end_line: i64,
    /// `getExtensionName()` of an internal method.
    pub extension: Option<String>,
}

impl ReflectionMethodObject {
    /// `getModifiers()`.
    pub fn modifiers(&self) -> i64 {
        let mut m = visibility_modifier(self.function.info.visibility);
        if self.function.info.binding == Binding::Static {
            m |= modifiers::IS_STATIC;
        }
        m
    }

    fn parameter_at(&self, position: usize) -> ReflectionParameterObject {
        let mut parameter = ReflectionParameterObject::new(self.function.clone(), position);
        parameter.attributes = self
            .parameter_attributes
            .get(position)
            .cloned()
            .unwrap_or_default();
        parameter
    }

    /// `new ReflectionParameter([$class, $method], $name)`.
    pub fn parameter(&self, name: &str) -> Option<ReflectionParameterObject> {
        self.function
            .info
            .parameters
            .iter()
            .position(|p| p.name == name)
            .map(|position| self.parameter_at(position))
    }

    fn parameters(&self) -> Value {
        list(
            (0..self.function.info.parameters.len())
                .map(|position| Value::new_object(self.parameter_at(position))),
        )
    }
}

impl PhpObject for ReflectionMethodObject {
    fn class(&self) -> &'static str {
        "ReflectionMethod"
    }

    fn properties(&self) -> PhpArray {
        name_properties(&self.function.info.name, Some(&self.class))
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&METHOD_INFO)
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(
            class,
            &[
                "ReflectionMethod",
                "ReflectionFunctionAbstract",
                "Reflector",
                "Stringable",
            ],
        )
    }

    fn methods(&self) -> Vec<String> {
        names(&[
            "getName",
            "returnsReference",
            "getReturnType",
            "getClosureCalledClass",
            "getClosureThis",
            "getParameters",
            "getAttributes",
            "getStaticVariables",
            "getModifiers",
            "getFileName",
            "getStartLine",
            "getEndLine",
            "getDocComment",
            "getExtensionName",
            "isDeprecated",
            "isInternal",
            "isUserDefined",
            "isGenerator",
            "isVariadic",
        ])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let info = &self.function.info;
        let location = self.function.location.as_ref();
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(info.name.as_str()),
            "returnsreference" => Value::Bool(info.returns_reference),
            "getreturntype" => info
                .return_type
                .clone()
                .map_or(Value::Null, |t| Value::new_object(ReflectionTypeObject(t))),
            "getclosurecalledclass" | "getclosurethis" => Value::Null,
            "getparameters" => self.parameters(),
            "getattributes" => attributes_value(&self.attributes),
            "getstaticvariables" => Value::Array(PhpArray::new()),
            "getmodifiers" => Value::Int(self.modifiers()),
            "getfilename" => location.map_or(Value::Bool(false), |l| {
                Value::String(php2rs_compatibility_tools::value::PhpString::from(
                    l.file.clone(),
                ))
            }),
            "getstartline" => location.map_or(Value::Bool(false), |l| Value::Int(l.line)),
            "getendline" => location.map_or(Value::Bool(false), |_| Value::Int(self.end_line)),
            "getdoccomment" | "isdeprecated" | "isgenerator" => Value::Bool(false),
            "getextensionname" => self
                .extension
                .as_deref()
                .map_or(Value::Bool(false), Value::from),
            "isinternal" => Value::Bool(self.extension.is_some()),
            "isuserdefined" => Value::Bool(self.extension.is_none()),
            "isvariadic" => Value::Bool(
                info.parameters
                    .iter()
                    .any(|p| p.kind == ParameterKind::Variadic),
            ),
            _ => return None,
        }))
    }
}

/// `ReflectionClass`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionClassObject(pub ClassDescription);

impl PhpObject for ReflectionClassObject {
    fn class(&self) -> &'static str {
        "ReflectionClass"
    }

    fn properties(&self) -> PhpArray {
        name_properties(&self.0.info.name, None)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CLASS_INFO)
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &["ReflectionClass", "Reflector", "Stringable"])
    }

    fn methods(&self) -> Vec<String> {
        names(&[
            "getName",
            "getModifiers",
            "getParentClass",
            "getInterfaceNames",
            "getReflectionConstants",
            "getProperties",
            "getMethods",
            "getAttributes",
            "getFileName",
            "getStartLine",
            "getEndLine",
            "getDocComment",
            "getExtensionName",
            "isInternal",
            "isUserDefined",
        ])
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let d = &self.0;
        let location = d.location.as_ref();
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(d.info.name.as_str()),
            "getmodifiers" => Value::Int(d.modifiers),
            "getparentclass" => d.info.parents.first().map_or(Value::Bool(false), |parent| {
                Value::new_object(Self(ClassDescription::new(ClassInfo::new(parent))))
            }),
            "getinterfacenames" => list(d.info.interfaces.iter().map(|i| Value::from(i.as_str()))),
            "getreflectionconstants" => list(d.constants.iter().map(|c| {
                Value::new_object(ReflectionClassConstantObject {
                    class: d.info.name.clone(),
                    constant: c.clone(),
                })
            })),
            "getproperties" => list(
                d.info
                    .properties
                    .iter()
                    .filter_map(|p| d.property(&p.name))
                    .map(Value::new_object),
            ),
            "getmethods" => list(
                d.info
                    .methods
                    .iter()
                    .map(|m| Value::new_object(d.method_object(m))),
            ),
            "getattributes" => attributes_value(&d.attributes),
            "getfilename" => location.map_or(Value::Bool(false), |(l, _)| {
                Value::String(php2rs_compatibility_tools::value::PhpString::from(
                    l.file.clone(),
                ))
            }),
            "getstartline" => location.map_or(Value::Bool(false), |(l, _)| Value::Int(l.line)),
            "getendline" => location.map_or(Value::Bool(false), |(_, end)| Value::Int(*end)),
            "getdoccomment" => Value::Bool(false),
            "getextensionname" => d
                .extension
                .as_deref()
                .map_or(Value::Bool(false), Value::from),
            "isinternal" => Value::Bool(d.extension.is_some()),
            "isuserdefined" => Value::Bool(d.extension.is_none()),
            _ => return None,
        }))
    }
}

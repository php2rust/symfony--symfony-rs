//! Port of twig/twig's `Extension/AttributeExtension.php` constructor, as a
//! container service.
//!
//! The run-time constructor of the `Twig\Extension\AttributeExtension`
//! services that `AttributeExtensionPass` registers
//! (`new AttributeExtension($class)`): what the extension reflects of the
//! class (`new \ReflectionClass($class)`, its `getMethods()` and their
//! `#[AsTwigFilter]`, `#[AsTwigFunction]` and `#[AsTwigTest]` attributes)
//! is read from the class registry of the container that creates the
//! service, and given to twig-rs's `AttributeExtension` as its metadata.
//!
//! An attribute argument with no Rust counterpart (an `isSafeCallback` other
//! than the one of the bridge's `RoutingExtension`, a
//! `deprecationInfo` object, a parameter default that is not a scalar or
//! an empty array) is refused with a `LogicException` when an environment
//! builds the extension.
//!
//! Upstream: twig/twig src/Extension/AttributeExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment takes its extensions as Rc; the service is shared (Arc)"
)]

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::{
    self as di, AttributeMetadata, ClassRegistry, current_class_registry,
};
use symfony_dependency_injection::exception::{Error, to_thrown};
use symfony_twig_bridge::extension::declared_by;
use symfony_twig_bridge::extension::routing_extension::{self, RoutingExtension};
use symfony_twig_bridge::service::{ExtensionObject, StaticMethod, with_method};
use twig::callable::SafeCallback;
use twig::extension::Extension;
use twig::extension::attribute::{
    AsTwigFilter, AsTwigFunction, AsTwigTest, AttributeExtension, ClassMetadata, MethodMetadata,
    MethodParameter, TwigAttribute,
};
use twig::interpreter::functions::NamedFunction;
use twig::node::Attr;
use twig::util::callable_arguments::Parameter;

use crate::services::{add, argument};

const EXTENSION_INTERFACE: &str = "Twig\\Extension\\ExtensionInterface";
const AS_TWIG_FILTER: &str = "Twig\\Attribute\\AsTwigFilter";
const AS_TWIG_FUNCTION: &str = "Twig\\Attribute\\AsTwigFunction";
const AS_TWIG_TEST: &str = "Twig\\Attribute\\AsTwigTest";

/// The constructor parameters of each attribute, in order: an argument
/// is given by position or by name.
const FILTER_PARAMETERS: [&str; 11] = [
    "name",
    "needsCharset",
    "needsEnvironment",
    "needsContext",
    "needsIsSandboxed",
    "isSafe",
    "isSafeCallback",
    "preEscape",
    "preservesSafety",
    "deprecationInfo",
    "alwaysAllowedInSandbox",
];
const FUNCTION_PARAMETERS: [&str; 9] = [
    "name",
    "needsCharset",
    "needsEnvironment",
    "needsContext",
    "needsIsSandboxed",
    "isSafe",
    "isSafeCallback",
    "deprecationInfo",
    "alwaysAllowedInSandbox",
];
const TEST_PARAMETERS: [&str; 7] = [
    "name",
    "needsCharset",
    "needsEnvironment",
    "needsContext",
    "needsIsSandboxed",
    "deprecationInfo",
    "alwaysAllowedInSandbox",
];

/// Declares to `registry` the constructor of `Twig\Extension\AttributeExtension`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, AttributeExtension::CLASS, |arguments| {
        let class = argument(arguments, 0, "class")
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |class| class.to_string_lossy().into_owned());
        let classes = current_class_registry();
        Ok(ExtensionObject::named(
            AttributeExtension::CLASS,
            class.clone(),
            move || {
                let extension = attribute_extension(classes.as_deref(), &class)?;
                let extension: Rc<dyn Extension> = Rc::new(extension);
                Ok(extension)
            },
        ))
    });
}

/// `new AttributeExtension($class)`, of a class of `classes`.
pub(crate) fn attribute_extension(
    classes: Option<&ClassRegistry>,
    class: &str,
) -> std::result::Result<AttributeExtension, twig::Error> {
    let mut metadata =
        class_metadata(classes, class).map_err(|e| twig::Error::logic(e.to_string()))?;
    let functions = name_rust_functions(&mut metadata);
    let static_methods = static_methods(classes, &metadata);
    let extension = AttributeExtension::new(metadata)
        .with_named_functions(functions)
        .with_binding(move |callable, parameters| {
            let code = callable
                .callable()
                .and_then(|name| static_methods.get(name).cloned());
            with_method(callable, parameters, code)
        });
    Ok(
        if classes.is_some_and(|classes| classes.is_a(class, EXTENSION_INTERFACE)) {
            extension.of_extension()
        } else {
            extension
        },
    )
}

/// Gives the methods of an extension of the bridge the paths of their Rust
/// functions, and returns these functions.
fn name_rust_functions(metadata: &mut ClassMetadata) -> &'static [NamedFunction] {
    let Some((declared, functions)) = declared_by(&metadata.name) else {
        return &[];
    };
    for method in &mut metadata.methods {
        method.rust = declared
            .methods
            .iter()
            .find(|declared| declared.name.eq_ignore_ascii_case(&method.name))
            .and_then(|declared| declared.rust.clone());
    }
    functions
}

/// The static methods with a Twig attribute whose Rust code the class
/// registry has, by `Class::method`. Twig calls them without a runtime.
fn static_methods(
    classes: Option<&ClassRegistry>,
    metadata: &ClassMetadata,
) -> HashMap<String, StaticMethod> {
    let mut found = HashMap::new();
    for method in &metadata.methods {
        let declared = classes
            .and_then(|classes| classes.find_method(&*classes.class(&metadata.name)?, &method.name))
            .map(|(_, declared)| declared)
            .filter(|declared| declared.is_static && !method.attributes.is_empty());
        if let Some(code) = declared.and_then(|declared| declared.implementation) {
            let code = StaticMethod::new(move |arguments| {
                let arguments = PhpArray::list(arguments.iter().cloned());
                code.call(&arguments).map_err(to_thrown)
            });
            found.insert(format!("{}::{}", metadata.name, method.name), code);
        }
    }
    found
}

/// What `new \ReflectionClass($class)` gives `initFromAttributes()`: the
/// class's name and `getMethods()`, its own then those it inherits.
fn class_metadata(classes: Option<&ClassRegistry>, class: &str) -> Result<ClassMetadata> {
    let declared = classes
        .and_then(|classes| classes.class(class))
        .ok_or_else(|| Error::logic(format!("Class \"{class}\" does not exist")))?;
    let mut methods: Vec<MethodMetadata> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut current: Option<Arc<di::ClassMetadata>> = Some(declared.clone());
    while let Some(metadata) = current {
        for method in &metadata.methods {
            let key = method.name.to_ascii_lowercase();
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            methods.push(method_metadata(classes, &declared.name, method)?);
        }
        current = metadata
            .parent
            .as_deref()
            .and_then(|parent| classes.and_then(|classes| classes.class(parent)));
    }
    Ok(ClassMetadata {
        name: declared.name.clone(),
        methods,
    })
}

/// A method, its parameters and its Twig attributes.
fn method_metadata(
    classes: Option<&ClassRegistry>,
    class: &str,
    method: &di::MethodMetadata,
) -> Result<MethodMetadata> {
    let mut parameters = Vec::with_capacity(method.parameters.len());
    for parameter in &method.parameters {
        parameters.push(MethodParameter::new(
            twig_parameter(classes, class, &method.name, parameter)?,
            named_type(parameter.type_.as_deref()),
        ));
    }
    let mut attributes = Vec::new();
    for attribute in &method.attributes {
        let name = attribute.class.trim_start_matches('\\');
        let where_ = || format!("{class}::{}()", method.name);
        if name.eq_ignore_ascii_case(AS_TWIG_FILTER) {
            let a = Arguments::new(attribute, &FILTER_PARAMETERS, &where_())?;
            attributes.push(TwigAttribute::Filter(AsTwigFilter {
                name: a.string("name").unwrap_or_default(),
                needs_charset: a.bool("needsCharset"),
                needs_environment: a.bool("needsEnvironment"),
                needs_context: a.bool("needsContext"),
                needs_is_sandboxed: a.bool("needsIsSandboxed"),
                is_safe: a.strings("isSafe"),
                is_safe_callback: a.safe_callback(&where_())?,
                pre_escape: a.string("preEscape"),
                preserves_safety: a.strings("preservesSafety"),
                deprecation_info: None,
                always_allowed_in_sandbox: a.bool("alwaysAllowedInSandbox"),
            }));
        } else if name.eq_ignore_ascii_case(AS_TWIG_FUNCTION) {
            let a = Arguments::new(attribute, &FUNCTION_PARAMETERS, &where_())?;
            attributes.push(TwigAttribute::Function(AsTwigFunction {
                name: a.string("name").unwrap_or_default(),
                needs_charset: a.bool("needsCharset"),
                needs_environment: a.bool("needsEnvironment"),
                needs_context: a.bool("needsContext"),
                needs_is_sandboxed: a.bool("needsIsSandboxed"),
                is_safe: a.strings("isSafe"),
                is_safe_callback: a.safe_callback(&where_())?,
                deprecation_info: None,
                always_allowed_in_sandbox: a.bool("alwaysAllowedInSandbox"),
            }));
        } else if name.eq_ignore_ascii_case(AS_TWIG_TEST) {
            let a = Arguments::new(attribute, &TEST_PARAMETERS, &where_())?;
            attributes.push(TwigAttribute::Test(AsTwigTest {
                name: a.string("name").unwrap_or_default(),
                needs_charset: a.bool("needsCharset"),
                needs_environment: a.bool("needsEnvironment"),
                needs_context: a.bool("needsContext"),
                needs_is_sandboxed: a.bool("needsIsSandboxed"),
                deprecation_info: None,
                always_allowed_in_sandbox: a.bool("alwaysAllowedInSandbox"),
            }));
        }
    }
    Ok(MethodMetadata {
        name: method.name.clone(),
        parameters,
        attributes,
        rust: None,
    })
}

/// An attribute's arguments, by parameter name.
struct Arguments(PhpArray);

impl Arguments {
    /// The arguments of `attribute`, the positional ones named by
    /// `parameters`; an argument with no Rust counterpart is refused.
    fn new(attribute: &AttributeMetadata, parameters: &[&str], method: &str) -> Result<Self> {
        let mut named = PhpArray::new();
        for (key, value) in attribute.arguments.iter() {
            let name = match key {
                Key::Int(position) => usize::try_from(*position)
                    .ok()
                    .and_then(|position| parameters.get(position))
                    .map(|name| (*name).to_owned()),
                Key::Str(name) => Some(name.to_string_lossy().into_owned()),
            };
            if let Some(name) = name {
                named.insert(Key::from(name.as_str()), value.clone());
            }
        }
        if named
            .get(&Key::from("deprecationInfo"))
            .is_some_and(|value| !value.is_null())
        {
            return Err(Error::logic(format!(
                "The \"deprecationInfo\" argument of the \"#[{}]\" attribute on method \"{method}\" has no Rust counterpart.",
                attribute.class.trim_start_matches('\\')
            )));
        }
        Ok(Self(named))
    }

    fn value(&self, name: &str) -> Option<&Value> {
        self.0
            .get(&Key::from(name))
            .filter(|value| !value.is_null())
    }

    /// `isSafeCallback`: the bridge's `[RoutingExtension::class,
    /// 'isUrlGenerationSafe']`, the only method that Rust has.
    fn safe_callback(&self, method: &str) -> Result<Option<SafeCallback>> {
        let Some(callback) = self.value("isSafeCallback") else {
            return Ok(None);
        };
        let part = |index| {
            callback
                .as_array()
                .and_then(|callback| callback.get(&Key::Int(index)))
                .and_then(Value::to_php_string)
                .map_or_default(|part| part.to_string_lossy().into_owned())
        };
        if part(0)
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(RoutingExtension::CLASS)
            && part(1).eq_ignore_ascii_case("isUrlGenerationSafe")
        {
            return Ok(Some(routing_extension::is_url_generation_safe));
        }
        Err(Error::logic(format!(
            "The \"isSafeCallback\" argument of the attribute on method \"{method}\" has no Rust counterpart."
        )))
    }

    fn bool(&self, name: &str) -> Option<bool> {
        self.value(name).map(Value::is_truthy)
    }

    fn string(&self, name: &str) -> Option<String> {
        self.value(name)
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
    }

    fn strings(&self, name: &str) -> Option<Vec<String>> {
        match self.value(name)? {
            Value::Array(values) => Some(
                values
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect(),
            ),
            _ => None,
        }
    }
}

/// `ReflectionNamedType::getName()`: the type when it is one named type
/// (`?Foo` is `Foo`), `None` for no type or a union or intersection.
fn named_type(type_: Option<&str>) -> Option<&str> {
    let type_ = type_?.trim_start_matches('?');
    (!type_.contains(['|', '&', '('])).then_some(type_)
}

/// A method parameter as Twig's `CallableArgumentsExtractor` reads it.
fn twig_parameter(
    classes: Option<&ClassRegistry>,
    class: &str,
    method: &str,
    parameter: &di::ParameterMetadata,
) -> Result<Parameter> {
    let name = parameter.name.as_str();
    let mut twig = match &parameter.default {
        None => Parameter::required(name),
        Some(Value::Array(array)) if array.is_empty() => Parameter::array_default(name),
        Some(default) => Parameter::with_default(
            name,
            attr(default).ok_or_else(|| {
                Error::logic(format!(
                    "The default value of the parameter \"${name}\" of \"{class}::{method}()\" has no Rust counterpart."
                ))
            })?,
        ),
    };
    twig.variadic = parameter.is_variadic;
    if is_string_coercion_safe(classes, parameter.type_.as_deref()) {
        twig = twig.coercion_safe();
    }
    Ok(twig)
}

/// A scalar default value as a node attribute.
fn attr(value: &Value) -> Option<Attr> {
    Some(match value {
        Value::Null => Attr::Null,
        Value::Bool(b) => Attr::Bool(*b),
        Value::Int(i) => Attr::Int(*i),
        Value::Float(f) => Attr::Float(*f),
        Value::String(s) => Attr::Str(s.as_bytes().to_vec()),
        _ => return None,
    })
}

/// Whether a value of the declared type is never a `Stringable` or a
/// `Traversable`: each type of it is `int`, `float`, `bool`, `true`,
/// `false` or `null`, or a final class that implements neither.
fn is_string_coercion_safe(classes: Option<&ClassRegistry>, type_: Option<&str>) -> bool {
    let Some(type_) = type_ else {
        return false;
    };
    type_
        .trim_start_matches('?')
        .split('|')
        .all(|part| match part.to_ascii_lowercase().as_str() {
            "int" | "float" | "bool" | "true" | "false" | "null" => true,
            _ => classes
                .and_then(|classes| classes.class(part.trim_start_matches('\\')))
                .is_some_and(|class| {
                    class.is_final
                        && !class.interfaces.iter().any(|interface| {
                            let interface = interface.trim_start_matches('\\');
                            interface.eq_ignore_ascii_case("Stringable")
                                || interface.eq_ignore_ascii_case("Traversable")
                        })
                }),
        })
}

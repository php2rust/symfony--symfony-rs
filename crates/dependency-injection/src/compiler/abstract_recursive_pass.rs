//! Port of Symfony\Component\DependencyInjection\Compiler\AbstractRecursivePass.php.
//!
//! A recursive pass implements [`AbstractRecursivePass`] (its state in a
//! [`RecursivePassState`]) and its `process()` calls
//! [`recursive_process`], which is upstream's `process()`. A pass that
//! overrides `processValue()` implements
//! [`AbstractRecursivePass::process_value`] and calls
//! [`AbstractRecursivePass::parent_process_value`] for
//! `parent::processValue()`. The container is an argument of each method
//! instead of the `$container` property, which upstream sets only for the
//! time of `process()`.
//!
//! `getConstructor()` and `getReflectionMethod()` read the container's
//! class metadata ([`crate::class_metadata`]) where upstream reflects.
//! An expression is processed by compiling it, as upstream does: its
//! `service("id")` calls are recorded while it compiles, then each
//! `new Reference($id)` is processed in order, with `inExpression()`
//! true (upstream processes them from the compiler callback).
//!
//! Upstream: symfony/dependency-injection Compiler/AbstractRecursivePass.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_expression_language::Expression;
use symfony_expression_language::php::stripcslashes;

use super::compiler_pass_interface::CompilerPassInterface;
use crate::argument::Argument;
use crate::class_metadata::{FunctionMetadata, FunctionReflector, ParameterMetadata};
use crate::container_builder::ContainerBuilder;
use crate::definition::Definition;
use crate::exception::{Error, ErrorKind, Result};
use crate::expression_language_provider::{ServiceCompiler, from_expression_error};
use crate::reference::Reference;

/// The properties of `AbstractRecursivePass`.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct RecursivePassState {
    /// `$currentId`: the id of the definition being walked.
    pub current_id: Option<String>,
    /// `$skipScalars`.
    pub skip_scalars: bool,
    process_expressions: bool,
    in_expression: bool,
}

fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

/// `\is_scalar($v)` or `!$v`.
fn is_scalar_or_falsy(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    ) || !value.is_truthy()
}

/// `$class !== $this->currentId`.
fn differs(class: &str, current_id: Option<&str>) -> bool {
    current_id != Some(class)
}

/// `AbstractRecursivePass::process($container)`: walks the container's
/// definitions (`processValue($container->getDefinitions(), true)`; the
/// array it returns is dropped, as upstream drops it).
pub fn recursive_process<P: AbstractRecursivePass + ?Sized>(
    pass: &mut P,
    container: &mut ContainerBuilder,
) -> Result<()> {
    let mut definitions = PhpArray::new();
    for (id, definition) in container.get_definitions().iter() {
        definitions.insert(id, definition.to_value());
    }
    pass.process_value(container, Value::Array(definitions), true)
        .map(|_| ())
}

/// `AbstractRecursivePass`.
pub trait AbstractRecursivePass: CompilerPassInterface {
    /// The pass's `AbstractRecursivePass` properties.
    fn state(&mut self) -> &mut RecursivePassState;

    /// `processValue($value, $isRoot)`; by default the parent's.
    fn process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        self.parent_process_value(container, value, is_root)
    }

    /// `AbstractRecursivePass::processValue()`: arrays, argument objects
    /// and definitions are walked, calling [`Self::process_value`] on
    /// each value they hold.
    fn parent_process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        if let Value::Array(array) = &value {
            let mut out = array.clone();
            for (k, v) in array.iter() {
                if self.state().skip_scalars && is_scalar_or_falsy(v) {
                    continue;
                }
                if is_root {
                    if let Some(definition) = Definition::from_value(v)
                        && definition.has_tag("container.excluded")
                    {
                        continue;
                    }
                    self.state().current_id = Some(key_string(k));
                }
                let processed = self.process_value(container, v.clone(), is_root)?;
                if !v.identical(&processed) {
                    out.insert(k.clone(), processed);
                }
            }
            return Ok(Value::Array(out));
        }
        if let Some(argument) = Argument::from_value(&value) {
            let values = self.process_value(container, Value::Array(argument.values()), false)?;
            argument.set_values(match values {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            })?;
            return Ok(value);
        }
        if self.state().process_expressions
            && let Some(expression) = crate::dumper::expression_text(&value)
        {
            self.process_expression(container, expression)?;
            return Ok(value);
        }
        if let Some(definition) = Definition::from_value(&value) {
            let arguments =
                self.process_value(container, Value::Array(definition.arguments()), false)?;
            definition.set_arguments(into_array(arguments));
            let properties =
                self.process_value(container, Value::Array(definition.properties()), false)?;
            definition.set_properties(into_array(properties));
            let calls =
                self.process_value(container, Value::Array(definition.method_calls()), false)?;
            definition.set_method_calls(&into_array(calls))?;

            let changes = definition.changes();
            if changes.iter().any(|c| c == "factory") {
                let mut factory = definition.factory();
                if let Value::String(s) = &factory
                    && s.as_bytes().starts_with(b"@=")
                {
                    factory = Expression::object(&s.as_bytes()[2..]);
                }
                let mut factory = self.process_value(container, factory, false)?;
                if let Some(expression) = crate::dumper::expression_text(&factory) {
                    let mut text = b"@=".to_vec();
                    text.extend_from_slice(expression.as_bytes());
                    factory = Value::from(PhpString::from(text));
                }
                definition.set_factory(factory);
            }
            if changes.iter().any(|c| c == "configurator") {
                let configurator =
                    self.process_value(container, definition.configurator(), false)?;
                definition.set_configurator(configurator);
            }
        }
        Ok(value)
    }

    /// `$this->getExpressionLanguage()->compile((string) $value, ['this' =>
    /// 'container', 'args' => 'args'])`, for what its service compiler
    /// does: each `service()` of a literal id processes `new
    /// Reference($id)`.
    fn process_expression(
        &mut self,
        container: &mut ContainerBuilder,
        expression: PhpString,
    ) -> Result<()> {
        let ids: Arc<Mutex<Vec<String>>> = Arc::default();
        let recorded = Arc::clone(&ids);
        let service_compiler: ServiceCompiler = Arc::new(move |arg: &PhpString| {
            let bytes = arg.as_bytes();
            let mut out = b"$this->get(".to_vec();
            // '""' === substr_replace($arg, '', 1, -1)
            if bytes.len() >= 2 && bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"' {
                let id = stripcslashes(&bytes[1..bytes.len() - 1]);
                recorded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(String::from_utf8_lossy(&id).into_owned());
                out.push(b'"');
                out.extend_from_slice(&id);
                out.push(b'"');
            } else {
                out.extend_from_slice(bytes);
            }
            out.push(b')');
            Ok(PhpString::from(out))
        });
        let language = crate::expression_language::new(
            None,
            container.get_expression_language_providers(),
            Some(service_compiler),
            None,
        )?;
        let mut names = PhpArray::new();
        names.insert("this", Value::from("container"));
        names.insert("args", Value::from("args"));
        language
            .compile(expression, &names)
            .map_err(|e| from_expression_error(&e))?;
        let ids = std::mem::take(&mut *ids.lock().unwrap_or_else(PoisonError::into_inner));
        for id in ids {
            self.state().in_expression = true;
            let arg =
                self.process_value(container, Value::from(Reference::new(id.as_str())), false);
            self.state().in_expression = false;
            let arg = arg?;
            if Reference::from_value(&arg).is_none() {
                return Err(Error::runtime(format!(
                    "\"{}::processValue()\" must return a Reference when processing an expression, \"{}\" returned for service(\"{id}\").",
                    self.class(),
                    arg.debug_type()
                )));
            }
        }
        Ok(())
    }

    /// `enableExpressionProcessing()`.
    fn enable_expression_processing(&mut self) {
        self.state().process_expressions = true;
    }

    /// `inExpression($reset)`.
    fn in_expression(&mut self, reset: bool) -> bool {
        let state = self.state();
        let in_expression = state.in_expression;
        if reset {
            state.in_expression = false;
        }
        in_expression
    }

    /// `getConstructor($definition, $required)`.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn get_constructor(
        &mut self,
        container: &mut ContainerBuilder,
        definition: &Definition,
        required: bool,
    ) -> Result<Option<FunctionReflector>> {
        let current_id = self.state().current_id.clone();
        let current = current_id.as_deref().unwrap_or("");
        if definition.is_synthetic() {
            return Ok(None);
        }

        let factory = definition.factory();
        if let Value::String(factory) = &factory {
            let factory = factory.to_string_lossy().into_owned();
            if factory.starts_with("@=") {
                return Ok(Some(FunctionReflector::VariadicClosure {
                    is_method: false,
                }));
            }
            let Some(function) = container
                .class_registry()
                .function(&factory)
                .or_else(|| builtin_function(&factory))
            else {
                return Err(Error::runtime(format!(
                    "Invalid service \"{current}\": function \"{factory}\" does not exist."
                )));
            };
            if let Some(file) = &function.file
                && php2rs_compatibility_tools::value::path::to_path(file.as_bytes())
                    .is_some_and(|p| p.exists())
            {
                container.file_exists(file, &crate::container_builder::TrackContents::Yes)?;
            }
            return Ok(Some(FunctionReflector::Function((*function).clone())));
        }

        if factory.is_truthy() {
            let factory = into_array(factory);
            let class = factory.get(&Key::Int(0)).cloned().unwrap_or_default();
            let method = factory
                .get(&Key::Int(1))
                .and_then(Value::to_php_string)
                .map_or_default(|s| s.to_string_lossy().into_owned());

            if method == "__construct" {
                return Err(Error::runtime(format!(
                    "Invalid service \"{current}\": \"__construct()\" cannot be used as a factory method."
                )));
            }

            let class = if let Some(reference) = Reference::from_value(&class) {
                if reference.id() == "service_container"
                    && let Some(container_class) = container
                        .class_registry()
                        .class(crate::container_builder::CONTAINER_CLASS)
                    && let Some((declaring, found)) = container
                        .class_registry()
                        .find_method(&container_class, &method)
                {
                    return Ok(Some(FunctionReflector::Method {
                        class: declaring,
                        method: found,
                    }));
                }
                let mut factory_definition = container.find_definition(reference.id())?;
                loop {
                    let class = factory_definition.class();
                    if class.is_some() {
                        break class;
                    }
                    let Some(parent) = factory_definition.parent() else {
                        break None;
                    };
                    factory_definition = container.find_definition(&parent)?;
                }
            } else if let Some(inline) = Definition::from_value(&class) {
                inline.class()
            } else if class.is_null() {
                definition.class()
            } else {
                class
                    .to_php_string()
                    .map(|s| s.to_string_lossy().into_owned())
            };

            let class_definition = Definition::new(class.as_deref(), PhpArray::new());
            return self
                .get_reflection_method(container, &class_definition, &method)
                .map(Some);
        }

        let mut definition = definition.clone();
        let class = loop {
            let class = definition.class();
            if class.is_some() {
                break class;
            }
            let Some(parent) = definition.parent() else {
                break None;
            };
            definition = container.find_definition(&parent)?;
        };

        let reflected = match container.get_reflection_class(class.as_deref(), true) {
            Ok(r) => r,
            Err(e) if e.instance_of("ReflectionException") => {
                return Err(Error::runtime(format!(
                    "Invalid service \"{current}\": {}",
                    lcfirst(&e.message())
                )));
            }
            Err(e) => return Err(e),
        };
        let Some(r) = reflected else {
            let Some(class) = class else {
                return Err(Error::runtime(format!(
                    "Invalid service \"{current}\": the class is not set."
                )));
            };
            return Err(Error::runtime(format!(
                "Invalid service \"{current}\": class \"{class}\" does not exist."
            )));
        };
        let class = class.unwrap_or_default();
        let Some((declaring, constructor)) =
            container.class_registry().find_method(&r, "__construct")
        else {
            if required {
                let named = if differs(&class, current_id.as_deref()) {
                    format!(" \"{class}\"")
                } else {
                    String::new()
                };
                return Err(Error::runtime(format!(
                    "Invalid service \"{current}\": class{named} has no constructor."
                )));
            }
            return Ok(None);
        };
        if !constructor.is_public() {
            let whose = if differs(&class, current_id.as_deref()) {
                format!("constructor of class \"{class}\"")
            } else {
                "its constructor".to_string()
            };
            return Err(Error::runtime(format!(
                "Invalid service \"{current}\": {whose} must be public. Did you miss configuring a factory or a static constructor? Try using the \"#[Autoconfigure(constructor: ...)]\" attribute for the latter."
            )));
        }
        Ok(Some(FunctionReflector::Method {
            class: declaring,
            method: constructor,
        }))
    }

    /// `getReflectionMethod($definition, $method)`.
    fn get_reflection_method(
        &mut self,
        container: &mut ContainerBuilder,
        definition: &Definition,
        method: &str,
    ) -> Result<FunctionReflector> {
        if method == "__construct" {
            return self.get_constructor(container, definition, true)?.ok_or_else(|| {
                Error::new(
                    ErrorKind::Other("TypeError".to_string()),
                    "Symfony\\Component\\DependencyInjection\\Compiler\\AbstractRecursivePass::getReflectionMethod(): Return value must be of type ReflectionFunctionAbstract, null returned",
                )
            });
        }
        let current_id = self.state().current_id.clone();
        let current = current_id.as_deref().unwrap_or("");

        let mut definition = definition.clone();
        let class = loop {
            let class = definition.class();
            if class.is_some() {
                break class;
            }
            let Some(parent) = definition.parent() else {
                break None;
            };
            definition = container.find_definition(&parent)?;
        };
        let Some(class) = class else {
            return Err(Error::runtime(format!(
                "Invalid service \"{current}\": the class is not set."
            )));
        };
        let Some(r) = container.get_reflection_class(Some(&class), true)? else {
            return Err(Error::runtime(format!(
                "Invalid service \"{current}\": class \"{class}\" does not exist."
            )));
        };
        let named = if differs(&class, current_id.as_deref()) {
            format!("{class}::{method}")
        } else {
            method.to_string()
        };
        let registry = container.class_registry();
        let Some((declaring, found)) = registry.find_method(&r, method) else {
            for magic in ["__call", "__callStatic"] {
                if registry
                    .find_method(&r, magic)
                    .is_some_and(|(_, m)| m.is_public())
                {
                    return Ok(FunctionReflector::VariadicClosure { is_method: true });
                }
            }
            return Err(Error::runtime(format!(
                "Invalid service \"{current}\": method \"{named}()\" does not exist."
            )));
        };
        if !found.is_public() {
            return Err(Error::runtime(format!(
                "Invalid service \"{current}\": method \"{named}()\" must be public."
            )));
        }
        Ok(FunctionReflector::Method {
            class: declaring,
            method: found,
        })
    }
}

fn into_array(value: Value) -> PhpArray {
    match value {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

/// `lcfirst()`.
fn lcfirst(text: &str) -> String {
    let mut bytes = text.as_bytes().to_vec();
    if let Some(first) = bytes.first_mut() {
        first.make_ascii_lowercase();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The functions of PHP that the ported passes use as a factory: a class
/// registry does not have to declare them.
fn builtin_function(name: &str) -> Option<Arc<FunctionMetadata>> {
    name.trim_start_matches('\\')
        .eq_ignore_ascii_case("current")
        .then(|| {
            Arc::new(FunctionMetadata {
                name: "current".to_owned(),
                parameters: vec![ParameterMetadata::new("array", Some("object|array"))],
                return_type: Some("mixed".to_owned()),
                ..FunctionMetadata::default()
            })
        })
}

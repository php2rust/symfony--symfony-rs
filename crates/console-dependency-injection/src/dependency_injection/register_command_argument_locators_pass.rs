//! Port of Symfony\Component\Console\DependencyInjection\RegisterCommandArgumentLocatorsPass.php:
//! creates the service locators that `ServiceValueResolver` reads the
//! services of commands' arguments from.
//!
//! Classes, their methods and their parameters' attributes are read from
//! the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console DependencyInjection/RegisterCommandArgumentLocatorsPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::json::JsonFlags;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::php::json_encode_with;
use symfony_dependency_injection::argument::BoundArgument;
use symfony_dependency_injection::attribute::{AUTOWIRE_INLINE, autowire};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassRegistry, FunctionReflector, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{
    AUTOWIRE, CompilerPassInterface, DeclaringClass, ServiceLocatorTagPass, TARGET, allows_null,
    attribute_is_a, build_definition, export_type, new_attribute_instance, new_autowire_attribute,
    parse_target_name,
};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::{ContainerBuilder, DefinitionError, Error, Reference, Result};

use crate::{AS_COMMAND, as_command_from_attribute, offset};

const INPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Input\\InputInterface";
const RAW_INPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Input\\RawInputInterface";
const OUTPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Output\\OutputInterface";

/// `RegisterCommandArgumentLocatorsPass`.
#[derive(Debug, Clone, Default)]
pub struct RegisterCommandArgumentLocatorsPass;

impl RegisterCommandArgumentLocatorsPass {
    /// `RegisterCommandArgumentLocatorsPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\DependencyInjection\\RegisterCommandArgumentLocatorsPass";

    /// `new RegisterCommandArgumentLocatorsPass()`.
    pub fn new() -> Self {
        Self
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `isset($value[0])`: a non-empty string, or an array with a non-null
/// first entry.
fn has_first(value: Option<&Value>) -> bool {
    match value {
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => a.get(&Key::Int(0)).is_some_and(|v| !v.is_null()),
        _ => false,
    }
}

/// `preg_replace('/(^|[(|&])\\\\/', '\1', $type)`: the backslash at the
/// start of each class name removed.
fn strip_backslashes(type_: &str) -> String {
    let mut out = String::with_capacity(type_.len());
    let mut at_name_start = true;
    for c in type_.chars() {
        if c == '\\' && at_name_start {
            at_name_start = false;
            continue;
        }
        at_name_start = matches!(c, '(' | '|' | '&');
        out.push(c);
    }
    out
}

/// The types of a composite type that are no class.
const BUILTIN_TYPES: [&str; 9] = [
    "int", "string", "array", "bool", "float", "iterable", "object", "callable", "null",
];

/// `class_exists($type) || interface_exists($type, false)`.
fn class_or_interface_exists(registry: &ClassRegistry, type_: &str) -> bool {
    registry.class(type_).is_some_and(|c| {
        matches!(
            c.kind,
            ClassKind::Class | ClassKind::Interface | ClassKind::Enum
        )
    })
}

/// `strncmp($type, $class, strrpos($class, '\\'))`: the type starts with
/// the class's namespace (with no namespace, `strrpos()` is false and
/// zero bytes are compared).
fn same_namespace(type_: &str, class: &str) -> bool {
    let n = class.rfind('\\').unwrap_or(0);
    type_.as_bytes().get(..n) == class.as_bytes().get(..n)
}

/// `($r->getAttributes(AsCommand::class)[0] ?? null)?->newInstance()->name`.
fn as_command_name(attributes: &[AttributeMetadata]) -> Result<Option<String>> {
    attributes
        .iter()
        .find(|a| {
            a.class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(AS_COMMAND)
        })
        .map(|a| as_command_from_attribute(a).map(|attribute| attribute.name))
        .transpose()
}

/// `explode('|', ltrim($name, '|'))[0]`: the name without its aliases and
/// the mark of a hidden command.
fn first_name(name: &str) -> &str {
    let name = name.trim_start_matches('|');
    name.split_once('|').map_or(name, |(first, _)| first)
}

/// `isset($bindings[$key])`: the binding under `key`, if any.
fn binding(bindings: &PhpArray, key: &str) -> Option<BoundArgument> {
    bindings
        .get(&Key::from(key))
        .and_then(BoundArgument::from_value)
}

impl CompilerPassInterface for RegisterCommandArgumentLocatorsPass {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    #[expect(clippy::too_many_lines, reason = "mirrors upstream's process()")]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("console.argument_resolver.service") {
            return Ok(());
        }

        let registry = container.class_registry();
        let mut service_locators = PhpArray::new();

        let tagged =
            container.find_tagged_service_ids("console.command.service_arguments", true)?;
        for (id, tags) in tagged.iter() {
            let mut def = container.get_definition(id)?;
            let mut class = def.class().filter(|c| !c.is_empty() && c != "0");
            let mut autowire = def.is_autowired();
            let mut bindings = def.bindings();

            // Resolve service class, taking parent definitions into account
            while let Some(parent) = def.parent() {
                def = container.find_definition(&parent)?;
                if class.is_none() {
                    class = def.class().filter(|c| !c.is_empty() && c != "0");
                }
                for (k, v) in def.bindings().iter() {
                    if !bindings.contains_key(k) {
                        bindings.insert(k.clone(), v.clone());
                    }
                }
            }
            let class = container
                .get_parameter_bag()
                .resolve_value(&class.map_or(Value::Null, Value::from), &[])?;
            let class = text(&class);

            let Some(r) = container.get_reflection_class(Some(&class), true)? else {
                return Err(Error::invalid_argument(format!(
                    "Class \"{class}\" used for command \"{id}\" cannot be found."
                )));
            };

            // Get all console.command tags to find command names and their methods
            let command_tags = container.get_definition(id)?.tag("console.command");
            let mut manual_arguments = PhpArray::new();

            // the class-level name prefixes the names declared on methods, as in AddConsoleCommandPass
            let prefix = command_tags
                .values()
                .filter_map(Value::as_array)
                .find(|tag| offset(tag, "method").is_none_or(|method| text(&method) == "__invoke"))
                .and_then(|tag| offset(tag, "command"))
                .map(|command| text(&command));
            let prefix = match prefix {
                Some(prefix) => prefix,
                None => as_command_name(&r.attributes)?.unwrap_or_default(),
            };
            let prefix = first_name(&prefix);

            // Validate and collect explicit per-arguments service references
            for attributes in tags.values() {
                let attributes = attributes.as_array().cloned().unwrap_or_default();
                if offset(&attributes, "argument").is_none() && offset(&attributes, "id").is_none()
                {
                    autowire = true;
                    continue;
                }
                for k in ["argument", "id"] {
                    if !has_first(attributes.get(&Key::from(k))) {
                        let encoded = json_encode_with(
                            &Value::Array(attributes),
                            JsonFlags {
                                unescaped_unicode: true,
                                ..JsonFlags::default()
                            },
                            false,
                        )
                        .map_or_else(
                            || "false".to_string(),
                            |b| String::from_utf8_lossy(&b).into_owned(),
                        );
                        return Err(Error::invalid_argument(format!(
                            "Missing \"{k}\" attribute on tag \"console.command.service_arguments\" {encoded} for service \"{id}\"."
                        )));
                    }
                }

                let argument = attributes
                    .get(&Key::from("argument"))
                    .cloned()
                    .unwrap_or_default();
                let target = attributes
                    .get(&Key::from("id"))
                    .cloned()
                    .unwrap_or_default();
                manual_arguments.insert(Key::from(text(&argument).as_str()), target);
            }

            for command_tag in command_tags.values() {
                let command_tag = command_tag.as_array().cloned().unwrap_or_default();
                let method_name = offset(&command_tag, "method")
                    .map_or_else(|| "__invoke".to_string(), |m| text(&m));

                let Some((declaring_class, method)) = registry.find_method(&r, &method_name) else {
                    continue;
                };

                // Command::run() resolves aliases and abbreviations before ServiceValueResolver looks up the locator.
                let command_name = if let Some(command) = offset(&command_tag, "command") {
                    text(&command)
                } else {
                    let mut name = as_command_name(&method.attributes)?;
                    if name.is_none() && method_name == "__invoke" {
                        name = match registry.class(&declaring_class) {
                            Some(class) => as_command_name(&class.attributes)?,
                            None => None,
                        };
                    }
                    name.unwrap_or_default()
                };
                let mut command_name = first_name(&command_name).to_owned();

                if command_name.is_empty() || command_name == "0" {
                    continue;
                }

                if method_name != "__invoke" && !prefix.is_empty() {
                    command_name = format!("{prefix}:{command_name}");
                }

                let declaring_parent = registry
                    .class(&declaring_class)
                    .and_then(|c| c.parent.clone());
                let declaring = DeclaringClass {
                    name: Some(&declaring_class),
                    parent: declaring_parent.as_deref(),
                };
                let function = format!("{declaring_class}::{}", method.name);
                let reflector = FunctionReflector::Method {
                    class: declaring_class.clone(),
                    method: method.clone(),
                };
                let mut arguments = PhpArray::new();
                let mut errored_ids = 0;

                for p in &method.parameters {
                    let exported = export_type(p, false, declaring).unwrap_or_default();
                    let mut target = exported.trim_start_matches('?').to_string();
                    let type_ = strip_backslashes(&target);
                    let mut invalid_behavior = InvalidBehavior::Ignore;
                    let mut autowire_attributes: Vec<_> = Vec::new();
                    let p_name = Key::from(p.name.as_str());

                    if let Some(manual) = manual_arguments.get(&p_name) {
                        target = text(manual);
                        if target.starts_with('?') {
                            target.remove(0);
                            if target.is_empty() {
                                return Err(Error::invalid_argument(format!(
                                    "A \"console.command.service_arguments\" tag must have non-empty \"id\" attributes for service \"{id}\"."
                                )));
                            } else if allows_null(p) && !p.is_optional {
                                invalid_behavior = InvalidBehavior::Null;
                            }
                        } else {
                            invalid_behavior = InvalidBehavior::RuntimeException;
                        }
                    } else {
                        let (name, parsed_name) = parse_target_name(p, &function)?;
                        let found = [
                            format!("{type_} ${name}"),
                            format!("{type_} ${parsed_name}"),
                            format!("${name}"),
                            type_.clone(),
                        ]
                        .into_iter()
                        .find_map(|k| binding(&bindings, &k));
                        if let Some(binding) = found {
                            let mut values = binding.values();
                            values.insert(Key::Int(2), Value::Bool(true));
                            binding.set_values(&values);

                            arguments.insert(p_name, binding.value());

                            continue;
                        }

                        autowire_attributes = p
                            .attributes
                            .iter()
                            .filter(|a| attribute_is_a(&registry, &a.class, AUTOWIRE))
                            .collect();
                        if !autowire
                            || (autowire_attributes.is_empty()
                                && (type_.is_empty() || !target.starts_with(['\\', '('])))
                        {
                            continue;
                        } else if autowire_attributes.is_empty() && is_enum(&registry, &type_) {
                            // Do not attempt to register enum typed arguments if not already present in bindings
                            continue;
                        } else if !allows_null(p) {
                            invalid_behavior = if autowire_attributes.is_empty() {
                                InvalidBehavior::RuntimeException
                            } else {
                                InvalidBehavior::Exception
                            };
                        }
                    }

                    // Skip console-specific types that are resolved by other resolvers
                    if [INPUT_INTERFACE, RAW_INPUT_INTERFACE, OUTPUT_INTERFACE]
                        .contains(&type_.as_str())
                    {
                        continue;
                    }

                    if let Some(first) = autowire_attributes.first() {
                        let attribute = new_autowire_attribute(first)?;
                        let attribute_value = autowire::value_of(&attribute);
                        let value = container
                            .get_parameter_bag()
                            .resolve_value(&attribute_value, &[])?;
                        let attribute_class = attribute
                            .as_object()
                            .map_or_default(|o| o.class().to_string());

                        if attribute_is_a(&registry, &attribute_class, AUTOWIRE_INLINE) {
                            let definition = build_definition(
                                &registry, &attribute, value, &type_, p, &reflector,
                            )?;
                            arguments.insert(p_name, definition.to_value());
                        } else if let Some(reference) = Reference::from_value(&value) {
                            let reference = if type_.is_empty() {
                                Reference::with_behavior(reference.id(), invalid_behavior)
                            } else {
                                Reference::typed(
                                    reference.id(),
                                    type_.as_str(),
                                    invalid_behavior,
                                    Some(p.name.clone()),
                                    PhpArray::new(),
                                )
                            };
                            arguments.insert(p_name, Value::from(reference));
                        } else {
                            let value_id = format!(".value.{}", ContainerBuilder::hash(&value));
                            container
                                .register(&value_id, Some("mixed"))?
                                .set_factory(Value::from("current"))
                                .add_argument(Value::Array(PhpArray::list([value])));
                            arguments.insert(p_name, Value::from(Reference::new(value_id)));
                        }

                        continue;
                    }

                    let missing = type_
                        .split(['(', ')', '|', '&'])
                        .filter(|t| !t.is_empty() && !BUILTIN_TYPES.contains(t))
                        .any(|t| !class_or_interface_exists(&registry, t));
                    if missing && !p.is_optional && !allows_null(p) {
                        let mut message = format!(
                            "Cannot determine command argument for \"{class}::{}()\": the ${} argument is type-hinted with the non-existent class or interface: \"{type_}\".",
                            method.name, p.name
                        );

                        // See if the type-hint lives in the same namespace as the command
                        if same_namespace(&type_, &class) {
                            message.push_str(" Did you forget to add a use statement?");
                        }

                        let errored_id = format!(
                            ".errored.{}",
                            ContainerBuilder::hash(&Value::from(message.as_str()))
                        );
                        container
                            .register(&errored_id, Some(&type_))?
                            .add_error(DefinitionError::Text(message));

                        arguments.insert(
                            p_name,
                            Value::from(Reference::with_behavior(
                                errored_id,
                                InvalidBehavior::RuntimeException,
                            )),
                        );
                        errored_ids += 1;
                    } else {
                        let (name, _) = parse_target_name(p, &function)?;
                        let target_attribute = target_attribute(p)?;
                        let target = strip_backslashes(&target);
                        let value = if type_.is_empty() {
                            Value::from(Reference::with_behavior(target, invalid_behavior))
                        } else {
                            Value::from(Reference::typed(
                                target,
                                type_.as_str(),
                                invalid_behavior,
                                Some(name),
                                target_attribute
                                    .map_or_else(PhpArray::new, |t| PhpArray::list([t])),
                            ))
                        };
                        arguments.insert(p_name, value);
                    }
                }

                if !arguments.is_empty() {
                    let caller = (arguments.len() != errored_ids).then_some(command_name.as_str());
                    let locator = ServiceLocatorTagPass::register(container, &arguments, caller)?;
                    service_locators.insert(Key::from(command_name.as_str()), Value::from(locator));
                }
            }
        }

        let locator = ServiceLocatorTagPass::register(container, &service_locators, None)?;
        container
            .get_definition("console.argument_resolver.service")?
            .replace_argument(0, Value::from(locator))?;
        Ok(())
    }
}

/// `is_subclass_of($type, \UnitEnum::class)`.
fn is_enum(registry: &ClassRegistry, type_: &str) -> bool {
    registry
        .class(type_)
        .is_some_and(|c| c.kind == ClassKind::Enum)
}

/// The `$attribute` that `Target::parseName($p, $attribute)` gives: the
/// parameter's `#[Target]` instance, its name defaulting to the
/// parameter's.
fn target_attribute(p: &ParameterMetadata) -> Result<Option<Value>> {
    let Some(target) = p.attributes.iter().find(|a| {
        a.class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(TARGET)
    }) else {
        return Ok(None);
    };
    let instance = new_attribute_instance(target)?;
    let Some(object) = instance.as_object() else {
        return Ok(Some(instance));
    };
    if object
        .properties()
        .get(&Key::from("name"))
        .is_none_or(Value::is_null)
    {
        let mut properties = object.properties();
        properties.insert("name", Value::from(p.name.as_str()));
        return Ok(Some(Value::new_object(
            php2rs_compatibility_tools::value::object::GenericObject::new(TARGET, properties),
        )));
    }
    Ok(Some(instance))
}

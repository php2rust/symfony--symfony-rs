//! Port of Symfony\Component\HttpKernel\DependencyInjection\RegisterControllerArgumentLocatorsPass.php:
//! creates the service locators `ServiceValueResolver` reads, one per
//! controller action, mapping each argument to the service that fills it
//! (explicit tag arguments, bindings, `#[Autowire]` attributes, or the
//! argument's type).
//!
//! The controllers' methods and parameters, and `class_exists()` /
//! `interface_exists()`, come from the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/RegisterControllerArgumentLocatorsPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::BoundArgument;
use symfony_dependency_injection::attribute::{self, autowire};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, FunctionReflector, MethodMetadata,
    ParameterMetadata, Visibility,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, DeclaringClass, ServiceLocatorTagPass, allows_null, attribute_is_a,
    build_definition, class_methods, export_type, new_autowire_attribute, parse_target_name,
};
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::{ContainerBuilder, Error, InvalidBehavior, Reference, Result};

const AUTOWIRE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire";
const TARGET: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Target";
const MAP_QUERY_STRING: &str = "Symfony\\Component\\HttpKernel\\Attribute\\MapQueryString";
const MAP_REQUEST_PAYLOAD: &str = "Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload";
const PROPERTY_INFO_WARMER: &str = "property_info.cache_warmer";
const SERIALIZE_WARMER: &str = "serialize_controller_result_listener.cache_warmer";
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";
const RESPONSE: &str = "Symfony\\Component\\HttpFoundation\\Response";
const SESSION_INTERFACE: &str = "Symfony\\Component\\HttpFoundation\\Session\\SessionInterface";

/// `class RegisterControllerArgumentLocatorsPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterControllerArgumentLocatorsPass;

impl RegisterControllerArgumentLocatorsPass {
    /// `RegisterControllerArgumentLocatorsPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\DependencyInjection\\RegisterControllerArgumentLocatorsPass";

    /// `new RegisterControllerArgumentLocatorsPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `preg_replace('/(^|[(|&])\\\\/', '\1', $type)`: the leading backslash
/// of each class name in a type.
fn strip_leading_backslashes(type_: &str) -> String {
    let mut out = String::with_capacity(type_.len());
    let mut previous: Option<char> = None;
    for c in type_.chars() {
        let at_start = previous.is_none_or(|p| matches!(p, '(' | '|' | '&'));
        if c == '\\' && at_start && previous.is_none_or(|p| p != '\\') {
            // `(^|[(|&])\\`: drop this backslash, keep the separator.
            previous = Some('\u{0}');
            continue;
        }
        out.push(c);
        previous = Some(c);
    }
    out
}

/// `isset($attributes[$k][0])`: a non-empty string, or an array with a
/// non-null first entry.
fn isset_first(attributes: &PhpArray, key: &str) -> bool {
    match attributes.get(&Key::from(key)) {
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => a.get(&Key::Int(0)).is_some_and(|v| !v.is_null()),
        _ => false,
    }
}

/// `isset($attributes[$key])`.
fn isset(attributes: &PhpArray, key: &str) -> bool {
    attributes
        .get(&Key::from(key))
        .is_some_and(|v| !v.is_null())
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `class_exists($name)`.
fn class_exists(registry: &ClassRegistry, name: &str) -> bool {
    registry
        .class(name)
        .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum))
}

/// `interface_exists($name, false)`.
fn interface_exists(registry: &ClassRegistry, name: &str) -> bool {
    registry
        .class(name)
        .is_some_and(|c| c.kind == ClassKind::Interface)
}

/// `is_subclass_of($type, \UnitEnum::class)`.
fn is_enum(registry: &ClassRegistry, name: &str) -> bool {
    registry
        .class(name)
        .is_some_and(|c| c.kind == ClassKind::Enum)
        || (!name.eq_ignore_ascii_case("UnitEnum") && registry.is_a(name, "UnitEnum"))
}

/// Whether the type names a class or an interface that does not exist: a
/// union or an intersection type by each of its names.
fn names_missing_class(registry: &ClassRegistry, type_: &str) -> bool {
    const BUILTIN: [&str; 9] = [
        "int", "string", "array", "bool", "float", "iterable", "object", "callable", "null",
    ];
    type_
        .split(['(', ')', '|', '&'])
        .filter(|name| !name.is_empty() && !BUILTIN.contains(name))
        .any(|name| !class_exists(registry, name) && !interface_exists(registry, name))
}

/// The classes that `#[MapRequestPayload]` and `#[MapQueryString]` map the
/// request to, for the cache warmer of symfony/property-info.
fn payload_classes(
    registry: &ClassRegistry,
    parameter: &ParameterMetadata,
    declaring: DeclaringClass<'_>,
    classes: &mut Vec<String>,
) {
    let is = |attribute: &AttributeMetadata, class| {
        attribute_is_a(registry, attribute.class.trim_start_matches('\\'), class)
    };
    let payload_attributes: Vec<_> = parameter
        .attributes
        .iter()
        .filter(|a| is(a, MAP_REQUEST_PAYLOAD))
        .collect();
    if payload_attributes.is_empty()
        && !parameter.attributes.iter().any(|a| is(a, MAP_QUERY_STRING))
    {
        return;
    }

    let mut add = |class: &str| {
        if class_exists(registry, class) && !classes.iter().any(|known| known == class) {
            classes.push(class.to_owned());
        }
    };
    if let Some(class) = export_type(parameter, true, declaring) {
        add(&class);
    }
    for attribute in payload_attributes {
        let type_ = [Key::from("type"), Key::Int(5)]
            .iter()
            .find_map(|key| attribute.arguments.get(key).filter(|v| !v.is_null()));
        if let Some(Value::String(class)) = type_ {
            add(&class.to_string_lossy());
        }
    }
}

/// `strncmp($type, $class, strrpos($class, '\\'))`: the type is in the
/// controller's namespace (`strrpos()` is `false`, read as 0, without a
/// namespace).
fn same_namespace(type_: &str, class: &str) -> bool {
    let n = class.rfind('\\').unwrap_or(0);
    type_.as_bytes().get(..n) == class.as_bytes().get(..n)
}

/// `$p->getAttributes(Autowire::class, \ReflectionAttribute::IS_INSTANCEOF)`.
fn autowire_attributes<'a>(
    registry: &ClassRegistry,
    parameter: &'a ParameterMetadata,
) -> Vec<&'a symfony_dependency_injection::class_metadata::AttributeMetadata> {
    parameter
        .attributes
        .iter()
        .filter(|a| attribute_is_a(registry, a.class.trim_start_matches('\\'), AUTOWIRE))
        .collect()
}

/// A controller method: its reflector and parameters.
struct Action {
    declaring: String,
    method: MethodMetadata,
}

/// What the tags and the class give one controller service.
struct Controller<'a> {
    id: &'a str,
    class: String,
    autowire: bool,
    bindings: PhpArray,
    /// `$methods`, by lowercased name.
    methods: Vec<(String, Action)>,
    /// `$arguments[$method][$parameter]`: the explicit service ids.
    arguments: Vec<(String, Vec<(String, String)>)>,
}

impl Controller<'_> {
    fn explicit(&self, method: &str, parameter: &str) -> Option<&str> {
        self.arguments
            .iter()
            .find(|(m, _)| m == method)
            .and_then(|(_, params)| params.iter().find(|(p, _)| p == parameter))
            .map(|(_, id)| id.as_str())
    }
}

impl RegisterControllerArgumentLocatorsPass {
    /// The `controller.service_arguments` tags of one service: explicit
    /// arguments, and whether a bare tag turns autowiring on.
    fn read_tags(controller: &mut Controller<'_>, tags: &PhpArray) -> Result<()> {
        let id = controller.id;
        for attributes in tags.values() {
            let attributes = attributes.as_array().cloned().unwrap_or_default();
            if !isset(&attributes, "action")
                && !isset(&attributes, "argument")
                && !isset(&attributes, "id")
            {
                controller.autowire = true;
                continue;
            }
            for k in ["action", "argument", "id"] {
                if !isset_first(&attributes, k) {
                    let json = php2rs_compatibility_tools::value::json::encode(
                        &Value::Array(attributes),
                        php2rs_compatibility_tools::value::json::JSON_UNESCAPED_UNICODE,
                        512,
                    )
                    .ok()
                    .and_then(|e| e.json)
                    .unwrap_or_default();
                    return Err(Error::invalid_argument(format!(
                        "Missing \"{k}\" attribute on tag \"controller.service_arguments\" {json} for service \"{id}\"."
                    )));
                }
            }
            let action_attribute =
                string(attributes.get(&Key::from("action")).unwrap_or(&Value::Null));
            let action = action_attribute.to_lowercase();
            let Some((_, method)) = controller.methods.iter().find(|(m, _)| *m == action) else {
                return Err(Error::invalid_argument(format!(
                    "Invalid \"action\" attribute on tag \"controller.service_arguments\" for service \"{id}\": no public \"{action_attribute}()\" method found on class \"{}\".",
                    controller.class
                )));
            };
            let method_name = method.method.name.clone();
            let argument = attributes
                .get(&Key::from("argument"))
                .cloned()
                .unwrap_or_default();
            let found = method.method.parameters.iter().find(|p| {
                // `$attributes['argument'] === $p->name`.
                matches!(&argument, Value::String(s) if s.as_bytes() == p.name.as_bytes())
            });

            let Some(parameter) = found else {
                return Err(Error::invalid_argument(format!(
                    "Invalid \"controller.service_arguments\" tag for service \"{id}\": method \"{method_name}()\" has no \"{}\" argument on class \"{}\".",
                    string(&argument),
                    controller.class
                )));
            };
            let parameter_name = parameter.name.clone();
            let service = string(attributes.get(&Key::from("id")).unwrap_or(&Value::Null));
            // `if (!isset($arguments[$r->name][$p->name])) { ... = $attributes['id']; }`
            if let Some((_, params)) = controller
                .arguments
                .iter_mut()
                .find(|(m, _)| *m == method_name)
            {
                if !params.iter().any(|(p, _)| *p == parameter_name) {
                    params.push((parameter_name, service));
                }
            } else {
                controller
                    .arguments
                    .push((method_name, vec![(parameter_name, service)]));
            }
        }
        Ok(())
    }

    /// The argument map of one action, and how many of its arguments
    /// are errored references.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream loop, kept in its order"
    )]
    fn action_arguments(
        container: &mut ContainerBuilder,
        controller: &Controller<'_>,
        action: &Action,
        mut property_info_classes: Option<&mut Vec<String>>,
    ) -> Result<(PhpArray, usize)> {
        let registry = container.class_registry();
        let class_metadata = registry.class(&action.declaring);
        let declaring = DeclaringClass {
            name: class_metadata.as_ref().map(|c| c.name.as_str()),
            parent: class_metadata.as_ref().and_then(|c| c.parent.as_deref()),
        };
        let r_name = action.method.name.as_str();
        let function = format!("{}::{r_name}", action.declaring);
        let mut args = PhpArray::new();
        let mut errored_ids = 0usize;

        for p in &action.method.parameters {
            if let Some(classes) = property_info_classes.as_deref_mut() {
                payload_classes(&registry, p, declaring, classes);
            }

            let mut target = export_type(p, false, declaring)
                .unwrap_or_default()
                .trim_start_matches('?')
                .to_owned();
            let type_ = strip_leading_backslashes(&target);
            let mut invalid_behavior = InvalidBehavior::Ignore;
            let p_allows_null = allows_null(p);
            let mut autowire_attrs = Vec::new();

            if let Some(explicit) = controller.explicit(r_name, &p.name) {
                if let Some(optional) = explicit.strip_prefix('?') {
                    optional.clone_into(&mut target);
                    if target.is_empty() {
                        return Err(Error::invalid_argument(format!(
                            "A \"controller.service_arguments\" tag must have non-empty \"id\" attributes for service \"{}\".",
                            controller.id
                        )));
                    } else if p_allows_null && !p.is_optional {
                        invalid_behavior = InvalidBehavior::Null;
                    }
                } else {
                    explicit.clone_into(&mut target);
                    invalid_behavior = InvalidBehavior::RuntimeException;
                }
            } else {
                let (name, parsed_name) = parse_target_name(p, &function)?;
                let binding_names = [
                    format!("{type_} ${name}"),
                    format!("{type_} ${parsed_name}"),
                    format!("${name}"),
                    type_.clone(),
                ];
                let binding = binding_names.iter().find_map(|binding_name| {
                    controller
                        .bindings
                        .get(&Key::from(binding_name.as_str()))
                        .filter(|v| !v.is_null())
                        .and_then(BoundArgument::from_value)
                });
                if let Some(binding) = binding {
                    let mut values = binding.values();
                    let binding_value = values.get(&Key::Int(0)).cloned().unwrap_or_default();
                    values.insert(2, Value::Bool(true));
                    binding.set_values(&values);

                    args.insert(p.name.as_str(), binding_value);

                    continue;
                }
                if !controller.autowire {
                    continue;
                }
                autowire_attrs = autowire_attributes(&registry, p);
                if autowire_attrs.is_empty()
                    && (type_.is_empty() || !target.starts_with(['\\', '(']))
                {
                    continue;
                } else if autowire_attrs.is_empty() && is_enum(&registry, &type_) {
                    // do not attempt to register enum typed arguments if not already present in bindings
                    continue;
                } else if !p_allows_null {
                    invalid_behavior = InvalidBehavior::RuntimeException;
                }
            }

            if type_ == REQUEST || type_ == SESSION_INTERFACE || type_ == RESPONSE {
                continue;
            }

            if let Some(first) = autowire_attrs.first() {
                invalid_behavior = if p_allows_null {
                    InvalidBehavior::Null
                } else {
                    InvalidBehavior::Exception
                };
                // `$attribute->newInstance()`: a subclass of `Autowire` by
                // the constructor of its class metadata.
                let attribute = attribute::new_instance_in(&registry, first)?;
                let value = container
                    .get_parameter_bag()
                    .resolve_value(&autowire::value_of(&attribute), &[])?;

                let attribute_class = attribute
                    .as_object()
                    .map_or_else(String::new, |o| o.class().to_string());
                if attribute_is_a(&registry, &attribute_class, attribute::AUTOWIRE_INLINE) {
                    let reflector = FunctionReflector::Method {
                        class: action.declaring.clone(),
                        method: action.method.clone(),
                    };
                    let definition =
                        build_definition(&registry, &attribute, value, &type_, p, &reflector)?;
                    args.insert(p.name.as_str(), definition.to_value());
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
                    args.insert(p.name.as_str(), Value::from(reference));
                } else {
                    let id = format!(".value.{}", ContainerBuilder::hash(&value));
                    container
                        .register(&id, Some("mixed"))?
                        .set_factory(Value::from("current"))
                        .add_argument(Value::Array(PhpArray::list([value])));
                    args.insert(p.name.as_str(), Value::from(Reference::new(id)));
                }

                continue;
            }

            if !p.is_optional && !p_allows_null && names_missing_class(&registry, &type_) {
                let class = &controller.class;
                let mut message = format!(
                    "Cannot determine controller argument for \"{class}::{r_name}()\": the ${} argument is type-hinted with the non-existent class or interface: \"{type_}\".",
                    p.name
                );

                // see if the type-hint lives in the same namespace as the controller
                if same_namespace(&type_, class) {
                    message.push_str(" Did you forget to add a use statement?");
                }

                let errored_id = format!(
                    ".errored.{}",
                    ContainerBuilder::hash(&Value::from(message.as_str()))
                );
                container
                    .register(&errored_id, Some(&type_))?
                    .add_error(DefinitionError::Text(message));

                args.insert(
                    p.name.as_str(),
                    Value::from(Reference::with_behavior(
                        errored_id,
                        InvalidBehavior::RuntimeException,
                    )),
                );
                errored_ids += 1;
            } else {
                let (name, _) = parse_target_name(p, &function)?;
                let target_attribute = p
                    .attributes
                    .iter()
                    .find(|a| {
                        a.class
                            .trim_start_matches('\\')
                            .eq_ignore_ascii_case(TARGET)
                    })
                    .map(new_autowire_attribute)
                    .transpose()?;
                let target = strip_leading_backslashes(&target);
                let reference = if type_.is_empty() {
                    Reference::with_behavior(target, invalid_behavior)
                } else {
                    Reference::typed(
                        target,
                        type_.as_str(),
                        invalid_behavior,
                        Some(name),
                        target_attribute.map_or_else(PhpArray::new, |t| PhpArray::list([t])),
                    )
                };
                args.insert(p.name.as_str(), Value::from(reference));
            }
        }
        Ok((args, errored_ids))
    }
}

/// `$r->getMethods(\ReflectionMethod::IS_PUBLIC)`, keeping the actions:
/// by lowercased name, without `setContainer()`, constructors,
/// destructors and abstract methods.
fn actions(registry: &ClassRegistry, class: &ClassMetadata) -> Vec<(String, Action)> {
    let mut methods: Vec<(String, Action)> = Vec::new();
    for (declaring, method) in class_methods(registry, class) {
        if method.visibility != Visibility::Public || method.name == "setContainer" {
            continue;
        }
        let lower = method.name.to_lowercase();
        if lower == "__construct" || lower == "__destruct" || method.is_abstract {
            continue;
        }
        let action = Action { declaring, method };
        match methods.iter_mut().find(|(m, _)| *m == lower) {
            Some((_, slot)) => *slot = action,
            None => methods.push((lower, action)),
        }
    }
    methods
}

impl CompilerPassInterface for RegisterControllerArgumentLocatorsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("argument_resolver.service")
            && !container.has_definition("argument_resolver.not_tagged_controller")
        {
            return Ok(());
        }

        let mut controllers = PhpArray::new();
        let mut controller_classes: Vec<String> = Vec::new();
        let property_info_warmer = container
            .has_definition(PROPERTY_INFO_WARMER)
            .then(|| container.get_definition(PROPERTY_INFO_WARMER))
            .transpose()?;
        let mut property_info_classes: Vec<String> = Vec::new();

        // `$publicAliases[(string) $alias][] = $id`.
        let mut public_aliases: Vec<(String, Vec<String>)> = Vec::new();
        for (id, alias) in container.get_aliases().iter() {
            if alias.is_public() {
                let target = alias.to_string();
                match public_aliases.iter_mut().find(|(t, _)| *t == target) {
                    Some((_, ids)) => ids.push(id.to_owned()),
                    None => public_aliases.push((target, vec![id.to_owned()])),
                }
            }
        }

        let tagged = container.find_tagged_service_ids("controller.service_arguments", true)?;
        for (id, tags) in tagged.iter() {
            let mut def = container.get_definition(id)?;
            def.set_public(true);
            def.set_lazy(false);
            let mut class = def.class();
            let autowire = def.is_autowired();
            let mut bindings = def.bindings();

            // resolve service class, taking parent definitions into account
            while let Some(parent) = def.parent() {
                def = container.find_definition(&parent)?;
                if !class.as_deref().is_some_and(|c| Value::from(c).is_truthy()) {
                    class = def.class();
                }
                for (key, value) in def.bindings().iter() {
                    if !bindings.contains_key(key) {
                        bindings.insert(key.clone(), value.clone());
                    }
                }
            }
            let class = container
                .get_parameter_bag()
                .resolve_value(&class.map_or(Value::Null, Value::from), &[])?;
            let class = class
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned());

            let Some(r) = container.get_reflection_class(class.as_deref(), true)? else {
                return Err(Error::invalid_argument(format!(
                    "Class \"{}\" used for service \"{id}\" cannot be found.",
                    class.unwrap_or_default()
                )));
            };
            let class = class.unwrap_or_default();

            controller_classes.push(class.clone());

            // get regular public methods
            let registry = container.class_registry();
            let mut controller = Controller {
                id,
                class,
                autowire,
                bindings,
                methods: actions(&registry, &r),
                arguments: Vec::new(),
            };

            // validate and collect explicit per-actions and per-arguments service references
            Self::read_tags(&mut controller, tags)?;

            for (_, action) in &controller.methods {
                // create a per-method map of argument-names to service/type-references
                let (args, errored_ids) = Self::action_arguments(
                    container,
                    &controller,
                    action,
                    property_info_warmer
                        .is_some()
                        .then_some(&mut property_info_classes),
                )?;
                // register the maps as a per-method service-locators
                if !args.is_empty() {
                    let key = format!("{id}::{}", action.method.name);
                    let caller = (args.len() != errored_ids).then(|| format!("{key}()"));
                    let locator =
                        ServiceLocatorTagPass::register(container, &args, caller.as_deref())?;
                    controllers.insert(key.as_str(), Value::from(locator.clone()));

                    if let Some((_, aliases)) = public_aliases.iter().find(|(t, _)| t == id) {
                        for alias in aliases {
                            controllers.insert(
                                format!("{alias}::{}", action.method.name).as_str(),
                                Value::from(locator.clone()),
                            );
                        }
                    }
                }
            }
        }

        let controller_locator_ref =
            ServiceLocatorTagPass::register(container, &controllers, None)?;

        for resolver in [
            "argument_resolver.service",
            "argument_resolver.not_tagged_controller",
        ] {
            if container.has_definition(resolver) {
                container
                    .get_definition(resolver)?
                    .replace_argument(0, Value::from(controller_locator_ref.clone()))?;
            }
        }

        container.set_alias(
            "argument_resolver.controller_locator",
            controller_locator_ref.to_string().as_str(),
        )?;

        // `array_unique($controllerClasses)`: the first of each, keys kept.
        let mut unique = PhpArray::new();
        for (i, class) in controller_classes.iter().enumerate() {
            if !controller_classes[..i].contains(class) {
                unique.insert(
                    Key::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                    Value::from(class.as_str()),
                );
            }
        }
        if container.has_definition("controller_resolver") {
            container
                .get_definition("controller_resolver")?
                .add_method_call(
                    "allowControllers",
                    PhpArray::list([Value::Array(unique.clone())]),
                    false,
                )?;
        }

        if container.has_definition(SERIALIZE_WARMER) {
            container
                .get_definition(SERIALIZE_WARMER)?
                .replace_argument(0, Value::Array(PhpArray::list(unique.values().cloned())))?;
        }

        if let Some(warmer) = property_info_warmer.filter(|_| !property_info_classes.is_empty()) {
            let known = warmer.argument(1)?;
            let mut classes: Vec<String> = known
                .as_array()
                .into_iter()
                .flat_map(PhpArray::values)
                .map(string)
                .chain(property_info_classes)
                .collect();
            classes.sort_unstable();
            classes.dedup();
            warmer.replace_argument(
                1,
                Value::Array(PhpArray::list(classes.into_iter().map(Value::from))),
            )?;
        }
        Ok(())
    }
}

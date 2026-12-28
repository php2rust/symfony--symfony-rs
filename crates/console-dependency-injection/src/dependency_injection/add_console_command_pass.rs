//! Port of Symfony\Component\Console\DependencyInjection\AddConsoleCommandPass.php:
//! registers the services tagged `console.command` in the
//! `console.command_loader` service, as lazy commands where they have a
//! name.
//!
//! Classes, their methods and their `#[AsCommand]` attributes are read
//! from the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console DependencyInjection/AddConsoleCommandPass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, Suggestion};
use symfony_console::input::input_option::{
    DEPRECATED, HIDDEN, InputOption, VALUE_IS_ARRAY, VALUE_NEGATABLE, VALUE_NONE, VALUE_OPTIONAL,
    VALUE_REQUIRED,
};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, MethodMetadata, Visibility};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Reference, Result};

use crate::lazy_command::container_error;
use crate::{AS_COMMAND, COMMAND, as_command_from_attribute, offset};

const LAZY_COMMAND: &str = "Symfony\\Component\\Console\\Command\\LazyCommand";
const CONTAINER_COMMAND_LOADER: &str =
    "Symfony\\Component\\Console\\CommandLoader\\ContainerCommandLoader";

/// A `\ReflectionClass` or a `\ReflectionMethod` (with its declaring
/// class, `$reflection->class`).
enum Reflection {
    Class(Arc<ClassMetadata>),
    Method {
        declaring_class: String,
        method: MethodMetadata,
    },
}

/// A service's `console.command` tags by method, in order.
type Commands = Vec<(String, Vec<PhpArray>)>;

/// What `registerCommand()` fills in.
#[derive(Default)]
struct Registered {
    service_ids: Vec<String>,
    lazy_command_map: PhpArray,
    lazy_command_refs: PhpArray,
}

/// A class-level command without code, which groups the commands of the
/// class's methods.
struct Group {
    name: String,
    reflection: Arc<ClassMetadata>,
    id: String,
    class: String,
    tags: Vec<PhpArray>,
    definition: Definition,
}

/// `getOptionCall($option)`: the arguments of `addOption()`.
fn option_call(option: &InputOption) -> Result<PhpArray> {
    let flag = |set: bool, flag: i64| if set { flag } else { 0 };
    let kind = if !option.accept_value() {
        VALUE_NONE
    } else if option.is_value_required() {
        VALUE_REQUIRED
    } else {
        VALUE_OPTIONAL
    };
    let mode = kind
        | flag(option.is_array(), VALUE_IS_ARRAY)
        | flag(option.is_negatable(), VALUE_NEGATABLE)
        | flag(option.is_deprecated(), DEPRECATED)
        | flag(option.is_hidden(), HIDDEN);
    let default = if option.accept_value() || option.is_negatable() {
        option.get_default().clone()
    } else {
        Value::Null
    };

    Ok(PhpArray::list([
        Value::from(option.get_name()),
        option.get_shortcut().map_or(Value::Null, Value::from),
        Value::Int(mode),
        Value::from(option.get_description()),
        default,
        Value::Array(suggested_values(option)?),
    ]))
}

/// `getSuggestedValues($option)`: turns the suggested values of an option
/// into what the container can dump.
fn suggested_values(option: &InputOption) -> Result<PhpArray> {
    if !option.has_completion() {
        return Ok(PhpArray::new());
    }

    let mut suggestions = CompletionSuggestions::default();
    option
        .complete(
            &CompletionInput::from_tokens(Vec::new(), 0),
            &mut suggestions,
        )
        .map_err(|e| container_error(&e))?;

    Ok(PhpArray::list(
        suggestions
            .get_value_suggestions()
            .iter()
            .map(|suggestion| {
                let value = Value::from(suggestion.get_value());
                if suggestion.get_description().is_empty() {
                    return value;
                }
                let description = Value::from(suggestion.get_description());
                Definition::new(
                    Some(Suggestion::CLASS),
                    PhpArray::list([value, description]),
                )
                .to_value()
            }),
    ))
}

/// `AddConsoleCommandPass`.
#[derive(Debug, Clone, Default)]
pub struct AddConsoleCommandPass;

impl AddConsoleCommandPass {
    /// `AddConsoleCommandPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\DependencyInjection\\AddConsoleCommandPass";

    /// `new AddConsoleCommandPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `$r->isSubclassOf(Command::class)`.
fn is_command_subclass(container: &ContainerBuilder, class: &ClassMetadata) -> bool {
    !class.name.eq_ignore_ascii_case(COMMAND)
        && container.class_registry().is_a(&class.name, COMMAND)
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `getCommandAttribute($reflection)`.
fn get_command_attribute(
    container: &ContainerBuilder,
    reflection: &Reflection,
) -> Result<Option<AsCommand>> {
    let first =
        |attributes: &[symfony_dependency_injection::class_metadata::AttributeMetadata]| {
            attributes
                .iter()
                .find(|a| {
                    a.class
                        .trim_start_matches('\\')
                        .eq_ignore_ascii_case(AS_COMMAND)
                })
                .cloned()
        };
    match reflection {
        Reflection::Class(class) => first(&class.attributes)
            .map(|a| as_command_from_attribute(&a))
            .transpose(),
        Reflection::Method {
            declaring_class,
            method,
            ..
        } => {
            let attribute = first(&method.attributes)
                .map(|a| as_command_from_attribute(&a))
                .transpose()?;
            if method.name != "__invoke" {
                return Ok(attribute);
            }
            let class_attribute = container
                .class_registry()
                .class(declaring_class)
                .and_then(|c| first(&c.attributes));
            if attribute.is_some() && class_attribute.is_some() {
                return Err(Error::invalid_argument(format!(
                    "The \"{declaring_class}\" class and its \"__invoke()\" method cannot both have the \"{AS_COMMAND}\" attribute."
                )));
            }
            match attribute {
                Some(attribute) => Ok(Some(attribute)),
                None => class_attribute
                    .map(|a| as_command_from_attribute(&a))
                    .transpose(),
            }
        }
    }
}

/// `str_replace('%', '%%', $value)`.
fn escape(value: &str) -> String {
    value.replace('%', "%%")
}

impl AddConsoleCommandPass {
    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn register_command(
        container: &mut ContainerBuilder,
        class_reflection: &Arc<ClassMetadata>,
        id: &str,
        class: &str,
        mut tags: Vec<PhpArray>,
        definition: &Definition,
        registered: &mut Registered,
        prefix: Option<&str>,
        group: bool,
    ) -> Result<()> {
        let mut id = id.to_string();
        let mut class = class.to_string();
        let mut definition = definition.clone();
        let mut reflection = Reflection::Class(class_reflection.clone());
        let first_tag = tags.first().cloned().unwrap_or_default();

        if group {
            id.push_str(".command");
            class = COMMAND.to_string();
            definition = container.register(&id, Some(&class))?;
        } else if !is_command_subclass(container, class_reflection) {
            let method =
                offset(&first_tag, "method").map_or_else(|| "__invoke".to_string(), |m| text(&m));

            let Some((declaring_class, found)) = container
                .class_registry()
                .find_method(class_reflection, &method)
            else {
                return Err(Error::invalid_argument(format!(
                    "The service \"{id}\" tagged \"console.command\" must either be a subclass of \"{COMMAND}\", have an \"{method}()\" method{}.",
                    if method == "__invoke" {
                        ", or declare method-level commands"
                    } else {
                        ""
                    }
                )));
            };

            if found.visibility != Visibility::Public || found.is_static {
                return Err(Error::invalid_argument(format!(
                    "The method \"{class}::{method}()\" must be public and non-static to be used as a console command."
                )));
            }
            reflection = Reflection::Method {
                declaring_class,
                method: found,
            };

            let callable_ref = if method == "__invoke" {
                let reference = Value::from(Reference::new(id.as_str()));
                id.push_str(".command");
                reference
            } else {
                let reference = Value::Array(PhpArray::list([
                    Value::from(Reference::new(id.as_str())),
                    Value::from(method.as_str()),
                ]));
                id = format!("{id}.{method}.command");
                reference
            };
            class = COMMAND.to_string();

            let closure_definition = Definition::new(Some("Closure"), PhpArray::new());
            closure_definition
                .set_factory(Value::Array(PhpArray::list([
                    Value::from("Closure"),
                    Value::from("fromCallable"),
                ])))
                .set_arguments(PhpArray::list([callable_ref]));

            definition = container.register(&id, Some(&class))?;
            definition.add_method_call(
                "setCode",
                PhpArray::list([closure_definition.to_value()]),
                false,
            )?;
        } else if offset(&first_tag, "method").is_some() {
            return Err(Error::invalid_argument(format!(
                "The service \"{id}\" tagged \"console.command\" cannot define a method command when it is a subclass of \"{COMMAND}\"."
            )));
        }

        definition.add_tag("container.no_preload", PhpArray::new());

        let attribute = get_command_attribute(container, &reflection)?;
        let mut aliases = offset(&first_tag, "command").map_or_else(
            || attribute.as_ref().map_or_default(|a| a.name.clone()),
            |c| text(&c),
        );

        if let Some(prefix) = prefix
            && !aliases.is_empty()
        {
            let mut names: Vec<String> = aliases.split('|').map(str::to_string).collect();
            let mut prefix = prefix.to_string();
            if let Some(stripped) = prefix.strip_prefix('|') {
                // the method commands of a hidden class-level command are hidden too
                prefix = stripped.to_string();
                if !names[0].is_empty() {
                    names.insert(0, String::new());
                }
            }
            let (reflection_class, reflection_name) = match &reflection {
                Reflection::Method {
                    declaring_class,
                    method,
                    ..
                } => (declaring_class.clone(), method.name.clone()),
                Reflection::Class(c) => (c.name.clone(), c.name.clone()),
            };
            let mut prefixed = Vec::with_capacity(names.len());
            for name in names {
                if name.is_empty() {
                    prefixed.push(name);
                    continue;
                }
                if name.starts_with(&format!("{prefix}:")) {
                    return Err(Error::invalid_argument(format!(
                        "The name \"{name}\" of the command \"{reflection_class}::{reflection_name}()\" repeats the class-level name \"{prefix}\": method-level names are relative to it, use \"{}\" instead.",
                        &name[prefix.len() + 1..]
                    )));
                }
                prefixed.push(format!("{prefix}:{name}"));
            }
            aliases = prefixed.join("|");
        }

        let mut aliases: Vec<Value> = escape(&aliases).split('|').map(Value::from).collect();
        let mut command_name = (!aliases.is_empty()).then(|| aliases.remove(0));

        let is_hidden = command_name.as_ref().is_some_and(|n| text(n).is_empty());
        if is_hidden {
            command_name = (!aliases.is_empty()).then(|| aliases.remove(0));
        }

        let Some(command_name) = command_name else {
            if definition.is_private() || definition.has_tag("container.private") {
                let command_id = format!("console.command.public_alias.{id}");
                container
                    .set_alias(&command_id, id.as_str())?
                    .set_public(true);
                id = command_id;
            }
            registered.service_ids.push(id);
            return Ok(());
        };

        let mut description = offset(&first_tag, "description");
        let mut help = offset(&first_tag, "help");
        let mut usages = offset(&first_tag, "usages");

        if !tags.is_empty() {
            tags.remove(0);
        }
        let key = |v: &Value| Key::from_value(v).unwrap_or_else(|| Key::from(""));
        registered
            .lazy_command_map
            .insert(key(&command_name), Value::from(id.as_str()));
        registered.lazy_command_refs.insert(
            Key::from(id.as_str()),
            Value::from(Reference::typed(
                id.as_str(),
                class.as_str(),
                InvalidBehavior::Exception,
                None,
                PhpArray::new(),
            )),
        );

        for alias in &aliases {
            registered
                .lazy_command_map
                .insert(key(alias), Value::from(id.as_str()));
        }

        for tag in &tags {
            if let Some(command) = offset(tag, "command") {
                registered
                    .lazy_command_map
                    .insert(key(&command), Value::from(id.as_str()));
                aliases.push(command);
            }

            description = description.or_else(|| offset(tag, "description"));
            help = help.or_else(|| offset(tag, "help"));
            usages = usages.or_else(|| offset(tag, "usages"));
        }

        definition.add_method_call("setName", PhpArray::list([command_name.clone()]), false)?;

        if group {
            for option in attribute.iter().flat_map(|a| &a.options) {
                definition.add_method_call("addOption", option_call(option)?, false)?;
            }
        }

        if !aliases.is_empty() {
            definition.add_method_call(
                "setAliases",
                PhpArray::list([Value::Array(PhpArray::list(aliases.iter().cloned()))]),
                false,
            )?;
        }

        if is_hidden {
            definition.add_method_call("setHidden", PhpArray::list([Value::Bool(true)]), false)?;
        }

        let help = help.or_else(|| {
            attribute
                .as_ref()
                .and_then(|a| a.help.as_deref())
                .map(Value::from)
        });
        if let Some(help) = help.filter(Value::is_truthy) {
            definition.add_method_call(
                "setHelp",
                PhpArray::list([Value::from(escape(&text(&help)))]),
                false,
            )?;
        }

        if matches!(reflection, Reflection::Method { .. }) {
            usages = usages.or_else(|| {
                attribute.as_ref().map(|a| {
                    Value::Array(PhpArray::list(
                        a.usages.iter().map(|u| Value::from(u.as_str())),
                    ))
                })
            });
        }

        if let Some(usages) = usages.filter(Value::is_truthy) {
            if let Value::Array(usages) = usages {
                for usage in usages.values() {
                    definition.add_method_call(
                        "addUsage",
                        PhpArray::list([usage.clone()]),
                        false,
                    )?;
                }
            } else {
                return Err(Error::new(
                    symfony_dependency_injection::ErrorKind::Other("Warning".to_string()),
                    "foreach() argument must be of type array|object",
                ));
            }
        }

        let description = description.or_else(|| {
            attribute
                .as_ref()
                .and_then(|a| a.description.as_deref())
                .map(Value::from)
        });
        if let Some(description) = description.filter(Value::is_truthy) {
            let escaped_description = escape(&text(&description));
            definition.add_method_call(
                "setDescription",
                PhpArray::list([Value::from(escaped_description.as_str())]),
                false,
            )?;

            let lazy_ref = registered
                .lazy_command_refs
                .get(&Key::from(id.as_str()))
                .cloned()
                .unwrap_or(Value::Null);
            let lazy_id = format!(".{id}.lazy");
            container
                .register(&lazy_id, Some(LAZY_COMMAND))?
                .set_arguments(PhpArray::list([
                    command_name,
                    Value::Array(PhpArray::list(aliases)),
                    Value::from(escaped_description.as_str()),
                    Value::Bool(is_hidden),
                    ServiceClosureArgument::new(lazy_ref).to_value(),
                ]));

            registered
                .lazy_command_refs
                .insert(Key::from(id.as_str()), Value::from(Reference::new(lazy_id)));
        }
        Ok(())
    }
}

impl CompilerPassInterface for AddConsoleCommandPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        // $commandServices[$id][$tag['method'] ?? '__invoke'][] = $tag
        let mut command_services: Vec<(String, Commands)> = Vec::new();
        for (id, tags) in container
            .find_tagged_service_ids("console.command", true)?
            .iter()
        {
            let mut commands: Vec<(String, Vec<PhpArray>)> = Vec::new();
            for tag in tags.values() {
                let tag = tag.as_array().cloned().unwrap_or_default();
                let method =
                    offset(&tag, "method").map_or_else(|| "__invoke".to_string(), |m| text(&m));
                match commands.iter_mut().find(|(m, _)| *m == method) {
                    Some((_, list)) => list.push(tag),
                    None => commands.push((method, vec![tag])),
                }
            }
            command_services.push((id.to_string(), commands));
        }

        let mut registered = Registered::default();
        let mut groups: Vec<Group> = Vec::new();
        for (id, commands) in command_services {
            let definition = container.get_definition(&id)?;
            let class = container
                .get_parameter_bag()
                .resolve_value(&definition.class().map_or(Value::Null, Value::from), &[])?;
            let class = text(&class);

            let Some(r) = container.get_reflection_class(Some(&class), false)? else {
                return Err(Error::invalid_argument(format!(
                    "Class \"{class}\" used for service \"{id}\" cannot be found."
                )));
            };

            // the class-level name prefixes the names declared on methods
            let invoke_command = commands
                .iter()
                .find(|(m, _)| m == "__invoke")
                .and_then(|(_, tags)| tags.first())
                .and_then(|tag| offset(tag, "command"))
                .map(|c| text(&c));
            let prefix = match invoke_command {
                Some(prefix) => Some(prefix),
                None => {
                    get_command_attribute(container, &Reflection::Class(r.clone()))?.map(|a| a.name)
                }
            };
            let prefix = prefix.and_then(|prefix| {
                let hidden = if prefix.starts_with('|') { "|" } else { "" };
                let first = prefix
                    .trim_start_matches('|')
                    .split('|')
                    .next()
                    .unwrap_or_default()
                    .to_string();
                (!first.is_empty()).then(|| format!("{hidden}{first}"))
            });

            let has_invoke = container
                .class_registry()
                .find_method(&r, "__invoke")
                .is_some();
            let count = commands.len();
            for (method, tags) in commands {
                // a class-level attribute without __invoke() registers the command grouping the method-level ones
                if method == "__invoke"
                    && count > 1
                    && !has_invoke
                    && !is_command_subclass(container, &r)
                {
                    groups.push(Group {
                        name: prefix
                            .as_deref()
                            .unwrap_or_default()
                            .trim_start_matches('|')
                            .to_owned(),
                        reflection: Arc::clone(&r),
                        id: id.clone(),
                        class: class.clone(),
                        tags,
                        definition: definition.clone(),
                    });

                    continue;
                }

                let method_prefix = if method == "__invoke" {
                    None
                } else {
                    prefix.as_deref()
                };
                Self::register_command(
                    container,
                    &r,
                    &id,
                    &class,
                    tags,
                    &definition,
                    &mut registered,
                    method_prefix,
                    false,
                )?;
            }
        }

        // groups are registered last, so that a command registered under the same name keeps it
        for group in groups {
            let name = Key::from_value(&Value::from(group.name.as_str()));
            if name.is_some_and(|name| registered.lazy_command_map.contains_key(&name)) {
                continue;
            }

            Self::register_command(
                container,
                &group.reflection,
                &group.id,
                &group.class,
                group.tags,
                &group.definition,
                &mut registered,
                None,
                true,
            )?;
        }

        let loader =
            container.register("console.command_loader", Some(CONTAINER_COMMAND_LOADER))?;
        loader
            .set_public(true)
            .add_tag("container.no_preload", PhpArray::new());
        let locator =
            ServiceLocatorTagPass::register(container, &registered.lazy_command_refs, None)?;
        loader.set_arguments(PhpArray::list([
            Value::from(locator),
            Value::Array(registered.lazy_command_map),
        ]));

        container.set_parameter(
            "console.command.ids",
            Value::Array(PhpArray::list(
                registered.service_ids.into_iter().map(Value::from),
            )),
        )?;
        Ok(())
    }
}

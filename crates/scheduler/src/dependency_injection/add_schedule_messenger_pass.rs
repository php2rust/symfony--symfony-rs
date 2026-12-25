//! Port of DependencyInjection/AddScheduleMessengerPass.php: the
//! `scheduler.task` tags become recurring messages of schedule providers,
//! and each schedule gets a `scheduler_<name>` messenger transport.
//!
//! Upstream: symfony/scheduler DependencyInjection/AddScheduleMessengerPass.php

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use symfony_console::input::input::Input;
use symfony_console_dependency_injection::as_command_from_attribute;
use symfony_dependency_injection::class_metadata::AttributeMetadata;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, ErrorKind, InvalidBehavior, Reference, Result,
};

use crate::messenger::SERVICE_CALL_MESSAGE;
use crate::{RecurringMessage, Schedule};

const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const RUN_COMMAND_MESSAGE: &str = "Symfony\\Component\\Console\\Messenger\\RunCommandMessage";
const REDISPATCH_MESSAGE: &str = "Symfony\\Component\\Messenger\\Message\\RedispatchMessage";
const TRANSPORT_INTERFACE: &str = "Symfony\\Component\\Messenger\\Transport\\TransportInterface";

/// `AddScheduleMessengerPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddScheduleMessengerPass;

impl AddScheduleMessengerPass {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Scheduler\\DependencyInjection\\AddScheduleMessengerPass";

    /// `new AddScheduleMessengerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$array[$key]` when set and not null.
fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array
        .get(&Key::from(key))
        .filter(|value| !matches!(value, Value::Null))
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |text| text.to_string_lossy().into_owned())
}

/// The tag attributes at `$tags[$index]`.
fn tag_at(tags: &PhpArray, index: i64) -> PhpArray {
    tags.get(&Key::Int(index))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `(array) $value`.
fn to_array(value: Option<&Value>) -> PhpArray {
    match value {
        None => PhpArray::new(),
        Some(Value::Array(array)) => array.clone(),
        Some(other) => php_array![other.clone()],
    }
}

fn missing_attribute(attribute: &str, service_id: &str) -> Error {
    Error::invalid_argument(format!(
        "Tag \"scheduler.task\" is missing attribute \"{attribute}\" on service \"{service_id}\"."
    ))
}

/// `$tag['method'] ?? '__invoke'`.
fn tag_method(tag: &PhpArray) -> String {
    get(tag, "method").map_or_else(|| "__invoke".to_owned(), string)
}

/// `$tag['command'] ?? $attribute?->name ?? ''`, with the first
/// `#[AsCommand]` of `attributes`.
fn tag_command(tag: Option<&PhpArray>, attributes: &[AttributeMetadata]) -> Result<String> {
    if let Some(command) = tag.and_then(|tag| get(tag, "command")) {
        return Ok(string(command));
    }
    attributes
        .iter()
        .find(|a| a.class == AS_COMMAND)
        .map_or_else(
            || Ok(String::new()),
            |attribute| Ok(as_command_from_attribute(attribute)?.name),
        )
}

/// The console command name for a task whose service is a command.
fn command_name(
    container: &mut ContainerBuilder,
    service_id: &str,
    definition: &Definition,
    command_tag: &PhpArray,
) -> Result<String> {
    let class_name = definition.class();
    let class = container.get_reflection_class(class_name.as_deref(), true)?;
    let class_attributes = class.as_ref().map_or(&[][..], |class| &class.attributes);

    // method-level names are relative to the class-level one, as in AddConsoleCommandPass
    let method = tag_method(command_tag);
    let (prefix, names) = if method == "__invoke" {
        (
            String::new(),
            tag_command(Some(command_tag), class_attributes)?,
        )
    } else {
        let command_tags = definition.tag("console.command");
        let class_tag = command_tags
            .values()
            .filter_map(Value::as_array)
            .find(|tag| tag_method(tag) == "__invoke");
        let prefix = tag_command(class_tag, class_attributes)?;
        let prefix = prefix.trim_start_matches('|').split('|').next();
        let method = class
            .as_ref()
            .and_then(|class| container.class_registry().find_method(class, &method));
        (
            prefix.unwrap_or_default().to_owned(),
            tag_command(
                Some(command_tag),
                method
                    .as_ref()
                    .map_or(&[][..], |(_, method)| &method.attributes),
            )?,
        )
    };

    let mut aliases = names.split('|');
    let mut name = aliases.next().unwrap_or_default();
    if name.is_empty() {
        name = aliases.next().unwrap_or_default();
    }
    // a name set in configure() or in the constructor is only known once the command is instantiated
    if name.is_empty() {
        return Err(Error::invalid_argument(format!(
            "Tag \"scheduler.task\" on service \"{service_id}\" cannot resolve the name of the command to run: add a \"command\" attribute to its \"console.command\" tag, or an #[AsCommand] attribute to \"{}\".",
            class_name.unwrap_or_default()
        )));
    }
    Ok(if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}:{name}")
    })
}

/// The message definition of one `scheduler.task` tag.
fn task_message(
    container: &mut ContainerBuilder,
    service_id: &str,
    definition: &Definition,
    attributes: &PhpArray,
) -> Result<Definition> {
    let command_tags = definition.tag("console.command");
    let method = get(attributes, "method").map_or_else(|| "__invoke".to_owned(), string);
    let mut command_tag = command_tags
        .values()
        .filter_map(Value::as_array)
        .find(|tag| tag_method(tag) == method)
        .cloned();

    // with no method-level #[AsCommand], the class-level command applies to all tasks
    if command_tag.is_none()
        && !command_tags
            .values()
            .filter_map(Value::as_array)
            .any(|tag| get(tag, "method").is_some())
    {
        command_tag = command_tags
            .get(&Key::Int(0))
            .and_then(Value::as_array)
            .cloned();
    }

    let message = if let Some(command_tag) = command_tag {
        let command_name = command_name(container, service_id, definition, &command_tag)?;
        let input = match get(attributes, "arguments") {
            Some(Value::Array(arguments)) => {
                let mut parameters = php_array!["command" => command_name.as_str()];
                for (key, value) in arguments.iter() {
                    match key {
                        Key::Str(_) => parameters.insert(key.clone(), value.clone()),
                        Key::Int(_) => {
                            parameters.push(value.clone()).ok();
                        }
                    }
                }
                Input::array(parameters, None)
                    .map_err(|e| {
                        Error::new(ErrorKind::Other("Exception".to_owned()), e.to_string())
                    })?
                    .to_php_string()
            }
            Some(arguments) => {
                let arguments = string(arguments);
                if arguments.is_empty() {
                    command_name
                } else {
                    format!("{command_name} {arguments}")
                }
            }
            None => command_name,
        };
        Definition::new(Some(RUN_COMMAND_MESSAGE), php_array![input.as_str()])
    } else {
        Definition::new(
            Some(SERVICE_CALL_MESSAGE),
            php_array![
                service_id,
                method.as_str(),
                Value::Array(to_array(get(attributes, "arguments")))
            ],
        )
    };

    Ok(
        match get(attributes, "transports").filter(|t| t.is_truthy()) {
            Some(transports) => Definition::new(
                Some(REDISPATCH_MESSAGE),
                php_array![message.to_value(), transports.clone()],
            ),
            None => message,
        },
    )
}

/// The `RecurringMessage` definition of one `scheduler.task` tag.
fn task_definition(
    container: &mut ContainerBuilder,
    service_id: &str,
    attributes: &PhpArray,
) -> Result<Definition> {
    let definition = container.get_definition(service_id)?;
    let message = task_message(container, service_id, &definition, attributes)?;

    let trigger = get(attributes, "trigger")
        .map(string)
        .ok_or_else(|| missing_attribute("trigger", service_id))?;
    let mut arguments = php_array!["$message" => message.to_value()];
    let optional = |name: &str| get(attributes, name).cloned();
    let trigger_arguments = match trigger.as_str() {
        "every" => vec![
            (
                "$frequency",
                Some(
                    optional("frequency")
                        .ok_or_else(|| missing_attribute("frequency", service_id))?,
                ),
            ),
            ("$from", optional("from")),
            ("$until", optional("until")),
        ],
        "cron" => vec![
            (
                "$expression",
                Some(
                    optional("expression")
                        .ok_or_else(|| missing_attribute("expression", service_id))?,
                ),
            ),
            ("$timezone", optional("timezone")),
        ],
        other => {
            return Err(Error::new(
                ErrorKind::Other("UnhandledMatchError".to_owned()),
                format!(
                    "Unhandled match case '{}'",
                    other.replace('\\', "\\\\").replace('\'', "\\'")
                ),
            ));
        }
    };
    for (name, value) in trigger_arguments {
        if let Some(value) = value {
            arguments.insert(name, value);
        }
    }

    let task = Definition::with_class(RecurringMessage::CLASS);
    task.set_factory(php_array![RecurringMessage::CLASS, trigger.as_str()]);
    task.set_arguments(arguments);

    if let Some(jitter) = get(attributes, "jitter").filter(|j| j.is_truthy()) {
        task.add_method_call("withJitter", php_array![jitter.clone()], true)?;
    }
    Ok(task)
}

/// Inserts `value` under `key`, keeping the first position of the key.
fn entry<'a, V>(list: &'a mut Vec<(String, V)>, key: &str, value: impl FnOnce() -> V) -> &'a mut V {
    let index = if let Some(index) = list.iter().position(|(k, _)| k == key) {
        index
    } else {
        list.push((key.to_owned(), value()));
        list.len() - 1
    };
    &mut list[index].1
}

impl CompilerPassInterface for AddScheduleMessengerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("event_dispatcher") {
            container.remove_definition("scheduler.event_listener");
        }

        let mut receivers: Vec<String> = Vec::new();
        for (service_id, tags) in container
            .find_tagged_service_ids("messenger.receiver", false)?
            .iter()
        {
            receivers.push(service_id.to_owned());
            if let Some(alias) = get(&tag_at(tags, 0), "alias") {
                receivers.push(string(alias));
            }
        }

        let mut schedule_provider_ids: Vec<(String, String)> = Vec::new();
        for (service_id, tags) in container
            .find_tagged_service_ids("scheduler.schedule_provider", false)?
            .iter()
        {
            let name = get(&tag_at(tags, 0), "name").map_or_else(String::new, string);

            if let Some((_, registered)) = schedule_provider_ids.iter().find(|(n, _)| *n == name) {
                return Err(Error::invalid_argument(format!(
                    "Schedule provider service \"{service_id}\" can not replace already registered service \"{registered}\" for schedule \"{name}\". Make sure to register only one provider per schedule name."
                ))
                .with_code(1));
            }

            schedule_provider_ids.push((name, service_id.to_owned()));
        }

        let mut tasks_per_schedule: Vec<(String, Vec<Definition>)> = Vec::new();
        let tasks: Vec<(String, PhpArray)> = container
            .find_tagged_service_ids("scheduler.task", false)?
            .iter()
            .map(|(id, tags)| (id.to_owned(), tags.clone()))
            .collect();
        for (service_id, tags) in tasks {
            for tag_attributes in tags.values().filter_map(Value::as_array) {
                let schedule_name =
                    get(tag_attributes, "schedule").map_or_else(|| "default".to_owned(), string);
                let task = task_definition(container, &service_id, tag_attributes)?;
                entry(&mut tasks_per_schedule, &schedule_name, Vec::new).push(task);
            }
        }

        for (schedule_name, tasks) in tasks_per_schedule {
            let id = format!("scheduler.provider.{schedule_name}");
            let schedule = Definition::with_class(Schedule::CLASS);
            let mut arguments = PhpArray::new();
            for task in &tasks {
                arguments.push(task.to_value()).ok();
            }
            schedule.add_method_call("add", arguments, false)?;

            if let Some((_, provider_id)) = schedule_provider_ids
                .iter()
                .find(|(n, _)| *n == schedule_name)
            {
                schedule.set_factory(php_array![Reference::new(".inner"), "getSchedule"]);
                schedule.set_decorated_service(
                    Some(provider_id),
                    None,
                    0,
                    InvalidBehavior::Exception,
                )?;
            } else {
                schedule.add_tag(
                    "scheduler.schedule_provider",
                    php_array!["name" => schedule_name.as_str()],
                );
                schedule_provider_ids.push((schedule_name, id.clone()));
            }

            container.set_definition(&id, schedule)?;
        }

        for (name, _) in &schedule_provider_ids {
            let transport_name = format!("scheduler_{name}");

            // allows to override the default transport registration
            // in case one needs to configure it further (like choosing a different serializer)
            if receivers.contains(&transport_name) {
                continue;
            }

            let transport_definition = Definition::with_class(TRANSPORT_INTERFACE);
            transport_definition
                .set_factory(php_array![
                    Reference::new("messenger.transport_factory"),
                    "createTransport"
                ])
                .set_arguments(php_array![
                    format!("schedule://{name}"),
                    php_array!["transport_name" => transport_name.as_str()],
                    Reference::new("messenger.default_serializer")
                ])
                .add_tag(
                    "messenger.receiver",
                    php_array!["alias" => transport_name.as_str()],
                );
            container.set_definition(
                &format!("messenger.transport.{transport_name}"),
                transport_definition,
            )?;
        }
        Ok(())
    }
}

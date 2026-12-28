//! The parts of `MessengerPass` that order the handlers of a message and
//! the middleware of a bus with their "before" and "after" constraints.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::BeforeAfterSorter;
use symfony_dependency_injection::compiler::before_after_sorter::{
    Constraint, Names, constraint_of, follow_aliases, trigger_alias_deprecation,
};
use symfony_dependency_injection::exception::Error;
use symfony_dependency_injection::id_map::IdMap;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::{Handler, get, get_service_class, option_string, runtime, string};

/// The keys that a name designates.
type Aliases = IdMap<Vec<String>>;

/// The middleware tagged for a bus: their constraints by service id.
pub(super) type TaggedMiddleware = IdMap<Constraint>;

/// `new RuntimeException($prefix.lcfirst($e->getMessage()), 0, $e)`.
fn cannot_order(prefix: &str, error: Error) -> Error {
    let message = error.message();
    let mut chars = message.chars();
    let first = chars
        .next()
        .map_or_else(String::new, |c| c.to_ascii_lowercase().to_string());
    runtime(format!("{prefix}{first}{}", chars.as_str())).with_previous(error)
}

fn push(aliases: &mut Aliases, name: &str, key: &str) {
    aliases
        .get_or_insert_with(name, Vec::new)
        .push(key.to_owned());
}

/// `sortHandlersByConstraints(...)`: reorders the handlers of a message on
/// a bus so that their "before"/"after" constraints are met.
///
/// A declared priority is never crossed; a handler without one goes where
/// its constraints put it. `original` gives the service id of a
/// definition.
pub(super) fn sort_handlers_by_constraints(
    container: &ContainerBuilder,
    bus: &str,
    message: &str,
    handlers: Vec<Handler>,
    original: impl Fn(&str) -> String,
) -> Result<Vec<Handler>> {
    if handlers.iter().all(|handler| handler.constraint.is_empty()) {
        return Ok(handlers);
    }

    let mut by_key: IdMap<Handler> = IdMap::new();
    let mut priorities: IdMap<Option<i64>> = IdMap::new();
    let mut constraints: IdMap<Constraint> = IdMap::new();
    let mut keys_by_id = Aliases::new();
    let mut aliases = Aliases::new();
    let mut service_ids: IdMap<String> = IdMap::new();

    for handler in handlers {
        let service_id = original(&handler.definition_id);
        let method =
            option_string(&handler.options, "method").unwrap_or_else(|| "__invoke".to_owned());

        // keys show up in error messages: the service id, then "id::method", then a counter for a repeated method
        let mut key = service_id.clone();
        let mut n = 0;
        while by_key.contains_key(&key) {
            key = format!("{service_id}::{method}");
            if n > 0 {
                key = format!("{key}#{n}");
            }
            n += 1;
        }

        priorities.insert(key.as_str(), handler.priority);
        push(&mut keys_by_id, &service_id, &key);
        push(&mut keys_by_id, &format!("{service_id}::{method}"), &key);

        if !handler.constraint.is_empty() {
            constraints.insert(key.as_str(), handler.constraint.clone());
            service_ids.insert(key.as_str(), service_id.clone());
        }

        let class = get_service_class(container, &service_id)?.unwrap_or_default();
        let class = string(
            &container
                .get_parameter_bag()
                .resolve_value(&Value::from(class), &[])?,
        );
        push(&mut aliases, &class, &key);
        push(&mut aliases, &format!("{class}::{method}"), &key);
        by_key.insert(key, handler);
    }

    // a container alias designates the handlers of the service it points to
    let mut pointed = resolve_aliased_targets(container, &constraints, &keys_by_id, &service_ids)?;
    // a service id always designates its own handlers, whatever class it shares a name with
    pointed.union(&keys_by_id);
    pointed.union(&aliases);

    check_target_methods(&constraints, &pointed, bus, message)?;

    let sorted = BeforeAfterSorter::sort_with_priorities(
        &priorities,
        &constraints,
        &pointed,
        Names::default(),
    )
    .map_err(|e| {
        cannot_order(
            &format!("Cannot order the handlers of \"{message}\" on bus \"{bus}\": "),
            e,
        )
    })?;

    Ok(sorted
        .into_iter()
        .filter_map(|(key, _)| by_key.remove(&key))
        .collect())
}

/// `checkTargetMethods(...)`: rejects a `service::method` target naming a
/// method the service does not handle the message with.
///
/// A target whose service part is absent stays ignored: the package
/// declaring it may not be installed. One that is present has to name one
/// of its handlers, otherwise the constraint would silently do nothing.
fn check_target_methods(
    constraints: &IdMap<Constraint>,
    aliases: &Aliases,
    bus: &str,
    message: &str,
) -> Result<()> {
    for (key, constraint) in constraints.iter() {
        for (direction, target) in targets(constraint) {
            if aliases.contains_key(target) {
                continue;
            }
            if let Some((service, method)) = target.rsplit_once("::")
                && aliases.contains_key(service)
            {
                return Err(runtime(format!(
                    "Invalid \"{direction}\" constraint on handler \"{key}\": \"{service}\" does not handle \"{message}\" on bus \"{bus}\" with method \"{method}\"."
                )));
            }
        }
    }
    Ok(())
}

/// The targets of a constraint, with their direction.
fn targets(constraint: &Constraint) -> impl Iterator<Item = (&'static str, &str)> {
    let before = constraint.before.iter().map(|target| ("before", target));
    let after = constraint.after.iter().map(|target| ("after", target));
    before
        .chain(after)
        .map(|(direction, target)| (direction, target.as_str()))
}

/// `resolveAliasedTargets(...)`: makes each target that is a container
/// alias designate what the service it points to designates.
fn resolve_aliased_targets(
    container: &ContainerBuilder,
    constraints: &IdMap<Constraint>,
    keys_by_id: &Aliases,
    service_ids: &IdMap<String>,
) -> Result<Aliases> {
    let mut aliases = Aliases::new();

    for (key, constraint) in constraints.iter() {
        for (direction, target) in targets(constraint) {
            let (service, method) = match target.rfind("::") {
                Some(i) => target.split_at(i),
                None => (target, ""),
            };

            if !container.has_alias(service) {
                continue;
            }

            let service_id = service_ids.get(key).map_or(key, String::as_str);
            trigger_alias_deprecation(container, service, direction, service_id)?;

            let id = follow_aliases(container, service)?;
            let Some(keys) = keys_by_id.get(&id) else {
                continue;
            };
            aliases.insert(service, keys.clone());

            if !method.is_empty()
                && let Some(keys) = keys_by_id.get(&format!("{id}{method}"))
            {
                aliases.insert(target, keys.clone());
            }
        }
    }

    Ok(aliases)
}

/// `findTaggedMiddleware($container, $busIds)`: the constraints of the
/// tagged middleware, by bus (`*` for all buses) and service id.
pub(super) fn find_tagged_middleware(
    container: &mut ContainerBuilder,
    bus_ids: &[String],
) -> Result<IdMap<TaggedMiddleware>> {
    let known_bus_ids: Vec<&str> = bus_ids
        .iter()
        .filter(|bus_id| container.has_parameter(&format!("{bus_id}.middleware")))
        .map(String::as_str)
        .collect();
    let mut middleware_by_bus: IdMap<TaggedMiddleware> = IdMap::new();

    let tagged = container.find_tagged_service_ids("messenger.middleware", true)?;
    for (service_id, tags) in tagged.iter() {
        for tag in tags.values() {
            let tag = tag.as_array().cloned().unwrap_or_default();
            let Some(bus_id) = option_string(&tag, "bus") else {
                return Err(runtime(format!(
                    "Invalid middleware service \"{service_id}\": the \"messenger.middleware\" tag requires a \"bus\" attribute."
                )));
            };

            if bus_id != "*" && !known_bus_ids.contains(&bus_id.as_str()) {
                return Err(runtime(format!(
                    "Invalid middleware service \"{service_id}\": bus \"{bus_id}\" specified on the tag \"messenger.middleware\" does not exist (known ones are: \"{}\").",
                    known_bus_ids.join("\", \"")
                )));
            }

            let of_bus = middleware_by_bus.get_or_insert_with(&bus_id, IdMap::new);
            if of_bus.contains_key(service_id) {
                return Err(runtime(format!(
                    "Invalid middleware service \"{service_id}\": it is tagged \"messenger.middleware\" more than once for bus \"{bus_id}\"."
                )));
            }
            of_bus.insert(service_id, constraint_of(&tag, Names::default()));
        }
    }

    Ok(middleware_by_bus)
}

/// The middleware that send or handle the message: the tagged ones go in
/// front of them.
const LAST_MIDDLEWARE: [&str; 3] = [
    "messenger.middleware.send_message",
    "messenger.middleware.chain",
    "messenger.middleware.handle_message",
];

/// `$key = $id`, then `$id#0`, `$id#1`... until the key is free.
fn free_key(items: &IdMap<Value>, id: &str) -> String {
    let mut key = id.to_owned();
    let mut n = 0;
    while items.contains_key(&key) {
        key = format!("{id}#{n}");
        n += 1;
    }
    key
}

/// `addTaggedMiddleware(...)`: the middleware of the configuration of a
/// bus with the ones tagged for this bus and for all buses.
pub(super) fn add_tagged_middleware(
    container: &ContainerBuilder,
    bus_id: &str,
    middleware: &Value,
    tagged: Option<&TaggedMiddleware>,
    tagged_for_all_buses: Option<&TaggedMiddleware>,
) -> Result<Value> {
    let mut items: IdMap<Value> = IdMap::new();
    let mut names: IdMap<Vec<String>> = IdMap::new();
    let mut constraints: IdMap<Constraint> = IdMap::new();
    let mut service_ids: IdMap<String> = IdMap::new();
    let mut insert_at = None;

    let mut tagged = tagged.cloned().unwrap_or_default();
    let mut for_all_buses = tagged_for_all_buses.cloned().unwrap_or_default();

    for item in middleware.as_array().into_iter().flat_map(PhpArray::values) {
        let id = item
            .as_array()
            .and_then(|item| get(item, "id"))
            .map_or_else(String::new, |id| string(&id));
        let prefixed = format!("messenger.middleware.{id}");
        let service_id = if container.has(&prefixed) {
            prefixed
        } else {
            id.clone()
        };

        // tags are on definitions, so a middleware configured through an alias is compared by the definition it points to
        let definition_id = follow_aliases(container, &service_id)?;

        if tagged.contains_key(&definition_id) {
            return Err(runtime(format!(
                "Invalid middleware service \"{definition_id}\": it is both listed in the configuration of bus \"{bus_id}\" and tagged \"messenger.middleware\" for it."
            )));
        }

        // a middleware tagged for all buses keeps the position the configuration of a bus gives it
        for_all_buses.remove(&definition_id);

        // tagged middleware go after the configured ones, in front of the ones that send and handle the message
        if insert_at.is_none() && LAST_MIDDLEWARE.contains(&service_id.as_str()) {
            insert_at = Some(items.len());
        }

        let key = free_key(&items, &id);
        items.insert(key.as_str(), item.clone());
        names.insert(key, vec![id, service_id, definition_id]);
    }

    let mut seed: Vec<String> = items.keys().map(str::to_owned).collect();
    let mut tagged_keys = Vec::new();

    tagged.union(&for_all_buses);
    for (service_id, constraint) in tagged.iter() {
        let key = free_key(&items, service_id);
        let mut item = PhpArray::new();
        item.insert(Key::from("id"), Value::from(service_id));
        items.insert(key.as_str(), Value::Array(item));

        if !constraint.is_empty() {
            constraints.insert(key.as_str(), constraint.clone());
            service_ids.insert(key.as_str(), service_id.to_owned());
        }

        names.insert(key.as_str(), vec![service_id.to_owned()]);
        tagged_keys.push(key);
    }

    let insert_at = insert_at.unwrap_or(seed.len());
    seed.splice(insert_at..insert_at, tagged_keys);

    let mut by_id = Aliases::new();
    let mut by_class = Aliases::new();
    for (key, ids) in names.iter() {
        for (i, id) in ids.iter().enumerate() {
            if !ids[..i].contains(id) {
                push(&mut by_id, id, key);
            }
        }

        if let Some(service_id) = ids.last()
            && container.has(service_id)
            && let Some(class) = container.find_definition(service_id)?.class()
            && let Value::String(class) = container
                .get_parameter_bag()
                .resolve_value(&Value::from(class), &[])?
        {
            push(&mut by_class, &class.to_string_lossy(), key);
        }
    }

    let resolved = resolve_aliased_targets(container, &constraints, &by_id, &service_ids)?;
    by_id.union(&resolved);
    by_id.union(&by_class);

    let sorted =
        BeforeAfterSorter::sort(&seed, &constraints, &by_id, Names::default()).map_err(|e| {
            cannot_order(
                &format!("Cannot order the middleware of bus \"{bus_id}\": "),
                e,
            )
        })?;

    Ok(Value::Array(PhpArray::list(
        sorted.iter().filter_map(|key| items.get(key).cloned()),
    )))
}

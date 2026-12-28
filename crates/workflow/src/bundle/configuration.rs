//! The configuration tree of `WorkflowBundle::configure()`: the root node
//! and the closures that normalize the workflows, their places,
//! transitions and arcs.
//!
//! PHP's `class_exists()`, `is_a()` and constants are read from the class
//! registry of the container the tree is made for. A tree made without a
//! container knows no classes: a class that the configuration names is then
//! taken as valid.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::definition::DefinitionConfigurator;
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType, NodeBuilder};
use symfony_config::{Class, Error};
use symfony_dependency_injection::bundle_support::Classes;
use symfony_dependency_injection::bundle_support::tree::{
    assoc, at, backed_value, count, get, invalid_configuration, isset, key_exists, offset, push,
    strings, text,
};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};
use symfony_finder::Glob;

use crate::dependency_injection::services::DEFINITION_VALIDATOR_INTERFACE;
use crate::workflow_events::WorkflowEvents;

/// The classes of the application, when a container gives them.
#[derive(Clone)]
struct Env(Option<Arc<ClassRegistry>>);

impl Env {
    /// Whether the registry has `class` as a kind that `kinds` accepts;
    /// `true` without a registry.
    fn has(&self, class: &Value, kinds: fn(ClassKind) -> bool) -> bool {
        self.0.as_ref().is_none_or(|classes| {
            classes
                .class(&String::from_utf8_lossy(&text(class)))
                .is_some_and(|c| kinds(c.kind))
        })
    }

    /// `class_exists($class) || interface_exists($class, false)`.
    fn exists(&self, class: &Value) -> bool {
        self.has(class, |kind| kind != ClassKind::Trait)
    }

    /// `class_exists($class)`.
    fn class_exists(&self, class: &Value) -> bool {
        self.has(class, |kind| {
            matches!(kind, ClassKind::Class | ClassKind::Enum)
        })
    }

    /// `is_a($class, DefinitionValidatorInterface::class, true)`.
    fn is_validator(&self, class: &Value) -> bool {
        self.0.as_ref().is_none_or(|classes| {
            classes.is_a(
                &String::from_utf8_lossy(&text(class)),
                DEFINITION_VALIDATOR_INTERFACE,
            )
        })
    }

    /// `(new \\ReflectionClass($class))->getConstructor()?->getNumberOfRequiredParameters()`.
    fn required_parameters(&self, class: &Value) -> usize {
        let Some(classes) = &self.0 else { return 0 };
        classes
            .class(&String::from_utf8_lossy(&text(class)))
            .and_then(|class| classes.find_method(&class, "__construct"))
            .map_or(0, |(_, method)| {
                method.parameters.iter().filter(|p| !p.is_optional).count()
            })
    }
}

/// `DependencyInjection\Exception\LogicException`.
fn logic(message: String) -> Error {
    Error::new(
        Class::Other {
            class: "Symfony\\Component\\DependencyInjection\\Exception\\LogicException".to_owned(),
            exception: true,
        },
        message,
    )
}

/// The keys of a single workflow's configuration.
const WORKFLOW_KEYS: [&str; 11] = [
    "audit_trail",
    "type",
    "marking_store",
    "supports",
    "definition_validators",
    "support_strategy",
    "initial_marking",
    "events_to_dispatch",
    "places",
    "transitions",
    "metadata",
];

/// Whether `workflows` is a map of workflows, not the options of a
/// workflow named "workflows".
fn is_map_of_workflows(workflows: &PhpArray) -> bool {
    workflows.is_list()
        || workflows
            .keys()
            .any(|k| !WORKFLOW_KEYS.iter().any(|w| Key::from(*w) == *k))
}

/// The root's own normalization: `{ name: ... }` becomes
/// `{ enabled: true, workflows: { name: ... } }`.
fn normalize_workflows(v: Value) -> Result<Value, Error> {
    let Value::Array(mut workflows) = v else {
        return Ok(v);
    };
    let enabled = Key::from("enabled");
    if workflows.get(&enabled).is_none_or(Value::is_null) {
        workflows.insert(enabled.clone(), Value::Bool(true));
    }
    if !matches!(workflows.get(&enabled), Some(Value::Bool(true))) {
        return Ok(Value::Array(workflows));
    }
    workflows.remove(&enabled);

    // a map of workflow options is a workflow named "workflows"
    if workflows.len() == 1
        && let Some(Value::Array(inner)) = workflows.get(&Key::from("workflows")).cloned()
        && is_map_of_workflows(&inner)
    {
        workflows = inner;
    }

    if workflows.len() == 1
        && let Some(first) = workflows.get(&Key::Int(0))
        && isset(first, "enabled")
        && count(first)? == 1
    {
        workflows = PhpArray::new();
    }

    for (key, workflow) in workflows.clone().iter() {
        if matches!(get(workflow, "enabled"), Some(Value::Bool(false))) {
            return Err(logic(format!(
                "Cannot disable a single workflow. Remove the configuration for the workflow \"{}\" instead.",
                String::from_utf8_lossy(&symfony_config::php::key_bytes(key))
            )));
        }
        if let Some(Value::Array(workflow)) = workflows.get_mut(key) {
            workflow.remove(&enabled);
        }
    }

    Ok(Value::Array(assoc([
        ("enabled", Value::Bool(true)),
        ("workflows", Value::Array(workflows)),
    ])))
}

/// `places: 'FQCN::glob'`: the values of the class's constants whose
/// name matches the glob.
fn places_from_glob(env: &Env, places: &Value) -> Result<Value, Error> {
    let places = text(places);
    let Some(at) = places.windows(2).position(|w| w == b"::") else {
        return Err(invalid_configuration(
            "The \"places\" option must be a \"FQCN::glob\" pattern in workflow configuration.",
        ));
    };
    let class = String::from_utf8_lossy(&places[..at]).into_owned();
    let pattern = &places[at + 2..];
    let found = env.0.as_ref().and_then(|classes| {
        let metadata = classes
            .class(&class)
            .filter(|c| c.kind != ClassKind::Trait)?;
        Some(classes.constants(&metadata))
    });
    let Some(constants) = found else {
        return Err(invalid_configuration(format!(
            "The \"places\" option must be a \"FQCN::glob\" pattern in workflow configuration, but class \"{class}\" is not found."
        )));
    };
    let regex = Glob::to_regex(pattern, false, true, Some(b'#'));
    let regex = php2rs_compatibility_tools::regex::Pcre::new(&regex)
        .map_err(|e| Error::new(Class::Error, e.to_string()))?;
    let mut places = PhpArray::new();
    for (name, value) in constants {
        if regex
            .is_match(name.as_bytes())
            .map_err(|e| Error::new(Class::Error, e.to_string()))?
        {
            push(&mut places, value)?;
        }
    }
    if places.is_empty() {
        return Err(invalid_configuration(format!(
            "No places found for pattern \"{class}::{}\" in workflow configuration.",
            String::from_utf8_lossy(pattern)
        )));
    }
    Ok(Value::Array(places))
}

/// The places list: each place an array with a name.
fn normalize_places(places: Value) -> Result<Value, Error> {
    let Value::Array(places) = places else {
        return Ok(places);
    };
    let mut normalized = PhpArray::new();
    for (key, value) in places.iter() {
        let mut value = match backed_value(value) {
            Some(backed) => Value::Array(assoc([("name", backed)])),
            None if !matches!(value, Value::Array(_)) => {
                Value::Array(assoc([("name", value.clone())]))
            }
            None => value.clone(),
        };
        if let Value::Array(v) = &mut value {
            let name = Key::from("name");
            if v.get(&name).is_none_or(Value::is_null) {
                v.insert(name, key.to_value());
            }
        }
        push(&mut normalized, value)?;
    }
    Ok(Value::Array(normalized))
}

/// The transitions: a transition keyed by a string takes it as its name.
fn normalize_transitions(transitions: Value) -> Result<Value, Error> {
    let Value::Array(transitions) = transitions else {
        return Ok(transitions);
    };
    let mut normalized = PhpArray::new();
    for (key, transition) in transitions.iter() {
        let mut key = key.to_value();
        let mut transition = transition.clone();
        if let Value::Array(t) = &mut transition {
            key = match t.get(&Key::from("key")) {
                Some(k) if !k.is_null() => k.clone(),
                _ => key,
            };
            if matches!(key, Value::String(_)) {
                let name = Key::from("name");
                if t.get(&name).is_none_or(Value::is_null) {
                    t.insert(name, key.clone());
                }
            }
            if !at(t, "name").is_truthy() {
                return Err(invalid_configuration(
                    "The \"name\" option is required for each transition in workflow configuration.",
                ));
            }
            t.remove(&Key::from("key"));
        }
        normalized.insert(offset(&key)?, transition);
    }
    Ok(Value::Array(normalized))
}

/// `['place' => $arcs['value'], 'weight' => $arcs['weight']]`.
fn xml_arc(arc: &PhpArray) -> Value {
    Value::Array(assoc([
        ("place", at(arc, "value")),
        ("weight", at(arc, "weight")),
    ]))
}

/// `$workflowNormalizeArcs`: the `from` and `to` arcs as a list of
/// `{place, weight}`.
fn normalize_arcs(arcs: Value) -> Result<Value, Error> {
    let Value::Array(arcs) = arcs else {
        return Ok(arcs);
    };
    // Fix XML parsing, when only one arc is defined
    let arcs = if key_exists(&arcs, "value") && key_exists(&arcs, "weight") {
        PhpArray::list([xml_arc(&arcs)])
    } else if key_exists(&arcs, "place") {
        PhpArray::list([Value::Array(arcs)])
    } else {
        arcs
    };

    let mut normalized = PhpArray::new();
    for arc in arcs.values() {
        let mut arc = if matches!(arc, Value::String(_)) || backed_value(arc).is_some() {
            Value::Array(assoc([("place", arc.clone())]))
        } else if let Value::Array(a) = arc {
            if key_exists(a, "value") && key_exists(a, "weight") {
                // Fix XML parsing
                xml_arc(a)
            } else {
                arc.clone()
            }
        } else {
            return Err(invalid_configuration(
                "The \"from\" arcs must be a list of strings or arrays in workflow configuration.",
            ));
        };
        if let Value::Array(a) = &mut arc
            && let Some(backed) = a.get(&Key::from("place")).and_then(backed_value)
        {
            a.insert("place", backed);
        }
        push(&mut normalized, arc)?;
    }
    Ok(Value::Array(normalized))
}

/// The `from` or `to` arcs node.
fn arcs<P: Clone>(node: &ArrayNodeDefinition<P>) -> Result<(), Error> {
    node.perform_no_deep_merging()
        .accept_and_wrap(&[ExprType::BackedEnum, ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(normalize_arcs)
        .end()?
        .requires_at_least_one_element()
        .array_prototype()?
        .accept_and_wrap(&[ExprType::String], Some(b"place"))?
        .children()
        .string_node("place")?
        .is_required()?
        .cannot_be_empty()?
        .end()
        .integer_node("weight")?
        .default_value(Value::Int(1))?
        .min(1)?
        .end()
        .end()
        .end();
    Ok(())
}

/// A `metadata` node.
fn metadata<P: Clone>(builder: &NodeBuilder<P>) -> Result<(), Error> {
    builder
        .array_node("metadata", None)?
        .use_attribute_as_key("key", true)
        .normalize_keys(false)
        .default_value(Value::Array(PhpArray::new()))?
        .example(Value::Array(assoc([
            ("color", Value::from("blue")),
            ("description", Value::from("Workflow to manage article.")),
        ])))?
        .variable_prototype()?
        .end()
        .end();
    Ok(())
}

/// `$v['supports']` read for truth.
fn supports(v: &Value) -> bool {
    get(v, "supports").is_some_and(Value::is_truthy)
}

/// The checks of the names in `events_to_dispatch`.
fn event_names(v: &Value) -> Vec<Vec<u8>> {
    v.as_array()
        .map_or_else(Vec::new, |names| names.values().map(text).collect())
}

/// Whether a name is none of the workflow events.
fn is_unknown_event(name: &[u8]) -> bool {
    let name = name.strip_prefix(b"!").unwrap_or(name);
    !WorkflowEvents::ALIASES
        .iter()
        .any(|(_, event)| event.as_bytes() == name)
}

/// Whether the list has both `!workflow.x` and `workflow.x` names.
fn mixes_lists(v: &Value) -> bool {
    let names = event_names(v);
    let blocked = names.iter().filter(|name| name.starts_with(b"!")).count();
    blocked > 0 && blocked < names.len()
}

/// Whether the list blocks the guard event.
fn blocks_guard(v: &Value) -> bool {
    let guard = format!("!{}", WorkflowEvents::GUARD);
    event_names(v).iter().any(|name| *name == guard.as_bytes())
}

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
pub(super) fn configure(definition: &DefinitionConfigurator) -> Result<(), Error> {
    let env = Env(Classes::of(definition).map(|classes| classes.0));
    let section = definition.root_node();
    section
        .can_be_disabled(None)?
        .normalize_keys(false)
        .accept_and_wrap(&[ExprType::Array], Some(b"workflows"))?
        .before_normalization()
        .if_array()
        .then(normalize_workflows)
        .end()?;
    let workflow = section
        .children()
        .array_node("workflows", Some("workflow"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?;
    let children = workflow.children();
    children
        .array_node("audit_trail", None)?
        .can_be_enabled(None)?
        .end()
        .enum_node("type")?
        .resolves_at_compile_time(true)
        .values(vec![Value::from("workflow"), Value::from("state_machine")])?
        .default_value(Value::from("state_machine"))?
        .end()
        .array_node("marking_store", None)?
        .children()
        .enum_node("type")?
        .resolves_at_compile_time(true)
        .values(vec![Value::from("method")])?
        .end()
        .scalar_node("property")?
        .cannot_be_empty()?
        .end()
        .scalar_node("service")?
        .resolves_at_compile_time(true)
        .cannot_be_empty()?
        .end()
        .end()
        .end();

    let classes = env.clone();
    children
        .array_node("supports", Some("support"))?
        .resolves_at_compile_time(true)
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .cannot_be_empty()?
        .validate()
        .if_true_with(move |v| !classes.exists(v))
        .then_invalid("The supported class or interface \"%s\" does not exist.")
        .end()?
        .end()
        .end();

    let (exists, is_a, constructor) = (env.clone(), env.clone(), env.clone());
    children
        .array_node("definition_validators", Some("definition_validator"))?
        .resolves_at_compile_time(true)
        .prototype("scalar")?
        .cannot_be_empty()?
        .validate()
        .if_true_with(move |v| !exists.class_exists(v))
        .then_invalid("The validation class %s does not exist.")
        .end()?
        .validate()
        .if_true_with(move |v| !is_a.is_validator(v))
        .then_invalid(format!(
            "The validation class %s is not an instance of \"{DEFINITION_VALIDATOR_INTERFACE}\"."
        ))
        .end()?
        .validate()
        .if_true_with(move |v| constructor.required_parameters(v) >= 1)
        .then_invalid("The %s validation class constructor must not have any arguments.")
        .end()?
        .end()
        .end()
        .scalar_node("support_strategy")?
        .resolves_at_compile_time(true)
        .cannot_be_empty()?
        .end()
        .array_node("initial_marking", None)?
        .accept_and_wrap(&[ExprType::BackedEnum, ExprType::String], None)?
        .default_value(Value::Array(PhpArray::new()))?
        .before_normalization()
        .if_array()
        .then(|markings| {
            let mut normalized = PhpArray::new();
            if let Value::Array(markings) = &markings {
                for marking in markings.values() {
                    push(
                        &mut normalized,
                        backed_value(marking).unwrap_or_else(|| marking.clone()),
                    )?;
                }
            }
            Ok(Value::Array(normalized))
        })
        .end()?
        .prototype("scalar")?
        .end()
        .end();

    children
        .array_node("events_to_dispatch", Some("event_to_dispatch"))?
        .default_null()?
        .string_prototype()?
        .end()
        .validate()
        .if_true_with(|v| event_names(v).iter().any(|name| is_unknown_event(name)))
        .then_invalid("The value must be \"null\" or an array of workflow events (like [\"workflow.enter\"]). Prefix an event with \"!\" to disable it (e.g. [\"!workflow.announce\"]).")
        .end()?
        .validate()
        .if_true_with(mixes_lists)
        .then_invalid("Cannot mix allow-list and block-list entries in \"events_to_dispatch\": every entry must start with \"!\" (block-list mode) or none of them must (allow-list mode).")
        .end()?
        .validate()
        .if_true_with(blocks_guard)
        .then_invalid("The \"workflow.guard\" event cannot be disabled in \"events_to_dispatch\": it is always dispatched.")
        .end()?
        .info("Select which Transition events should be dispatched for this Workflow. Prefix an event with \"!\" to disable it (e.g. [\"!workflow.announce\"]); future events are dispatched by default in block-list mode.")
        .example(strings(&["workflow.enter", "workflow.transition"]))?
        .end();

    let places = children.array_node("places", Some("place"))?;
    places
        .normalize_keys(false)
        .accept_and_wrap(&[ExprType::Array], Some(b"name"))?
        .before_normalization()
        .if_string()
        .then(move |places| places_from_glob(&env, &places))
        .end()?
        .before_normalization()
        .if_array()
        .then(normalize_places)
        .end()?;
    let place = places
        .array_prototype()?
        .accept_and_wrap(&[ExprType::String], Some(b"name"))?
        .children();
    place
        .scalar_node("name")?
        .resolves_at_compile_time(true)
        .is_required()?
        .cannot_be_empty()?
        .end();
    metadata(&place)?;

    let transitions = children.array_node("transitions", Some("transition"))?;
    transitions
        .normalize_keys(false)
        .accept_and_wrap(&[ExprType::Array], Some(b"name"))?
        .before_normalization()
        .if_array()
        .then(normalize_transitions)
        .end()?
        .is_required()?
        .requires_at_least_one_element();
    let transition = transitions.array_prototype()?.children();
    transition
        .string_node("name")?
        .resolves_at_compile_time(true)
        .is_required()?
        .cannot_be_empty()?
        .end()
        .string_node("guard")?
        .resolves_at_compile_time(true)
        .cannot_be_empty()?
        .info("An expression to block the transition.")
        .example(Value::from(
            "is_fully_authenticated() and is_granted('ROLE_JOURNALIST') and subject.getTitle() == 'My first article'",
        ))?
        .end();
    arcs(&transition.array_node("from", None)?)?;
    arcs(&transition.array_node("to", None)?)?;
    transition
        .integer_node("weight")?
        .default_value(Value::Int(1))?
        .validate()
        .if_true_with(|v| php2rs_compatibility_tools::value::ops::less(v, &Value::Int(1)))
        .then_invalid("The weight must be greater than 0.")
        .end()?
        .end();
    metadata(&transition)?;
    metadata(&children)?;

    workflow
        .validate()
        .if_true_with(|v| supports(v) && isset(v, "support_strategy"))
        .then_invalid("\"supports\" and \"support_strategy\" cannot be used together.")
        .end()?
        .before_normalization()
        .if_array()
        .then(|values| {
            // Special case to deal with XML when the user wants an empty array
            let Value::Array(mut values) = values else {
                return Ok(values);
            };
            if key_exists(&values, "event_to_dispatch")
                && at(&values, "event_to_dispatch").is_null()
            {
                values.insert("events_to_dispatch", Value::Array(PhpArray::new()));
                values.remove(&Key::from("event_to_dispatch"));
            }
            Ok(Value::Array(values))
        })
        .end()?;
    Ok(())
}

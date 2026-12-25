//! Port of `Configuration::addWorkflowSection()` (symfony/framework-bundle):
//! the `workflows` node and the closures that normalize its places,
//! transitions and arcs.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{Key, PhpArray, Value};
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType, NodeBuilder};
use symfony_config::{Class, Error};
use symfony_finder::Glob;

use super::php::{
    array_argument, assoc, at, backed_value, count, get, get_index, invalid_configuration, isset,
    key_exists, offset, push, strings, text,
};
use super::{Env, Root};

const DEFINITION_VALIDATOR_INTERFACE: &str =
    "Symfony\\Component\\Workflow\\Validator\\DefinitionValidatorInterface";
const WORKFLOW_EVENTS: &str = "Symfony\\Component\\Workflow\\WorkflowEvents";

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

/// The `workflows` node's own normalization: `workflows: { name: ... }`
/// becomes `{ enabled: true, workflows: { name: ... } }`.
fn normalize_workflows(v: Value) -> Result<Value, Error> {
    let Value::Array(array) = &v else {
        return Ok(v);
    };
    if !matches!(array.get(&Key::from("enabled")), Some(Value::Bool(true))) {
        return Ok(v);
    }
    let mut workflows = array.clone();
    workflows.remove(&Key::from("enabled"));
    let mut workflows = Value::Array(workflows);

    if count(&workflows)? == 1
        && get_index(&workflows, 0).is_some_and(|w| isset(w, "enabled"))
        && get_index(&workflows, 0).map(count).transpose()? == Some(1)
    {
        workflows = Value::Array(PhpArray::new());
    }

    if count(&workflows)? == 1 && isset(&workflows, "workflows") {
        let inner = get(&workflows, "workflows").cloned().unwrap_or_default();
        let inner_array = array_argument("array_is_list", &inner)?;
        if !inner_array.is_list()
            && inner_array
                .keys()
                .any(|k| !WORKFLOW_KEYS.iter().any(|w| Key::from(*w) == *k))
        {
            workflows = inner;
        }
    }

    if let Value::Array(list) = &mut workflows {
        for (key, workflow) in list.clone().iter() {
            if isset(workflow, "enabled")
                && matches!(get(workflow, "enabled"), Some(Value::Bool(false)))
            {
                return Err(logic(format!(
                    "Cannot disable a single workflow. Remove the configuration for the workflow \"{}\" instead.",
                    String::from_utf8_lossy(&symfony_config::php::key_bytes(key))
                )));
            }
            if let Some(Value::Array(w)) = list.get_mut(key) {
                w.remove(&Key::from("enabled"));
            }
        }
    }

    Ok(Value::Array(assoc([
        ("enabled", Value::Bool(true)),
        ("workflows", workflows),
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
    let metadata = env.classes.class(&class).filter(|_| env.exists(&class));
    let Some(metadata) = metadata else {
        return Err(invalid_configuration(format!(
            "The \"places\" option must be a \"FQCN::glob\" pattern in workflow configuration, but class \"{class}\" is not found."
        )));
    };
    let regex = Glob::to_regex(pattern, false, true, Some(b'#'));
    let regex = php_pcre::Pcre::new(&regex).map_err(|e| Error::new(Class::Error, e.to_string()))?;
    let mut found = PhpArray::new();
    for (name, value) in env.classes.constants(&metadata) {
        if regex
            .is_match(name.as_bytes())
            .map_err(|e| Error::new(Class::Error, e.to_string()))?
        {
            push(&mut found, value)?;
        }
    }
    if found.is_empty() {
        return Err(invalid_configuration(format!(
            "No places found for pattern \"{class}::{}\" in workflow configuration.",
            String::from_utf8_lossy(pattern)
        )));
    }
    Ok(Value::Array(found))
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

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
pub(super) fn add_workflow_section(root: &Root, env: &Env) -> Result<(), Error> {
    let section = root.children().array_node("workflows", Some("workflow"))?;
    section
        .can_be_enabled(None)?
        .normalize_keys(false)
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
        .values(vec![Value::from("workflow"), Value::from("state_machine")])?
        .default_value(Value::from("state_machine"))?
        .end()
        .array_node("marking_store", None)?
        .children()
        .enum_node("type")?
        .values(vec![Value::from("method")])?
        .end()
        .scalar_node("property")?
        .cannot_be_empty()?
        .end()
        .scalar_node("service")?
        .cannot_be_empty()?
        .end()
        .end()
        .end();

    let classes = env.clone();
    children
        .array_node("supports", Some("support"))?
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .cannot_be_empty()?
        .validate()
        .if_true_with(move |v| !classes.exists(&String::from_utf8_lossy(&text(v))))
        .then_invalid("The supported class or interface \"%s\" does not exist.")
        .end()?
        .end()
        .end();

    let (exists, is_a, constructor) = (env.clone(), env.clone(), env.clone());
    children
        .array_node("definition_validators", Some("definition_validator"))?
        .prototype("scalar")?
        .cannot_be_empty()?
        .validate()
        .if_true_with(move |v| !exists.class_exists(&String::from_utf8_lossy(&text(v))))
        .then_invalid("The validation class %s does not exist.")
        .end()?
        .validate()
        .if_true_with(move |v| {
            !is_a.classes.is_a(
                &String::from_utf8_lossy(&text(v)),
                DEFINITION_VALIDATOR_INTERFACE,
            )
        })
        .then_invalid(format!(
            "The validation class %s is not an instance of \"{DEFINITION_VALIDATOR_INTERFACE}\"."
        ))
        .end()?
        .validate()
        .if_true_with(move |v| {
            let class = String::from_utf8_lossy(&text(v)).into_owned();
            let required = constructor.classes.class(&class).and_then(|c| {
                constructor
                    .classes
                    .find_method(&c, "__construct")
                    .map(|(_, m)| m.parameters.iter().filter(|p| !p.is_optional).count())
            });
            required.is_some_and(|n| n >= 1)
        })
        .then_invalid("The %s validation class constructor must not have any arguments.")
        .end()?
        .end()
        .end()
        .scalar_node("support_strategy")?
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

    let events = env.clone();
    children
        .array_node("events_to_dispatch", Some("event_to_dispatch"))?
        .default_null()?
        .string_prototype()?
        .end()
        .validate()
        .if_true_with(move |v| {
            if v.is_null() || !events.class_exists(WORKFLOW_EVENTS) {
                return Ok(false);
            }
            let aliases = events
                .constant(WORKFLOW_EVENTS, "ALIASES")
                .unwrap_or_default();
            let aliases = aliases.as_array().cloned().unwrap_or_default();
            let values = array_argument("foreach", v).cloned().unwrap_or_default();
            Ok::<_, Error>(
                values
                    .values()
                    .any(|value| !aliases.values().any(|a| a.identical(value))),
            )
        })
        .then_invalid("The value must be \"null\" or an array of workflow events (like [\"workflow.enter\"]).")
        .end()?
        .info("Select which Transition events should be dispatched for this Workflow.")
        .example(strings(&["workflow.enter", "workflow.transition"]))?
        .end();

    let glob = env.clone();
    let places = children.array_node("places", Some("place"))?;
    places
        .normalize_keys(false)
        .before_normalization()
        .if_string()
        .then(move |places| places_from_glob(&glob, &places))
        .end()?
        .before_normalization()
        .if_array()
        .then(normalize_places)
        .end()?;
    let place = places.array_prototype()?.children();
    place
        .scalar_node("name")?
        .is_required()?
        .cannot_be_empty()?
        .end();
    metadata(&place)?;

    let transitions = children.array_node("transitions", Some("transition"))?;
    transitions
        .normalize_keys(false)
        .before_normalization()
        .if_array()
        .then(normalize_transitions)
        .end()?
        .is_required()?
        .requires_at_least_one_element();
    let transition = transitions.array_prototype()?.children();
    transition
        .string_node("name")?
        .is_required()?
        .cannot_be_empty()?
        .end()
        .string_node("guard")?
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
        .if_true_with(|v| php_value::ops::less(v, &Value::Int(1)))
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
        .validate()
        .if_true_with(|v| !supports(v) && !isset(v, "support_strategy"))
        .then_invalid("\"supports\" or \"support_strategy\" should be configured.")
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

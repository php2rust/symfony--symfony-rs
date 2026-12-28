//! Port of Symfony\Component\Workflow\DependencyInjection\WorkflowServiceRegistrar.php:
//! registers the services of a workflow in the container.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DependencyInjection/WorkflowServiceRegistrar.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::bundle_support::Classes;
use symfony_dependency_injection::bundle_support::config::{
    array, get, isset, php_logic, string, strings, truthy, unique_values,
};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, InvalidBehavior, Reference, Result,
};

const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const IN_MEMORY_METADATA_STORE: &str =
    "Symfony\\Component\\Workflow\\Metadata\\InMemoryMetadataStore";
const ARC: &str = "Symfony\\Component\\Workflow\\Arc";
const TRANSITION: &str = "Symfony\\Component\\Workflow\\Transition";
const GUARD_EXPRESSION: &str = "Symfony\\Component\\Workflow\\EventListener\\GuardExpression";
const WORKFLOW_DEFINITION: &str = "Symfony\\Component\\Workflow\\Definition";
const STATE_MACHINE_VALIDATOR: &str =
    "Symfony\\Component\\Workflow\\Validator\\StateMachineValidator";
const WORKFLOW_VALIDATOR: &str = "Symfony\\Component\\Workflow\\Validator\\WorkflowValidator";
const WORKFLOW_INTERFACE: &str = "Symfony\\Component\\Workflow\\WorkflowInterface";
const INSTANCE_OF_SUPPORT_STRATEGY: &str =
    "Symfony\\Component\\Workflow\\SupportStrategy\\InstanceOfSupportStrategy";
const AUDIT_TRAIL_LISTENER: &str =
    "Symfony\\Component\\Workflow\\EventListener\\AuditTrailListener";
const GUARD_LISTENER: &str = "Symfony\\Component\\Workflow\\EventListener\\GuardListener";
const AUTHENTICATION_EVENTS: &str = "Symfony\\Component\\Security\\Core\\AuthenticationEvents";

/// The guard listeners' configuration: event name => guard expressions.
type Guards = Vec<(String, Vec<Definition>)>;

/// `$guardsConfiguration[$eventName][] = new Definition(GuardExpression::class, [...])`.
fn add_guard(guards: &mut Guards, event_name: String, transition_id: &str, guard: &Value) {
    let expression = Definition::new(
        Some(GUARD_EXPRESSION),
        php_array![Reference::new(transition_id), guard.clone()],
    );
    match guards.iter_mut().find(|(name, _)| *name == event_name) {
        Some((_, expressions)) => expressions.push(expression),
        None => guards.push((event_name, vec![expression])),
    }
}

/// One transition registered: its guard and metadata recorded.
struct Transitions<'a> {
    workflow_id: &'a str,
    name: &'a str,
    counter: usize,
    references: Vec<Value>,
    guards: Guards,
    metadata: Definition,
}

impl Transitions<'_> {
    fn register(
        &mut self,
        c: &mut ContainerBuilder,
        transition: &PhpArray,
        from: Value,
        to: Value,
    ) -> Result<()> {
        let transition_id = format!(".{}.transition.{}", self.workflow_id, self.counter);
        self.counter += 1;
        c.register(&transition_id, Some(TRANSITION))?
            .set_arguments(php_array![get(transition, "name").clone(), from, to]);
        self.references
            .push(Value::from(Reference::new(transition_id.as_str())));
        if isset(transition, "guard") {
            let event_name = format!(
                "workflow.{}.guard.{}",
                self.name,
                string(get(transition, "name"))
            );
            add_guard(
                &mut self.guards,
                event_name,
                &transition_id,
                get(transition, "guard"),
            );
        }
        if truthy(transition, "metadata") {
            self.metadata.add_method_call(
                "offsetSet",
                php_array![
                    Reference::new(transition_id.as_str()),
                    get(transition, "metadata").clone()
                ],
                false,
            )?;
        }
        Ok(())
    }
}

/// `final class WorkflowServiceRegistrar` (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkflowServiceRegistrar;

impl WorkflowServiceRegistrar {
    /// `new WorkflowServiceRegistrar()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `register($container, $name, $workflow, $sourceClass)`: registers
    /// the workflow of a configuration that the "workflow.workflows" node
    /// normalized, and gives the id of its service.
    ///
    /// # Errors
    ///
    /// A `LogicException` when a service of the workflow exists already,
    /// or when a guard needs a component that is not installed.
    #[expect(clippy::unused_self, reason = "upstream's method")]
    pub fn register(
        self,
        container: &mut ContainerBuilder,
        name: &str,
        workflow: &PhpArray,
        source_class: Option<&str>,
    ) -> Result<String> {
        register(container, name, workflow, source_class)
    }
}

/// [`WorkflowServiceRegistrar::register`].
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
fn register(
    container: &mut ContainerBuilder,
    name: &str,
    workflow: &PhpArray,
    source_class: Option<&str>,
) -> Result<String> {
    let registry_definition = container.get_definition("workflow.registry")?;
    let classes = Classes(container.class_registry());
    let mut workflow = workflow.clone();

    let type_ = string(get(&workflow, "type"));
    let workflow_id = format!("{type_}.{name}");

    for id in [
        workflow_id.clone(),
        format!("{workflow_id}.definition"),
        format!("{workflow_id}.metadata_store"),
    ] {
        if container.has(&id) {
            return Err(Error::logic(format!(
                "Cannot register workflow \"{name}\": service ID \"{id}\" already exists."
            )));
        }
    }

    // Process Metadata (workflow + places (transition is done in the "create transition" block))
    let metadata_store_definition = Definition::new(
        Some(IN_MEMORY_METADATA_STORE),
        php_array![PhpArray::new(), PhpArray::new(), Value::Null],
    );
    if truthy(&workflow, "metadata") {
        metadata_store_definition.replace_argument(0, get(&workflow, "metadata").clone())?;
    }
    let mut places_metadata = PhpArray::new();
    for place in array(&workflow, "places").values() {
        let place = place.as_array().cloned().unwrap_or_default();
        if truthy(&place, "metadata") {
            places_metadata.insert(
                Key::from(string(get(&place, "name")).as_str()),
                get(&place, "metadata").clone(),
            );
        }
    }
    if !places_metadata.is_empty() {
        metadata_store_definition.replace_argument(1, Value::Array(places_metadata))?;
    }

    // Create transitions
    let mut transitions = Transitions {
        workflow_id: &workflow_id,
        name,
        // Global transition counter per workflow
        counter: 0,
        references: Vec::new(),
        guards: Vec::new(),
        metadata: Definition::new(Some("SplObjectStorage"), PhpArray::new()),
    };
    for transition in array(&workflow, "transitions").values() {
        let mut transition = transition.as_array().cloned().unwrap_or_default();
        for direction in ["from", "to"] {
            let arcs: PhpArray = array(&transition, direction)
                .iter()
                .map(|(k, arc)| {
                    let arc = arc.as_array().cloned().unwrap_or_default();
                    let weight = match get(&arc, "weight") {
                        Value::Null => Value::Int(1),
                        weight => weight.clone(),
                    };
                    (
                        k.clone(),
                        Value::from(Definition::new(
                            Some(ARC),
                            php_array![get(&arc, "place").clone(), weight],
                        )),
                    )
                })
                .collect();
            transition.insert(direction, Value::Array(arcs));
        }
        if type_ == "workflow" {
            let from = get(&transition, "from").clone();
            let to = get(&transition, "to").clone();
            transitions.register(container, &transition, from, to)?;
        } else if type_ == "state_machine" {
            for from in array(&transition, "from").values() {
                for to in array(&transition, "to").values() {
                    transitions.register(
                        container,
                        &transition,
                        Value::Array(php_array![from.clone()]),
                        Value::Array(php_array![to.clone()]),
                    )?;
                }
            }
        }
    }
    let Transitions {
        references,
        guards,
        metadata,
        ..
    } = transitions;
    metadata_store_definition.replace_argument(2, metadata)?;
    let metadata_store_id = format!("{workflow_id}.metadata_store");
    container.set_definition(&metadata_store_id, metadata_store_definition)?;

    // Create places
    let places: PhpArray = PhpArray::list(
        array(&workflow, "places")
            .values()
            .filter_map(|place| place.as_array().and_then(|p| p.get(&Key::from("name"))))
            .cloned(),
    );
    let initial_marking = match get(&workflow, "initial_marking") {
        Value::Null => Value::Array(PhpArray::new()),
        marking => marking.clone(),
    };

    // Create a Definition
    let definition_definition = Definition::new(Some(WORKFLOW_DEFINITION), PhpArray::new());
    definition_definition
        .add_argument(places)
        .add_argument(PhpArray::list(references))
        .add_argument(initial_marking)
        .add_argument(Reference::new(metadata_store_id.as_str()));
    let definition_definition_id = format!("{workflow_id}.definition");

    // Create MarkingStore
    let marking_store = array(&workflow, "marking_store");
    let marking_store_definition =
        if isset(&marking_store, "type") || isset(&marking_store, "property") {
            let definition = Definition::child("workflow.marking_store.method");
            definition.set_arguments(php_array![
                type_ == "state_machine", // single state
                match get(&marking_store, "property") {
                    Value::Null => Value::from("marking"),
                    property => property.clone(),
                },
            ]);
            Value::from(definition)
        } else if isset(&marking_store, "service") {
            Value::from(Reference::new(string(get(&marking_store, "service"))))
        } else {
            Value::Null
        };

    // Validation
    let validator = match type_.as_str() {
        "state_machine" => STATE_MACHINE_VALIDATOR,
        "workflow" => WORKFLOW_VALIDATOR,
        _ => return Err(php_logic(format!("Invalid workflow type \"{type_}\"."))),
    };
    let mut definition_validators = array(&workflow, "definition_validators");
    definition_validators
        .push(Value::from(validator))
        .map_err(|_| {
            php_logic("Cannot add element to the array as the next element is already occupied")
        })?;
    workflow.insert(
        "definition_validators",
        Value::Array(definition_validators.clone()),
    );

    // Create Workflow
    let workflow_definition = Definition::child(&format!("{type_}.abstract"));
    workflow_definition.replace_argument(0, Reference::new(definition_definition_id.as_str()))?;
    workflow_definition.replace_argument(1, marking_store_definition)?;
    workflow_definition.replace_argument(3, Value::from(name))?;
    workflow_definition.replace_argument(4, get(&workflow, "events_to_dispatch").clone())?;

    workflow_definition.add_tag(
        "workflow",
        php_array![
            "name" => name,
            "supports" => get(&workflow, "supports").clone(),
            "support_strategy" => get(&workflow, "support_strategy").clone(),
            "source_class" => source_class.map_or(Value::Null, Value::from),
            "metadata" => get(&workflow, "metadata").clone(),
            "definition_validators" => definition_validators,
            "definition_id" => definition_definition_id.as_str(),
        ],
    );
    if type_ == "workflow" {
        workflow_definition.add_tag("workflow.workflow", php_array!["name" => name]);
    } else if type_ == "state_machine" {
        workflow_definition.add_tag("workflow.state_machine", php_array!["name" => name]);
    }

    // Store to container
    container.set_definition(&workflow_id, workflow_definition)?;
    container.set_definition(&definition_definition_id, definition_definition)?;
    container.register_alias_for_argument(
        &workflow_id,
        WORKFLOW_INTERFACE,
        Some(&format!("{name}.{type_}")),
        Some(name),
    )?;

    // Add workflow to Registry
    if truthy(&workflow, "supports") {
        for supported_class_name in array(&workflow, "supports").values() {
            let strategy_definition = Definition::new(
                Some(INSTANCE_OF_SUPPORT_STRATEGY),
                php_array![supported_class_name.clone()],
            );
            registry_definition.add_method_call(
                "addWorkflow",
                php_array![Reference::new(workflow_id.as_str()), strategy_definition],
                false,
            )?;
        }
    } else if isset(&workflow, "support_strategy") {
        registry_definition.add_method_call(
            "addWorkflow",
            php_array![
                Reference::new(workflow_id.as_str()),
                Reference::new(string(get(&workflow, "support_strategy")))
            ],
            false,
        )?;
    }

    // Enable the AuditTrail
    if truthy(&array(&workflow, "audit_trail"), "enabled") {
        let listener = Definition::new(Some(AUDIT_TRAIL_LISTENER), PhpArray::new());
        listener.add_tag("monolog.logger", php_array!["channel" => "workflow"]);
        for (event, method) in [
            ("leave", "onLeave"),
            ("transition", "onTransition"),
            ("enter", "onEnter"),
        ] {
            listener.add_tag(
                "kernel.event_listener",
                php_array![
                    "event" => format!("workflow.{name}.{event}"),
                    "method" => method,
                ],
            );
        }
        listener.add_argument(Reference::new("logger"));
        container.set_definition(&format!(".{workflow_id}.listener.audit_trail"), listener)?;
    }

    // Add Guard Listener
    if !guards.is_empty() {
        if !classes.class_exists(EXPRESSION_LANGUAGE) {
            return Err(Error::logic(
                "Cannot guard workflows as the ExpressionLanguage component is not installed. Try running \"composer require symfony/expression-language\".",
            ));
        }

        if !classes.class_exists(AUTHENTICATION_EVENTS) {
            return Err(Error::logic(
                "Cannot guard workflows as the Security component is not installed. Try running \"composer require symfony/security-core\".",
            ));
        }

        let guard = Definition::new(Some(GUARD_LISTENER), PhpArray::new());

        let guards_configuration: PhpArray = guards
            .iter()
            .map(|(event_name, expressions)| {
                (
                    Key::from(event_name.as_str()),
                    Value::Array(PhpArray::list(expressions.iter().cloned().map(Value::from))),
                )
            })
            .collect();
        guard.set_arguments(php_array![
            guards_configuration,
            Reference::new("workflow.security.expression_language"),
            Reference::new("security.token_storage"),
            Reference::new("security.authorization_checker"),
            Reference::new("security.authentication.trust_resolver"),
            Reference::new("security.role_hierarchy"),
            Reference::with_behavior("validator", InvalidBehavior::Null),
        ]);
        for (event_name, _) in &guards {
            guard.add_tag(
                "kernel.event_listener",
                php_array!["event" => event_name.as_str(), "method" => "onTransition"],
            );
        }

        container.set_definition(&format!(".{workflow_id}.listener.guard"), guard)?;
        container.set_parameter("workflow.has_guard_listeners", Value::Bool(true))?;

        let guard_expressions = guards
            .iter()
            .flat_map(|(_, expressions)| expressions)
            .map(|expression| expression.argument(1))
            .collect::<Result<Vec<_>>>()?;
        container
            .get_definition("workflow.security.expression_language")?
            .add_tag(
                "expression_language.compiled",
                php_array![
                    "expressions" => unique_values(&PhpArray::list(guard_expressions)),
                    "variables" => strings([
                        "subject",
                        "auth_checker",
                        "trust_resolver",
                        "validator",
                        "token",
                        "user",
                        "role_names",
                    ]),
                    "source" => format!("the guards of the \"{name}\" workflow"),
                ],
            );
    }

    Ok(workflow_id)
}

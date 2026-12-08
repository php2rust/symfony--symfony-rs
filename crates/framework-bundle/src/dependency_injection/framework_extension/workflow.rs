//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerWorkflowConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::{Definition, Error, InvalidBehavior, Reference, Result};

use super::php::{array, at, get, isset, php_logic, string, truthy};
use super::{Ctx, EXPRESSION_LANGUAGE};

const WORKFLOW: &str = "Symfony\\Component\\Workflow\\Workflow";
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
type Guards = Vec<(String, Vec<Value>)>;

/// `$guardsConfiguration[$eventName][] = new Definition(GuardExpression::class, [...])`.
fn add_guard(guards: &mut Guards, event_name: String, transition_id: &str, guard: &Value) {
    let expression = Value::from(Definition::new(
        Some(GUARD_EXPRESSION),
        php_array![Reference::new(transition_id), guard.clone()],
    ));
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
        c: &mut symfony_dependency_injection::ContainerBuilder,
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

/// `registerWorkflowConfiguration($config, $container, $loader)`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register_workflow_configuration(config: &Value, ctx: &Ctx) -> Result<()> {
    if !at(config, "enabled").is_truthy() {
        ctx.c().remove_definition("console.command.workflow_dump");

        return Ok(());
    }

    if !ctx.classes.class_exists(WORKFLOW) {
        return Err(Error::logic(
            "Workflow support cannot be enabled as the Workflow component is not installed. Try running \"composer require symfony/workflow\".",
        ));
    }

    ctx.load("workflow.php")?;

    let mut c = ctx.c();
    let registry_definition = c.get_definition("workflow.registry")?;

    let config = config.as_array().cloned().unwrap_or_default();
    for (name, workflow) in array(&config, "workflows").iter() {
        let name = match name {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        let mut workflow = workflow.as_array().cloned().unwrap_or_default();
        let type_ = string(get(&workflow, "type"));
        let workflow_id = format!("{type_}.{name}");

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
            name: &name,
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
                transitions.register(&mut c, &transition, from, to)?;
            } else if type_ == "state_machine" {
                for from in array(&transition, "from").values() {
                    for to in array(&transition, "to").values() {
                        transitions.register(
                            &mut c,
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
        c.set_definition(&metadata_store_id, metadata_store_definition)?;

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
        workflow_definition
            .replace_argument(0, Reference::new(definition_definition_id.as_str()))?;
        workflow_definition.replace_argument(1, marking_store_definition)?;
        workflow_definition.replace_argument(3, Value::from(name.as_str()))?;
        workflow_definition.replace_argument(4, get(&workflow, "events_to_dispatch").clone())?;

        workflow_definition.add_tag(
            "workflow",
            php_array![
                "name" => name.as_str(),
                "metadata" => get(&workflow, "metadata").clone(),
                "definition_validators" => definition_validators,
                "definition_id" => definition_definition_id.as_str(),
            ],
        );
        if type_ == "workflow" {
            workflow_definition.add_tag("workflow.workflow", php_array!["name" => name.as_str()]);
        } else if type_ == "state_machine" {
            workflow_definition.add_tag(
                "workflow.state_machine",
                php_array!["name" => name.as_str()],
            );
        }

        // Store to container
        c.set_definition(&workflow_id, workflow_definition)?;
        c.set_definition(&definition_definition_id, definition_definition)?;
        c.register_alias_for_argument(
            &workflow_id,
            WORKFLOW_INTERFACE,
            Some(&format!("{name}.{type_}")),
            Some(&name),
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
            c.set_definition(&format!(".{workflow_id}.listener.audit_trail"), listener)?;
        }

        // Add Guard Listener
        if !guards.is_empty() {
            if !ctx.classes.class_exists(EXPRESSION_LANGUAGE) {
                return Err(Error::logic(
                    "Cannot guard workflows as the ExpressionLanguage component is not installed. Try running \"composer require symfony/expression-language\".",
                ));
            }

            if !ctx.classes.class_exists(AUTHENTICATION_EVENTS) {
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
                        Value::Array(PhpArray::list(expressions.iter().cloned())),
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

            c.set_definition(&format!(".{workflow_id}.listener.guard"), guard)?;
            c.set_parameter("workflow.has_guard_listeners", Value::Bool(true))?;
        }
    }
    Ok(())
}

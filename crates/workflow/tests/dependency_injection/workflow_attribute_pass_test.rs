//! Port of Tests/DependencyInjection/WorkflowAttributePassTest.php.
//!
//! The classes of the test are declared to the container's class registry.
//!
//! Upstream: symfony/workflow Tests/DependencyInjection/WorkflowAttributePassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::WorkflowType;
use php2rs_rustfony_workflow::attribute::{AsWorkflow, AsWorkflowArguments, Place, Transition};
use php2rs_rustfony_workflow::bundle::WorkflowBundle;
use php2rs_rustfony_workflow::dependency_injection::attribute_reader::as_workflow_value;
use php2rs_rustfony_workflow::dependency_injection::services::register_classes;
use symfony_config::resource::ResourceInterface;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
    Reflector,
};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error};

use super::attribute_classes::{
    AS_GUARD_LISTENER, TASK, TASK_STEP, TASK_WORKFLOW, WORKFLOW_TRAIT, attribute,
    task_step_metadata, task_workflow_metadata, transition, with_constant, with_go, with_listener,
    workflow_class,
};
use super::support::{
    LOGIC_EXCEPTION, assert_compile_fails, assert_transition, at, compile, definition, id_of,
    transitions,
};

const NS: &str = "Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\";
const GUARD_EVENT: &str = "Symfony\\Component\\Workflow\\Event\\GuardEvent";
const AS_COMPLETED_LISTENER: &str = "Symfony\\Component\\Workflow\\Attribute\\AsCompletedListener";
const AS_EVENT_LISTENER: &str = "Symfony\\Component\\EventDispatcher\\Attribute\\AsEventListener";
const WORKFLOW_INTERFACE: &str = "Symfony\\Component\\Workflow\\WorkflowInterface";

fn name(class: &str) -> String {
    format!("{NS}{class}")
}

/// `#[AsWorkflow(supports: \stdClass::class)] class $class`.
fn supporting(class: &str) -> ClassMetadata {
    workflow_class(&name(class), php_array!["supports" => "stdClass"])
}

fn workflow_type() -> Value {
    WorkflowType::Workflow.to_value()
}

/// `class DescribedWorkflow extends AsWorkflow`.
fn described_workflow() -> ClassMetadata {
    let class = name("DescribedWorkflow");
    ClassMetadata::class(&class)
        .with_parent(AsWorkflow::CLASS)
        .with_constructor(move |arguments| {
            let description = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("description")))
                .cloned()
                .unwrap_or_default();
            let supports = arguments
                .get(&Key::from("supports"))
                .cloned()
                .unwrap_or_else(|| Value::Array(PhpArray::new()));
            Ok(as_workflow_value(
                &class,
                AsWorkflow::new(AsWorkflowArguments {
                    supports,
                    metadata: php_array!["description" => description],
                    ..AsWorkflowArguments::default()
                })
                .unwrap(),
            ))
        })
}

/// The classes of the test.
#[expect(
    clippy::too_many_lines,
    reason = "the attributes of each class of the test"
)]
fn classes() -> Vec<ClassMetadata> {
    let described = |arguments: PhpArray| attribute(&name("DescribedWorkflow"), arguments);
    let guard = |arguments: PhpArray| attribute(AS_GUARD_LISTENER, arguments);

    let mut base = ClassMetadata::class(&name("PassWorkflowBase")).with_abstract(true);
    base.traits = vec![WORKFLOW_TRAIT.to_owned()];
    let mut nested_trait = ClassMetadata::class(&name("PassNestedTrait"));
    nested_trait.kind = ClassKind::Trait;
    nested_trait.traits = vec![WORKFLOW_TRAIT.to_owned()];
    let mut nested = with_go(supporting("PassNestedTraitWorkflow"));
    nested.traits = vec![name("PassNestedTrait")];

    let mut described_class = with_listener(
        with_go(ClassMetadata::class(&name("PassDescribedWorkflow"))),
        "guardGo",
        GUARD_EVENT,
        guard(php_array!["transition" => "go"]),
    );
    described_class.attributes = vec![described(
        php_array! { 0 => "Moves from a to b", "supports" => "stdClass" },
    )];
    let mut several = with_go(supporting("PassSeveralAsWorkflowAttributes"));
    several
        .attributes
        .push(described(php_array!["Moves from a to b"]));

    let mut scoped = with_go(supporting("PassScopedListenersWorkflow"));
    scoped.attributes.push(attribute(
        AS_COMPLETED_LISTENER,
        php_array!["method" => "onCompleted"],
    ));
    for (method, listener) in [
        ("guardAll", guard(PhpArray::new())),
        ("guardGo", guard(php_array!["transition" => "go"])),
        ("guardOther", guard(php_array!["other"])),
        (
            "guardEveryWorkflow",
            attribute(AS_EVENT_LISTENER, php_array!["workflow.guard"]),
        ),
    ] {
        scoped = with_listener(scoped, method, GUARD_EVENT, listener);
    }
    let scoped = scoped.with_method(MethodMetadata::public("onCompleted").with_return_type("void"));

    let initial = || attribute(Place::CLASS, php_array!["initial" => true]);

    vec![
        task_step_metadata(),
        task_workflow_metadata(),
        with_go(workflow_class(
            &name("PassPlainWorkflow"),
            php_array!["type" => workflow_type(), "supports" => "stdClass"],
        )),
        with_go(workflow_class(
            &name("PassRegistryLessWorkflow"),
            PhpArray::new(),
        )),
        with_go(supporting("PassUnrelatedSetterWorkflow")).with_method(
            MethodMetadata::public("setWorkflow")
                .with_parameters(vec![ParameterMetadata::new("workflow", Some("string"))])
                .with_return_type("void"),
        ),
        base,
        with_go(supporting("PassInheritedTraitWorkflow")).with_parent(&name("PassWorkflowBase")),
        nested_trait,
        nested,
        described_workflow(),
        described_class,
        several,
        with_constant(
            supporting("PassRepeatedStateMachine"),
            "GO",
            "go",
            vec![transition("a", "c"), transition("b", "c")],
        ),
        with_constant(
            workflow_class(
                &name("PassJoinWorkflow"),
                php_array!["type" => workflow_type(), "supports" => "stdClass"],
            ),
            "GO",
            "go",
            vec![transition(php_array!["a", "b"], "c")],
        ),
        scoped,
        with_constant(
            supporting("PassGuardedWorkflow"),
            "GO",
            "go",
            vec![attribute(
                Transition::CLASS,
                php_array!["from" => "a", "to" => "b", "guard" => "subject.ready"],
            )],
        ),
        with_go(workflow_class(
            &name("PassInvalidEventsWorkflow"),
            php_array![
                "supports" => "stdClass",
                "eventsToDispatch" => php_array!["!workflow.guard"],
            ],
        )),
        with_go(workflow_class(
            &name("PassOtherTaskWorkflow"),
            php_array! { 0 => "task", "supports" => "stdClass" },
        )),
        with_listener(
            ClassMetadata::class(&name("PassOrphanListener")),
            "guard",
            GUARD_EVENT,
            guard(php_array!["transition" => "go"]),
        ),
        with_go(with_constant(
            with_constant(
                supporting("PassSeveralInitialPlacesStateMachine"),
                "A",
                "a",
                vec![initial()],
            ),
            "B",
            "b",
            vec![initial()],
        )),
    ]
}

/// `get_object_vars($attribute)`.
fn attribute_vars(
    registry: &ClassRegistry,
    attribute: &AttributeMetadata,
) -> Result<PhpArray, Error> {
    let class = registry.class(&attribute.class).unwrap();
    let attribute = class
        .constructor
        .as_ref()
        .unwrap()
        .call(&attribute.arguments)?;
    Ok(attribute.as_object().unwrap().properties())
}

/// `createContainer($config)`.
fn create_container(config: PhpArray) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut registry = (*container.class_registry()).clone();
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    register_classes(&mut registry);
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\Task",
    ));
    for class in classes() {
        registry.add_class(class);
    }
    let registry = Arc::new(registry);
    container.set_class_registry(Arc::clone(&registry));
    container.set_parameter("kernel.debug", false).unwrap();

    let bundle = WorkflowBundle::bundle();
    let bundle: &dyn symfony_dependency_injection::kernel::BundleInterface = &bundle;
    container.register_extension(bundle.get_container_extension().unwrap().unwrap());
    bundle.build(&mut container).unwrap();
    container
        .load_from_extension("workflow", Some(config))
        .unwrap();

    // Mimics the autoconfiguration of the listeners done by the ServicesBundle
    container.register_attribute_for_autoconfiguration_with_reflector(
        AS_EVENT_LISTENER,
        Arc::new(
            move |definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
                let mut tag_attributes = attribute_vars(&registry, attribute)?;
                if let Reflector::Method { method, .. } = reflector {
                    tag_attributes.insert("method", Value::from(method.name.as_str()));
                }
                definition.add_tag("kernel.event_listener", tag_attributes);
                Ok(())
            },
        ),
        AttributeConfiguratorReflector::Typed(vec![
            "ReflectionClass".to_owned(),
            "ReflectionMethod".to_owned(),
        ]),
    );

    // Keep the definitions as they are to inspect them
    let passes = container.get_compiler_pass_config();
    passes.set_optimization_passes(Vec::new());
    passes.set_before_removing_passes(Vec::new());
    passes.set_removing_passes(Vec::new());
    passes.set_after_removing_passes(Vec::new());

    container
}

/// `$container->register($class, $class)->setAutoconfigured(true)`.
fn register(container: &mut ContainerBuilder, class: &str) {
    container
        .register(class, Some(class))
        .unwrap()
        .set_autoconfigured(true);
}

/// The container, compiled with the services `$classes`.
fn compiled(classes: &[&str]) -> ContainerBuilder {
    let mut container = create_container(PhpArray::new());
    for class in classes {
        register(&mut container, class);
    }
    compile(&mut container);
    container
}

/// The `$definition->getMethodCalls()` are one `setWorkflow($id)`.
#[track_caller]
fn assert_workflow_is_set(container: &ContainerBuilder, service: &str, id: &str) {
    let calls = definition(container, service).method_calls();
    assert_eq!(1, calls.len());
    assert_eq!(
        Value::from("setWorkflow"),
        at(calls.clone(), &[Key::Int(0), Key::Int(0)])
    );
    let arguments = at(calls, &[Key::Int(0), Key::Int(1)]);
    assert_eq!(1, arguments.as_array().unwrap().len());
    assert_eq!(id, id_of(&at(arguments, &[Key::Int(0)])));
}

/// A `kernel.event_listener` tag of a workflow listener.
fn listener_tag(event: &str, method: &str) -> PhpArray {
    php_array![
        "event" => event,
        "method" => method,
        "priority" => Value::Null,
        "dispatcher" => Value::Null,
        "before" => Value::Null,
        "after" => Value::Null,
    ]
}

#[expect(
    clippy::too_many_lines,
    reason = "one upstream test, kept in its order"
)]
#[test]
fn testTheWorkflowOfAClassIsRegistered() {
    let container = compiled(&[TASK_WORKFLOW]);

    let service = definition(&container, TASK_WORKFLOW);
    assert!(!service.has_tag(".workflow.attribute"));
    assert_workflow_is_set(&container, TASK_WORKFLOW, "state_machine.task");
    assert_eq!(
        php_array![
            listener_tag("workflow.task.guard.start", "guardStart"),
            listener_tag("workflow.task.transition.start", "onStart"),
        ],
        service.tag("kernel.event_listener")
    );

    let workflow = definition(&container, "state_machine.task");
    assert_eq!(Some("state_machine.abstract".to_owned()), workflow.parent());
    assert_eq!(Value::from("task"), workflow.argument("index_3").unwrap());
    assert_eq!(Value::Null, workflow.argument("index_4").unwrap());
    assert_eq!(
        php_array![php_array!["name" => "task"]],
        workflow.tag("workflow.state_machine")
    );
    let tag = |key: &str| at(workflow.tag("workflow"), &[Key::Int(0), key.into()]);
    assert_eq!(Value::from("task"), tag("name"));
    assert_eq!(Value::Array(php_array!["title" => "Task"]), tag("metadata"));
    assert_eq!(Value::Array(php_array![TASK]), tag("supports"));
    assert_eq!(Value::Null, tag("support_strategy"));
    assert_eq!(Value::from(TASK_WORKFLOW), tag("source_class"));
    let marking_store = Definition::from_value(&workflow.argument("index_1").unwrap()).unwrap();
    assert_eq!(
        Some("workflow.marking_store.method".to_owned()),
        marking_store.parent()
    );
    assert_eq!(php_array![true, "step"], marking_store.arguments());

    let workflow_definition = definition(&container, "state_machine.task.definition");
    assert_eq!(
        Value::Array(php_array!["new", "processing", "done", "failed"]),
        workflow_definition.argument(0_i64).unwrap()
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        workflow_definition.argument(2_i64).unwrap()
    );
    let transitions = transitions(&container, "state_machine.task.definition");
    assert_eq!(4, transitions.len());
    for (i, (name, from, to)) in [
        ("start", "new", "processing"),
        ("finish", "processing", "done"),
        ("finish", "failed", "done"),
        ("fail", "processing", "failed"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_transition(
            &container,
            &format!(".state_machine.task.transition.{i}"),
            name,
            &[(from, 1)],
            &[(to, 1)],
            &transitions[i],
        );
    }

    let metadata_store = definition(&container, "state_machine.task.metadata_store");
    assert_eq!(
        Value::Array(php_array!["title" => "Task"]),
        metadata_store.argument(0_i64).unwrap()
    );
    assert_eq!(
        Value::Array(php_array![
            "new" => php_array!["label" => "New"],
            "processing" => php_array!["label" => "Processing", "bg_color" => "#eee"],
        ]),
        metadata_store.argument(1_i64).unwrap()
    );

    for alias in [
        format!("{WORKFLOW_INTERFACE} $taskStateMachine"),
        format!(".{WORKFLOW_INTERFACE} $task"),
    ] {
        assert_eq!(
            "state_machine.task",
            container.get_alias(&alias).unwrap().to_string()
        );
    }

    let registry_calls = definition(&container, "workflow.registry").method_calls();
    assert_eq!(1, registry_calls.len());
    let argument = |i: i64| {
        at(
            registry_calls.clone(),
            &[Key::Int(0), Key::Int(1), Key::Int(i)],
        )
    };
    assert_eq!("state_machine.task", id_of(&argument(0)));
    assert_eq!(
        Value::from(TASK),
        Definition::from_value(&argument(1))
            .unwrap()
            .argument(0_i64)
            .unwrap()
    );

    let resources: Vec<String> = container
        .get_resources()
        .iter()
        .map(|resource| {
            String::from_utf8_lossy(&ResourceInterface::to_string(resource.as_ref())).into_owned()
        })
        .collect();
    for class in [TASK_WORKFLOW, TASK_STEP] {
        assert!(
            resources.contains(&format!("reflection.{class}")),
            "The enums used by the definition are tracked: {resources:?}"
        );
    }
}

#[test]
fn testTheWorkflowIsNotAddedToTheRegistryWithoutSupports() {
    let container = compiled(&[&name("PassRegistryLessWorkflow")]);

    assert!(container.has_definition("state_machine.pass_registry_less"));
    assert_eq!(
        PhpArray::new(),
        definition(&container, "workflow.registry").method_calls()
    );
}

#[test]
fn testTheWorkflowIsNotInjectedWhenTheClassDoesNotUseTheTrait() {
    let plain = name("PassPlainWorkflow");
    let setter = name("PassUnrelatedSetterWorkflow");
    let container = compiled(&[&plain, &setter]);

    assert_eq!(
        PhpArray::new(),
        definition(&container, &plain).method_calls()
    );
    assert!(container.has_definition("workflow.pass_plain"));
    assert_eq!(
        PhpArray::new(),
        definition(&container, &setter).method_calls(),
        "A method named setWorkflow() is not enough to inject the workflow"
    );
}

#[test]
fn testTheWorkflowIsInjectedWhenTheTraitIsInheritedOrNested() {
    let inherited = name("PassInheritedTraitWorkflow");
    let nested = name("PassNestedTraitWorkflow");
    let container = compiled(&[&inherited, &nested]);

    assert_workflow_is_set(&container, &inherited, "state_machine.pass_inherited_trait");
    assert_workflow_is_set(&container, &nested, "state_machine.pass_nested_trait");
}

#[test]
fn testAnAttributeExtendingAsWorkflowDefinesAWorkflow() {
    let class = name("PassDescribedWorkflow");
    let container = compiled(&[&class]);

    assert_eq!(
        Value::Array(php_array!["description" => "Moves from a to b"]),
        definition(&container, "state_machine.pass_described.metadata_store")
            .argument(0_i64)
            .unwrap()
    );
    let calls = definition(&container, "workflow.registry").method_calls();
    assert_eq!(
        "state_machine.pass_described",
        id_of(&at(calls, &[Key::Int(0), Key::Int(1), Key::Int(0)]))
    );
    assert_eq!(
        Value::from("workflow.pass_described.guard.go"),
        at(
            definition(&container, &class).tag("kernel.event_listener"),
            &[Key::Int(0), "event".into()]
        )
    );
}

#[test]
fn testAClassCannotHaveSeveralAsWorkflowAttributes() {
    let mut container = create_container(PhpArray::new());
    register(&mut container, &name("PassSeveralAsWorkflowAttributes"));

    assert_compile_fails(
        container,
        LOGIC_EXCEPTION,
        "\"Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\PassSeveralAsWorkflowAttributes\" cannot have several \"#[Symfony\\Component\\Workflow\\Attribute\\AsWorkflow]\" attributes, including the ones extending it.",
    );
}

#[test]
fn testRepeatedTransitionsAndJoins() {
    let container = compiled(&[&name("PassRepeatedStateMachine"), &name("PassJoinWorkflow")]);

    let repeated = transitions(&container, "state_machine.pass_repeated.definition");
    assert_eq!(2, repeated.len());
    for (i, from) in ["a", "b"].into_iter().enumerate() {
        assert_transition(
            &container,
            &format!(".state_machine.pass_repeated.transition.{i}"),
            "go",
            &[(from, 1)],
            &[("c", 1)],
            &repeated[i],
        );
    }

    let join = transitions(&container, "workflow.pass_join.definition");
    assert_eq!(1, join.len());
    assert_transition(
        &container,
        ".workflow.pass_join.transition.0",
        "go",
        &[("a", 1), ("b", 1)],
        &[("c", 1)],
        &join[0],
    );
}

#[test]
fn testListenersWithoutWorkflowListenToTheWorkflowOfTheClass() {
    let class = name("PassScopedListenersWorkflow");
    let container = compiled(&[&class]);

    let listeners: Vec<(Value, Value)> = definition(&container, &class)
        .tag("kernel.event_listener")
        .values()
        .map(|tag| {
            (
                at(tag.clone(), &["event".into()]),
                at(tag.clone(), &["method".into()]),
            )
        })
        .collect();
    assert_eq!(
        [
            ("workflow.pass_scoped_listeners.completed", "onCompleted"),
            ("workflow.pass_scoped_listeners.guard", "guardAll"),
            ("workflow.pass_scoped_listeners.guard.go", "guardGo"),
            ("workflow.other.guard", "guardOther"),
            ("workflow.guard", "guardEveryWorkflow"),
        ]
        .map(|(event, method)| (Value::from(event), Value::from(method)))
        .to_vec(),
        listeners
    );
}

#[test]
fn testTheGuardExpressionsAreCompiled() {
    let mut container = create_container(PhpArray::new());
    register(&mut container, &name("PassGuardedWorkflow"));
    for id in [
        "security.token_storage",
        "security.authorization_checker",
        "security.authentication.trust_resolver",
        "security.role_hierarchy",
    ] {
        container.register(id, None).unwrap().set_synthetic(true);
    }
    compile(&mut container);

    assert_eq!(
        php_array![php_array![
            "expressions" => php_array!["subject.ready"],
            "variables" => php_array![
                "subject", "auth_checker", "trust_resolver", "validator", "token", "user",
                "role_names",
            ],
            "source" => "the guards of the \"pass_guarded\" workflow",
        ]],
        definition(&container, "workflow.security.expression_language")
            .tag("expression_language.compiled")
    );
}

/// `[$name => ['supports' => [\stdClass::class], ...]]`.
fn configured_workflow(name: &str) -> PhpArray {
    php_array![name => php_array![
        "supports" => php_array!["stdClass"],
        "places" => php_array!["a", "b"],
        "transitions" => php_array!["go" => php_array!["from" => "a", "to" => "b"]],
    ]]
}

#[test]
fn testAttributeAndConfiguredWorkflowsCoexist() {
    let mut container = create_container(configured_workflow("article"));
    register(&mut container, TASK_WORKFLOW);
    compile(&mut container);

    assert!(container.has_definition("state_machine.article"));
    assert!(container.has_definition("state_machine.task"));
    assert_eq!(
        2,
        definition(&container, "workflow.registry")
            .method_calls()
            .len()
    );
}

#[test]
fn testTheNameOfTheWorkflowMustBeUnique() {
    let mut container = create_container(configured_workflow("task"));
    register(&mut container, TASK_WORKFLOW);

    assert_compile_fails(
        container,
        LOGIC_EXCEPTION,
        "The workflow \"task\" defined by \"Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\TaskWorkflow\" is already defined by the \"state_machine.task\" service.",
    );
}

#[test]
fn testTwoClassesCannotDefineTheSameWorkflow() {
    let mut container = create_container(PhpArray::new());
    register(&mut container, TASK_WORKFLOW);
    register(&mut container, &name("PassOtherTaskWorkflow"));

    assert_compile_fails(
        container,
        LOGIC_EXCEPTION,
        "The workflow \"task\" defined by \"Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\PassOtherTaskWorkflow\" is already defined by the \"Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\TaskWorkflow\" service.",
    );
}

#[test]
fn testTheDefinitionIsValidatedLikeTheConfiguration() {
    let mut container = create_container(PhpArray::new());
    register(&mut container, &name("PassInvalidEventsWorkflow"));

    assert_compile_fails(
        container,
        LOGIC_EXCEPTION,
        "The workflow defined by \"Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\PassInvalidEventsWorkflow\" is invalid: Invalid configuration for path \"workflows.pass_invalid_events.events_to_dispatch\": The \"workflow.guard\" event cannot be disabled in \"events_to_dispatch\": it is always dispatched.",
    );
}

#[test]
fn testAStateMachineCannotHaveSeveralInitialPlaces() {
    let mut container = create_container(PhpArray::new());
    register(
        &mut container,
        &name("PassSeveralInitialPlacesStateMachine"),
    );

    assert_compile_fails(
        container,
        "Symfony\\Component\\Workflow\\Exception\\InvalidDefinitionException",
        "The state machine \"pass_several_initial_places\" cannot store many places. But the definition has 2 initial places. Only one is supported.",
    );
}

#[test]
fn testWorkflowsMustBeEnabled() {
    let mut container = create_container(php_array!["enabled" => false]);
    register(&mut container, TASK_WORKFLOW);

    assert_compile_fails(
        container,
        LOGIC_EXCEPTION,
        "The \"Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\TaskWorkflow\" service uses the \"#[Symfony\\Component\\Workflow\\Attribute\\AsWorkflow]\" attribute but workflows are disabled; enable them in the \"workflow\" configuration.",
    );
}

#[test]
fn testListenersMustDefineTheWorkflowOutsideOfAWorkflowClass() {
    let mut container = create_container(PhpArray::new());
    register(&mut container, &name("PassOrphanListener"));

    assert_compile_fails(
        container,
        LOGIC_EXCEPTION,
        "The \"guard()\" listener of the \"Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\PassOrphanListener\" service listens to a transition or a place without defining the \"workflow\" argument of its attribute; set it, or move the listener to a class using the \"#[Symfony\\Component\\Workflow\\Attribute\\AsWorkflow]\" attribute.",
    );
}

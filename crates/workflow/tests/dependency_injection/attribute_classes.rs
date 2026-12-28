//! The classes of the tests with workflow attributes, declared to a class
//! registry: the helpers, and the fixtures `Tests/Fixtures/AttributeWorkflow`.
//!
//! Upstream: symfony/workflow Tests/Fixtures/AttributeWorkflow/Task.php Tests/Fixtures/AttributeWorkflow/TaskConsumer.php Tests/Fixtures/AttributeWorkflow/TaskStep.php Tests/Fixtures/AttributeWorkflow/TaskWorkflow.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_workflow::attribute::{AsWorkflow, Place, Transition};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, MethodMetadata, ParameterMetadata,
};

use super::places::{enum_metadata, string_cases};

pub const TASK: &str = "Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\Task";
pub const TASK_STEP: &str =
    "Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\TaskStep";
pub const TASK_WORKFLOW: &str =
    "Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\TaskWorkflow";
pub const WORKFLOW_TRAIT: &str = "Symfony\\Component\\Workflow\\WorkflowTrait";
pub const AS_GUARD_LISTENER: &str = "Symfony\\Component\\Workflow\\Attribute\\AsGuardListener";
const AS_TRANSITION_LISTENER: &str =
    "Symfony\\Component\\Workflow\\Attribute\\AsTransitionListener";

/// `#[$class(...$arguments)]`.
pub fn attribute(class: &str, arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: class.to_owned(),
        arguments,
    }
}

/// `#[AsWorkflow(...$arguments)] class $class`.
pub fn workflow_class(class: &str, arguments: PhpArray) -> ClassMetadata {
    let mut metadata = ClassMetadata::class(class);
    metadata.attributes = vec![attribute(AsWorkflow::CLASS, arguments)];
    metadata
}

/// `#[Transition(from: $from, to: $to)]`.
pub fn transition(from: impl Into<Value>, to: impl Into<Value>) -> AttributeMetadata {
    attribute(
        Transition::CLASS,
        php_array!["from" => from.into(), "to" => to.into()],
    )
}

/// The class with the constant `$name = $value` and its attributes.
pub fn with_constant(
    class: ClassMetadata,
    name: &str,
    value: &str,
    attributes: Vec<AttributeMetadata>,
) -> ClassMetadata {
    attributes.into_iter().fold(
        class.with_constant(name, Value::from(value)),
        |class, attribute| class.with_constant_attribute(name, attribute),
    )
}

/// `#[Transition(from: 'a', to: 'b')] public const GO = 'go';`.
pub fn with_go(class: ClassMetadata) -> ClassMetadata {
    with_constant(class, "GO", "go", vec![transition("a", "b")])
}

/// The class with `#[$attribute(...$arguments)] public function
/// $name(GuardEvent $event): void`.
pub fn with_listener(
    class: ClassMetadata,
    name: &str,
    event: &str,
    listener: AttributeMetadata,
) -> ClassMetadata {
    let mut method = MethodMetadata::public(name)
        .with_parameters(vec![ParameterMetadata::new("event", Some(event))])
        .with_return_type("void");
    method.attributes = vec![listener];
    class.with_method(method)
}

/// `TaskStep::cases()`.
pub fn task_steps() -> Vec<EnumCase> {
    string_cases(
        TASK_STEP,
        &[
            ("New", "new"),
            ("Processing", "processing"),
            ("Done", "done"),
            ("Failed", "failed"),
        ],
    )
}

/// `TaskStep::$name`.
pub fn task_step(name: &str) -> Value {
    task_steps()
        .into_iter()
        .find(|case| case.name() == name)
        .map(|case| Value::Object(case.object()))
        .unwrap()
}

/// `enum TaskStep: string`.
pub fn task_step_metadata() -> ClassMetadata {
    let place = |metadata: PhpArray| attribute(Place::CLASS, php_array!["metadata" => metadata]);
    enum_metadata(TASK_STEP, task_steps())
        .with_constant_attribute("New", place(php_array!["label" => "New"]))
        .with_constant_attribute(
            "Processing",
            place(php_array!["label" => "Processing", "bg_color" => "#eee"]),
        )
}

/// `class TaskWorkflow`, without a constructor.
pub fn task_workflow_metadata() -> ClassMetadata {
    const EVENTS: &str = "Symfony\\Component\\Workflow\\Event\\";
    let step = |from: &str, to: &str| transition(task_step(from), task_step(to));
    let class = workflow_class(
        TASK_WORKFLOW,
        php_array![
            "supports" => TASK,
            "markingProperty" => "step",
            "metadata" => php_array!["title" => "Task"],
        ],
    );
    let class = with_constant(class, "START", "start", vec![step("New", "Processing")]);
    let class = with_constant(
        class,
        "FINISH",
        "finish",
        vec![step("Processing", "Done"), step("Failed", "Done")],
    );
    let class = with_constant(class, "FAIL", "fail", vec![step("Processing", "Failed")]);
    let class = with_listener(
        class,
        "guardStart",
        &format!("{EVENTS}GuardEvent"),
        attribute(AS_GUARD_LISTENER, php_array!["transition" => "start"]),
    );
    let mut class = with_listener(
        class,
        "onStart",
        &format!("{EVENTS}TransitionEvent"),
        attribute(AS_TRANSITION_LISTENER, php_array!["transition" => "start"]),
    );
    class.traits = vec![WORKFLOW_TRAIT.to_owned()];
    class
}

//! Port of Tests/WorkflowBundleTest.php.
//!
//! `Task` is a PHP object with the typed property `step`; `TaskConsumer`
//! and `TaskWorkflow` are Rust types that the class registry constructs.
//!
//! Upstream: symfony/workflow Tests/WorkflowBundleTest.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::bundle::WorkflowBundle;
use php2rs_rustfony_workflow::data_collector::WorkflowDataCollector;
use php2rs_rustfony_workflow::dependency_injection::services::register_classes;
use php2rs_rustfony_workflow::dependency_injection::workflow_services::{
    listening_workflow_class_value, registry_of, workflow_class_of, workflow_of,
};
use php2rs_rustfony_workflow::event::{GuardEvent, TransitionEvent};
use php2rs_rustfony_workflow::metadata::MetadataSubject;
use php2rs_rustfony_workflow::{
    InjectedWorkflow, Marking, Registry, Workflow, WorkflowInterface, WorkflowTrait,
};
use symfony_bundle_test::{
    TestKernel, VarDir, assert_instance_of, get, public_aliases, registry as bundle_registry,
};
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::bundle_support::Service;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_expression_language::application_constants;

use crate::dependency_injection::attribute_classes::{
    TASK, TASK_STEP, TASK_WORKFLOW, attribute, task_step, task_step_metadata, task_steps,
    task_workflow_metadata,
};
use crate::fixtures::{TestObject, no_methods};

const TASK_CONSUMER: &str =
    "Symfony\\Component\\Workflow\\Tests\\Fixtures\\AttributeWorkflow\\TaskConsumer";

const START: &str = "start";
const FINISH: &str = "finish";
const FAIL: &str = "fail";

static TASK_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(TASK)
        .property(PropertyInfo::new("step").typed(TASK_STEP))
        .property(PropertyInfo::new("blocked").typed("bool"))
        .property(PropertyInfo::new("context").typed("array"))
});

/// `new Task()`.
fn new_task() -> Arc<TestObject> {
    let task = TestObject::object(&TASK_CLASS, no_methods);
    task.set("step", task_step("New"));
    task.set("blocked", Value::Bool(false));
    task.set("context", Value::Array(PhpArray::new()));
    task
}

fn object(task: &Arc<TestObject>) -> Object {
    Arc::clone(task) as Object
}

/// `final class TaskWorkflow`.
#[derive(Debug, Default)]
struct TaskWorkflow(InjectedWorkflow);

impl WorkflowTrait for TaskWorkflow {
    fn workflow_class(&self) -> &'static str {
        TASK_WORKFLOW
    }

    fn injected_workflow(&self) -> &InjectedWorkflow {
        &self.0
    }
}

impl TaskWorkflow {
    /// `start($task)`.
    fn start(&self, task: &Object) -> php2rs_rustfony_workflow::Result<Marking> {
        self.apply(task, START, php_array!["started_by" => "start()"])
    }

    /// `guardStart($event)`.
    fn guard_start(event: &mut GuardEvent) {
        let blocked = event
            .get_subject()
            .downcast_ref::<TestObject>()
            .is_some_and(|task| task.get("blocked").is_truthy());
        if blocked {
            event.set_blocked(true, Some("The task is blocked."));
        }
    }

    /// `onStart($event)`.
    fn on_start(event: &TransitionEvent) {
        if let Some(task) = event.get_subject().downcast_ref::<TestObject>() {
            task.set("context", Value::Array(event.get_context().clone()));
        }
    }
}

impl Callable for TaskWorkflow {
    fn class(&self) -> &'static str {
        TASK_WORKFLOW
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "guardStart" => Self::guard_start(event.downcast_mut().unwrap()),
            "onStart" => Self::on_start(event.downcast_mut::<TransitionEvent>().unwrap()),
            _ => return Err(UndefinedMethod::error(TASK_WORKFLOW, method)),
        }
        Ok(())
    }
}

/// `final class TaskConsumer`.
struct TaskConsumer {
    task_workflow: Arc<TaskWorkflow>,
    workflow_value: Value,
    workflow: Arc<dyn WorkflowInterface>,
}

/// `new TaskConsumer($taskWorkflow, $workflow)`.
#[expect(clippy::unnecessary_wraps, reason = "a constructor of the registry")]
fn new_task_consumer(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let mut arguments = arguments.values().cloned();
    let task_workflow = workflow_class_of(&arguments.next().unwrap()).unwrap();
    let workflow_value = arguments.next().unwrap();
    let workflow = workflow_of(&workflow_value).unwrap();
    Ok(Service::new(
        TASK_CONSUMER,
        TaskConsumer {
            task_workflow,
            workflow_value,
            workflow,
        },
    )
    .into_value())
}

/// The classes of the kernels.
fn registry() -> Arc<ClassRegistry> {
    bundle_registry(|registry| {
        register_classes(registry);
        php2rs_rustfony_workflow::data_collector::services::register_classes(registry);
        registry.add_class(ClassMetadata::class(
            "Symfony\\Component\\Console\\Command\\Command",
        ));
        registry.add_class(ClassMetadata::class("stdClass"));
        registry.add_class(ClassMetadata::class(TASK));
        registry.add_class(task_step_metadata());
        registry.add_class(task_workflow_metadata().with_constructor(|_| {
            Ok(listening_workflow_class_value(Arc::new(
                TaskWorkflow::default(),
            )))
        }));
        let mut workflow = ParameterMetadata::new(
            "workflow",
            Some("Symfony\\Component\\Workflow\\WorkflowInterface"),
        );
        workflow.attributes = vec![attribute(
            "Symfony\\Component\\DependencyInjection\\Attribute\\Target",
            php_array!["task"],
        )];
        registry.add_class(
            ClassMetadata::class(TASK_CONSUMER)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                    ParameterMetadata::new("taskWorkflow", Some(TASK_WORKFLOW)),
                    workflow,
                ]))
                .with_constructor(new_task_consumer),
        );
    })
}

/// `new TestWorkflowKernel($env, $debug, $this->varDir)`. The fixtures of
/// `services->load()` are registered one by one.
fn kernel(profiler: bool) -> TestKernel {
    application_constants::define(|constants| {
        constants.define_enum(TASK_STEP, task_steps());
    });
    TestKernel::new(
        "Symfony\\Component\\Workflow\\Tests\\TestWorkflowKernel",
        &registry(),
        || [Arc::new(WorkflowBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        container.extension(
            "workflow",
            php_array!["article" => php_array![
                "type" => "workflow",
                "supports" => php_array!["stdClass"],
                "places" => php_array!["draft", "published"],
                "transitions" => php_array![
                    "publish" => php_array!["from" => "draft", "to" => "published"],
                ],
            ]],
            false,
        )?;
        {
            let services = container.services()?;
            for class in [TASK_CONSUMER, TASK_WORKFLOW] {
                let _ = services
                    .set(Some(class), None)?
                    .autowire(true)?
                    .autoconfigure(true)?;
            }
            if profiler {
                let _ = services.set(Some("profiler"), Some("stdClass"))?;
            }
        }
        if profiler {
            public_aliases(
                container,
                &[("test.data_collector", "data_collector.workflow")],
            )?;
        }
        public_aliases(
            container,
            &[
                ("test.workflow.article", "workflow.article"),
                ("test.workflow.registry", "workflow.registry"),
                ("test.workflow.task_consumer", TASK_CONSUMER),
                (
                    "test.workflow.dump_command",
                    "console.command.workflow_dump",
                ),
            ],
        )
    })
}

/// `array_values($definition->getPlaces())`.
fn places(workflow: &dyn WorkflowInterface) -> Vec<String> {
    workflow
        .get_definition()
        .get_places()
        .values()
        .map(|place| place.as_string().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn testWorkflowsAreRegistered() {
    let var_dir = Arc::new(VarDir::new());
    let kernel = kernel(false).in_dir(&var_dir).boot();

    let value = get(&kernel, "test.workflow.article");
    let workflow = workflow_of(&value).unwrap();
    assert_eq!("article", workflow.get_name());
    assert_eq!(vec!["draft", "published"], places(workflow.as_ref()));

    let registry = get(&kernel, "test.workflow.registry");
    assert_instance_of(Registry::CLASS, &registry);
    let subject = Value::new_object(php2rs_compatibility_tools::value::object::StdClass::default());
    let all = registry_of(&registry)
        .unwrap()
        .all(subject.as_object().unwrap())
        .unwrap();
    assert_eq!(1, all.len());
    assert!(Arc::ptr_eq(&workflow, &all[0]));
}

#[test]
fn testWorkflowsAreDefinedWithAttributes() {
    let var_dir = Arc::new(VarDir::new());
    let kernel = kernel(false).in_dir(&var_dir).boot();

    let value = get(&kernel, "test.workflow.task_consumer");
    let consumer = Service::<TaskConsumer>::of(&value).unwrap();
    let task_workflow = consumer.task_workflow.as_ref();
    assert_instance_of(Workflow::STATE_MACHINE_CLASS, &consumer.workflow_value);
    assert_eq!("task", task_workflow.get_name());
    assert!(Arc::ptr_eq(
        consumer.workflow.get_definition(),
        task_workflow.get_definition()
    ));
    assert_eq!(
        vec!["new", "processing", "done", "failed"],
        places(task_workflow)
    );
    assert_eq!(
        ["new"].as_slice(),
        task_workflow.get_definition().get_initial_places()
    );
    let metadata = task_workflow.get_metadata_store();
    assert_eq!(
        Value::from("Task"),
        metadata.get_metadata("title", MetadataSubject::Workflow)
    );
    assert_eq!(
        Value::from("Processing"),
        metadata.get_metadata("label", MetadataSubject::Place("processing"))
    );

    let task = new_task();
    assert!(task_workflow.can(&object(&task), START).unwrap());
    task_workflow.start(&object(&task)).unwrap();
    assert_eq!(task_step("Processing"), task.get("step"));
    assert_eq!(
        Value::Array(php_array!["started_by" => "start()"]),
        task.get("context"),
        "The transition listener of the class is registered"
    );
    assert!(task_workflow.can(&object(&task), FINISH).unwrap());
    assert!(task_workflow.can(&object(&task), FAIL).unwrap());

    let blocked_task = new_task();
    blocked_task.set("blocked", Value::Bool(true));
    assert!(
        !task_workflow.can(&object(&blocked_task), START).unwrap(),
        "The guard listener of the class is registered"
    );

    let registry = registry_of(&get(&kernel, "test.workflow.registry")).unwrap();
    let all = registry.all(&object(&task)).unwrap();
    assert_eq!(1, all.len());
    assert!(Arc::ptr_eq(&consumer.workflow, &all[0]));

    let command = SharedCommand::from_value(&get(&kernel, "test.workflow.dump_command")).unwrap();
    let mut tester = CommandTester::new(command);
    assert_eq!(
        0,
        tester
            .execute(php_array!["name" => "task"], ExecuteOptions::default())
            .unwrap()
    );
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("digraph workflow"), "{display}");
    assert_eq!(2, display.matches("label=\"finish\"").count());
}

#[test]
fn testTheDataCollectorIsRegisteredWhenTheProfilerIsEnabled() {
    let var_dir = Arc::new(VarDir::new());
    let kernel = kernel(true).in_dir(&var_dir).without_debug().boot();

    assert_instance_of(
        WorkflowDataCollector::CLASS,
        &get(&kernel, "test.data_collector"),
    );
}

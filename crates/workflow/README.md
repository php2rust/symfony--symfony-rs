<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Workflow

Private workspace crate: a port of `symfony/workflow` v8.2.2 (`265efe2e`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_workflow::{Definition, InitialPlaces, Transition, Workflow, WorkflowInterface as _};

let definition = Definition::new(
    ["draft", "published"],
    [Arc::new(Transition::new("publish", ["draft"], ["published"]).unwrap())],
    InitialPlaces::None,
    None,
)
.unwrap();
let workflow = Workflow::new(Arc::new(definition), None, None, "post", None).unwrap();
assert_eq!("post", workflow.get_name());
```

The subject is a PHP object (`php2rs_compatibility_tools::value::Object`): `MethodMarkingStore`
reads and writes it as PHP code would (a public getter and setter, or a
public property; typed properties and backed enums). A workflow is an
`Arc` (`Workflow::new` and `Workflow::state_machine`), so its events and
exceptions give back the same workflow. Transitions are `Arc`s too:
metadata is kept by transition identity, as upstream's
`SplObjectStorage`. Both constructors give a `Result`: a workflow type
with a name of its own refuses another one.

| Contract | Source | Evidence |
|---|---|---|
| `Arc` (place and weight), `Transition` (places or arcs; the `\TypeError` for another value), `Definition` (places, initial places, transitions), `DefinitionBuilder` | `Arc.php`, `Transition.php`, `Definition.php`, `DefinitionBuilder.php` | ArcTest, TransitionTest, DefinitionTest, DefinitionBuilderTest |
| `Marking` (token counts, the guard texts) | `Marking.php` | MarkingTest |
| `Workflow` and `StateMachine`: `getMarking()`, `can()`, `buildTransitionBlockerList()`, `apply()` (leave, transition, enter, entered, completed and announce events, `events_to_dispatch` and the context keys that turn them off), `getEnabledTransitions()`, weighted arcs | `Workflow.php`, `StateMachine.php` | WorkflowTest, StateMachineTest |
| The events and their names (`EventNameTrait`), `GuardEvent` with its blockers, `TransitionBlocker`, `TransitionBlockerList` | `Event/*.php`, `TransitionBlocker*.php` | EventNameTraitTest, WorkflowTest |
| The exceptions as one error with a class (`LogicException`, `InvalidArgumentException`, `InvalidDefinitionException`, `NotEnabledTransitionException`, `UndefinedTransitionException`, PHP's `\InvalidArgumentException` and `\TypeError`) | `Exception/*.php` | the tests above |
| `MethodMarkingStore` (single and multiple state, backed enums through a constants registry, uninitialized typed properties) | `MarkingStore/MethodMarkingStore.php` | MethodMarkingStoreTest, PropertiesMarkingStoreTest |
| `InMemoryMetadataStore`, `getMetadata()` | `Metadata/*.php` | InMemoryMetadataStoreTest |
| `Registry`, `InstanceOfSupportStrategy` (a closure is a strategy too) | `Registry.php`, `SupportStrategy/*.php` | RegistryTest, InstanceOfSupportStrategyTest |
| `WorkflowValidator`, `StateMachineValidator` | `Validator/*.php` | WorkflowValidatorTest, StateMachineValidatorTest |
| `AuditTrailListener` (an event subscriber with a PSR-3 logger) | `EventListener/AuditTrailListener.php` | AuditTrailListenerTest |
| `GraphvizDumper`, `StateMachineGraphvizDumper` (node ids by `hash('sha1')`, `addslashes()`, `htmlspecialchars()` with `ENT_XML1`, metadata as `json_encode()`, the listeners as metadata), `MermaidDumper`, `PlantUmlDumper` | `Dumper/*.php` | GraphvizDumperTest, StateMachineGraphvizDumperTest, MermaidDumperTest, PlantUmlDumperTest (assertions recorded from the upstream tests: `scripts/record.sh workflow-dumpers`) |
| `GuardListener` with `GuardExpression` and the workflow `ExpressionLanguage` (`is_granted()`, `is_valid()`) on security-core's expression language, the token, the user and the reachable role names (feature `security`). The `validator` variable is a `GuardValidatorObject`: what `is_valid()` needs of a validator (`count($validator->validate(...))`) | `EventListener/GuardListener.php`, `EventListener/ExpressionLanguage.php`, `EventListener/GuardExpression.php` | GuardListenerTest |
| The listener attributes (`#[AsGuardListener]` and the others) as `AsListener` with a `Kind` | `Attribute/*.php` | AsListenerTest |
| `#[AsWorkflow]`, `#[Place]` and `#[Transition]` with their metadata, read from a class's constants by `AttributeReader` (feature `dependency-injection`) into the configuration of a workflow: places of constants and of a backed enum, transitions, listeners, the initial marking; upstream's messages | `Attribute/AsWorkflow.php`, `Attribute/Place.php`, `Attribute/Transition.php`, `Attribute/BuildMetadataTrait.php`, `DependencyInjection/AttributeReader.php` | AsWorkflowTest, PlaceTest, AttributeReaderTest |
| `WorkflowTrait` (a class of the application that is a workflow: it passes each call to the workflow that the container sets) and `WorkflowType` | `WorkflowTrait.php`, `WorkflowType.php` | WorkflowTraitTest |
| A workflow, its definition, its metadata store, the registry and the workflow events, called by name on PHP values: a listener service that is a PHP object can block a transition (`setBlocked()`, `addTransitionBlocker()`), change the context and stop the event (`tests/data/objects_by_name.json`, recorded by `scripts/record.sh objects-by-name`) | `Workflow.php`, `Registry.php`, `Event/*.php` | 11 recorded cases, `tests/objects_by_name.rs` |
| `TraceableWorkflow` (each call timed with a `Stopwatch`; a call records its arguments, the marking before `apply()`, and what was returned or the class and message of what was thrown), `ListenerExtractor` (the listener titles; `file` is always `null`, as listeners are Rust code) | `Debug/*.php` | TraceableWorkflowTest, ListenerExtractorTest |
| `WorkflowDataCollector` (the Mermaid dump, the calls cloned with the collector's casters, the listeners; feature `data-collector`) | `DataCollector/WorkflowDataCollector.php` | WorkflowDataCollectorTest |
| `workflow:dump` (`WorkflowDumpCommand`; the workflows are a list of names and factories; feature `console`) | `Command/WorkflowDumpCommand.php` | WorkflowDumpCommandTest |
| `WorkflowGuardListenerPass`, `WorkflowValidatorPass` (`new $validatorClass()` is the class registry's constructor), `WorkflowDebugPass`, and the run-time constructors of `Arc`, `Transition`, `Definition`, `InMemoryMetadataStore` (over an `SplObjectStorage`) and the validators (feature `dependency-injection`) | `DependencyInjection/*.php` | WorkflowGuardListenerPassTest, WorkflowValidatorPassTest, FrameworkBundle's `testWorkflows` and `testWorkflowAreValidated` |
| `WorkflowBundle` with its `Resources/config/*.php` (feature `dependency-injection`, module `bundle`): the `workflow` configuration, workflows from `#[AsWorkflow]` classes (`WorkflowAttributePass`), the definitions, guards, marking stores and metadata stores (`WorkflowServiceRegistrar`) | `WorkflowBundle.php`, `DependencyInjection/WorkflowAttributePass.php`, `DependencyInjection/WorkflowServiceRegistrar.php` | WorkflowBundleTest, WorkflowBundleExtensionTest, ConfigurationTest, WorkflowAttributePassTest, WorkflowServiceRegistrarTest |

All 255 upstream tests are ported.

## Differences from PHP

- A type with `WorkflowTrait` is always a `WorkflowInterface`. A call
  before its workflow is set stops the program (a panic), where PHP
  throws an `\Error`.
- An application's own attribute class that extends `Place` or
  `Transition` is read through its registered constructor.

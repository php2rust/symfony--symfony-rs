//! Port of Tests/DependencyInjection/AttributeReaderTest.php.
//!
//! The classes and enums of the test are declared to a class registry,
//! with the attributes of their constants and cases.
//!
//! Upstream: symfony/workflow Tests/DependencyInjection/AttributeReaderTest.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::WorkflowType;
use php2rs_rustfony_workflow::attribute::{AsWorkflow, Place, Transition};
use php2rs_rustfony_workflow::dependency_injection::AttributeReader;
use php2rs_rustfony_workflow::dependency_injection::attribute_reader::{
    as_workflow_of, place_value, transition_value,
};
use php2rs_rustfony_workflow::dependency_injection::services::{ArcObject, register_classes};
use rstest::rstest;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry,
};

const NS: &str = "Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\";

fn class_name(class: &str) -> String {
    format!("{NS}{class}")
}

/// `enum $class: string|int { case ...; }` with these cases.
fn declare_enum(class: &str, cases: &[(&str, Value)]) -> ClassMetadata {
    let class = class_name(class);
    let cases: Vec<_> = cases
        .iter()
        .map(|(name, value)| ((*name).to_owned(), Some(value.clone())))
        .collect();
    let mut metadata = ClassMetadata::class(&class);
    metadata.kind = ClassKind::Enum;
    for case in EnumCase::declare(&class, &cases) {
        let name = case.name().to_owned();
        metadata = metadata.with_constant(&name, Value::Object(case.object()));
    }
    metadata
}

const TASK_STEP: [(&str, &str); 5] = [
    ("New", "new"),
    ("Processing", "processing"),
    ("Done", "done"),
    ("Failed", "failed"),
    ("Archived", "archived"),
];
const ARTICLE_STATUS: [(&str, &str); 3] = [
    ("Draft", "draft"),
    ("Published", "published"),
    ("Archived", "archived"),
];

fn string_enum(class: &str, cases: &[(&str, &str)]) -> ClassMetadata {
    let cases: Vec<_> = cases.iter().map(|&(n, v)| (n, Value::from(v))).collect();
    declare_enum(class, &cases)
}

/// `TaskStep::$name`.
fn task(name: &str) -> Value {
    case("TaskStep", &TASK_STEP, name)
}

/// `ArticleStatus::$name`.
fn article(name: &str) -> Value {
    case("ArticleStatus", &ARTICLE_STATUS, name)
}

fn case(class: &str, cases: &[(&str, &str)], name: &str) -> Value {
    string_enum(class, cases)
        .constants
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap()
        .1
}

fn attribute(class: &str, arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: class.to_owned(),
        arguments,
    }
}

fn place(arguments: PhpArray) -> AttributeMetadata {
    attribute(Place::CLASS, arguments)
}

/// `#[Transition(from: $from, to: $to)]`.
fn transition(from: impl Into<Value>, to: impl Into<Value>) -> AttributeMetadata {
    attribute(
        Transition::CLASS,
        php_array!["from" => from.into(), "to" => to.into()],
    )
}

/// The attribute with one more named argument.
fn with(
    mut attribute: AttributeMetadata,
    name: &str,
    value: impl Into<Value>,
) -> AttributeMetadata {
    attribute.arguments.insert(name, value.into());
    attribute
}

/// `#[AsWorkflow(...$arguments)] class $class`.
fn workflow_with(class: &str, arguments: PhpArray) -> ClassMetadata {
    let mut metadata = ClassMetadata::class(&class_name(class));
    metadata.attributes = vec![attribute(AsWorkflow::CLASS, arguments)];
    metadata
}

/// `#[AsWorkflow(supports: \stdClass::class)] class $class`.
fn workflow(class: &str) -> ClassMetadata {
    workflow_with(class, php_array!["supports" => "stdClass"])
}

/// A constant with its attributes.
trait WithConstant: Sized {
    fn constant(
        self,
        name: &str,
        value: impl Into<Value>,
        attributes: Vec<AttributeMetadata>,
    ) -> Self;

    /// `#[Transition(from: 'a', to: 'b')] public const GO = 'go';`.
    fn go(self) -> Self {
        self.constant("GO", "go", vec![transition("a", "b")])
    }
}

impl WithConstant for ClassMetadata {
    fn constant(
        self,
        name: &str,
        value: impl Into<Value>,
        attributes: Vec<AttributeMetadata>,
    ) -> Self {
        attributes.into_iter().fold(
            self.with_constant(name, value.into()),
            |class, attribute| class.with_constant_attribute(name, attribute),
        )
    }
}

/// `array_filter(['label' => $label, ...])` over the arguments given.
fn filtered(arguments: &PhpArray, names: &[(&str, &str)]) -> PhpArray {
    names
        .iter()
        .filter_map(|(argument, key)| {
            let value = arguments.get(&Key::from(*argument))?;
            value.is_truthy().then(|| (Key::from(*key), value.clone()))
        })
        .collect()
}

/// `class ColoredPlace extends Place`.
fn colored_place() -> ClassMetadata {
    let class = class_name("ColoredPlace");
    ClassMetadata::class(&class)
        .with_parent(Place::CLASS)
        .with_constructor(move |arguments| {
            let metadata = filtered(arguments, &[("label", "label"), ("bgColor", "bg_color")]);
            let initial = arguments
                .get(&Key::from("initial"))
                .is_some_and(Value::is_truthy);
            Ok(place_value(
                &class,
                Place::new(None, metadata, initial).unwrap(),
            ))
        })
}

/// `class AsyncTransition extends Transition`.
fn async_transition() -> ClassMetadata {
    let class = class_name("AsyncTransition");
    ClassMetadata::class(&class)
        .with_parent(Transition::CLASS)
        .with_constructor(move |arguments| {
            let argument = |name: &str| arguments.get(&Key::from(name)).cloned();
            let mut metadata = filtered(arguments, &[("label", "label")]);
            metadata.insert("async", argument("async").unwrap_or(Value::Bool(true)));
            let transition = Transition::new(
                argument("from").unwrap(),
                argument("to").unwrap(),
                None,
                None,
                metadata,
            );
            Ok(transition_value(&class, transition.unwrap()))
        })
}

/// The enums of the test.
fn enums() -> Vec<ClassMetadata> {
    vec![
        string_enum("TaskStep", &TASK_STEP)
            .with_constant_attribute(
                "New",
                place(php_array!["metadata" => php_array!["label" => "New"]]),
            )
            .with_constant_attribute(
                "Processing",
                place(php_array![
                    "metadata" => php_array!["label" => "Processing", "bg_color" => "#eee"],
                ]),
            ),
        string_enum("ArticleStatus", &ARTICLE_STATUS)
            .with_constant_attribute("Draft", place(php_array!["initial" => true])),
        declare_enum("IntStep", &[("One", Value::Int(1))]),
        string_enum("ArticleStep", &[("Published", "published")]).with_constant_attribute(
            "Published",
            place(php_array![
                "Visible by everyone",
                php_array!["label" => "Published"],
            ]),
        ),
        string_enum("ExtendedStep", &[("Reviewed", "reviewed")]).with_constant_attribute(
            "Reviewed",
            attribute(
                &class_name("ColoredPlace"),
                php_array!["label" => "Reviewed", "initial" => true],
            ),
        ),
        string_enum("SeveralPlaceAttributesStep", &[("Start", "start")])
            .with_constant_attribute("Start", place(php_array!["initial" => true]))
            .with_constant_attribute(
                "Start",
                attribute(&class_name("ColoredPlace"), php_array!["label" => "Start"]),
            ),
    ]
}

/// The workflow classes with a valid definition.
#[expect(clippy::too_many_lines, reason = "one entry per fixture class")]
fn workflows() -> Vec<ClassMetadata> {
    let article_step = case("ArticleStep", &[("Published", "published")], "Published");
    let extended_step = case("ExtendedStep", &[("Reviewed", "reviewed")], "Reviewed");
    let arc = Value::new_object(ArcObject(
        php2rs_rustfony_workflow::Arc::new("done", 2).unwrap(),
    ));
    let async_transition = class_name("AsyncTransition");
    vec![
        workflow("TaskWorkflow")
            .constant("START", "start", vec![transition("new", "processing")])
            .constant("FINISH", "finish", vec![transition("processing", "done")]),
        workflow("PullRequestStateMachine").go(),
        workflow("OrderV2Workflow").go(),
        workflow("HTMLPageWorkflow").go(),
        workflow("Reviewing").go(),
        workflow_with(
            "NamedWorkflow",
            php_array! { 0 => "explicit.name", "supports" => "stdClass" },
        )
        .go(),
        workflow_with(
            "FullWorkflow",
            php_array![
                "name" => "full",
                "type" => WorkflowType::Workflow.to_value(),
                "supports" => php_array!["stdClass", "Countable"],
                "initialMarking" => php_array![task("New"), "extra"],
                "markingProperty" => "step",
                "metadata" => php_array!["title" => "Full"],
                "auditTrail" => true,
                "eventsToDispatch" => php_array!["!workflow.announce"],
                "definitionValidators" => php_array![DEFINITION_VALIDATOR],
            ],
        )
        .constant(
            "EXTRA",
            "extra",
            vec![place(
                php_array!["metadata" => php_array!["label" => "Extra"]],
            )],
        )
        .constant("ORPHAN", "orphan", vec![place(PhpArray::new())])
        .constant(
            "START",
            "start",
            vec![with(
                with(
                    transition(task("New"), task("Processing")),
                    "guard",
                    "is_granted(\"ROLE_USER\")",
                ),
                "metadata",
                php_array!["color" => "blue"],
            )],
        )
        .constant(
            "FINISH",
            "finish",
            vec![
                transition(task("Processing"), task("Done")),
                transition(task("Failed"), task("Done")),
            ],
        )
        .constant(
            "MERGE",
            "merge",
            vec![with(
                with(
                    transition(php_array![arc, "extra"], task("Archived")),
                    "guard",
                    "true",
                ),
                "metadata",
                php_array!["label" => "Merge"],
            )],
        ),
        workflow_with(
            "ServicesWorkflow",
            php_array![
                "supportStrategy" => "app.support_strategy",
                "markingStore" => "app.marking_store",
            ],
        )
        .go(),
        workflow_with(
            "EnumPlacesWorkflow",
            php_array!["supports" => "stdClass", "places" => class_name("TaskStep")],
        )
        .constant(
            "ARCHIVE",
            "archive",
            vec![transition(task("Done"), task("Archived"))],
        ),
        workflow("PlaceConstantsWorkflow")
            .constant("ARCHIVED", "archived", vec![place(PhpArray::new())])
            .constant(
                "DRAFT",
                "draft",
                vec![place(
                    php_array!["metadata" => php_array!["label" => "Draft"]],
                )],
            )
            .constant("PUBLISH", "publish", vec![transition("draft", "published")]),
        workflow_with(
            "ArticleWorkflow",
            php_array![
                "supports" => "stdClass",
                "description" => "Manages the articles",
                "metadata" => php_array!["title" => "Articles"],
            ],
        )
        .constant(
            "DRAFT",
            "draft",
            vec![place(
                php_array! { 0 => "Being written", "initial" => true },
            )],
        )
        .constant(
            "PUBLISH",
            "publish",
            vec![with(
                with(
                    transition("draft", article_step.clone()),
                    "description",
                    "Makes the article public",
                ),
                "guard",
                "true",
            )],
        )
        .constant(
            "ARCHIVE",
            "archive",
            vec![transition(article_step, "archived")],
        ),
        workflow("InitialCaseStateMachine")
            .constant(
                "ARCHIVE",
                "archive",
                vec![transition(article("Published"), article("Archived"))],
            )
            .constant(
                "PUBLISH",
                "publish",
                vec![transition(article("Draft"), article("Published"))],
            ),
        workflow("InitialConstantStateMachine")
            .constant(
                "PENDING",
                "pending",
                vec![place(php_array!["initial" => true])],
            )
            .constant("SUBMIT", "submit", vec![transition("new", "pending")]),
        workflow_with(
            "InitialPlacesWorkflow",
            php_array![
                "type" => WorkflowType::Workflow.to_value(),
                "supports" => "stdClass",
            ],
        )
        .constant(
            "REVIEW",
            "review",
            vec![place(php_array!["initial" => true])],
        )
        .constant(
            "PUBLISH",
            "publish",
            vec![transition(
                php_array![article("Draft"), "review"],
                article("Published"),
            )],
        ),
        workflow_with(
            "ExplicitInitialMarkingStateMachine",
            php_array![
                "supports" => "stdClass",
                "initialMarking" => article("Published"),
            ],
        )
        .constant(
            "PUBLISH",
            "publish",
            vec![transition(article("Draft"), article("Published"))],
        ),
        workflow("UnusedInitialCaseStateMachine").constant(
            "ARCHIVE",
            "archive",
            vec![transition(article("Published"), article("Archived"))],
        ),
        workflow("ExtendedAttributesWorkflow")
            .constant(
                "DRAFT",
                "draft",
                vec![attribute(
                    &class_name("ColoredPlace"),
                    php_array!["label" => "Draft", "bgColor" => "#eee"],
                )],
            )
            .constant(
                "PUBLISH",
                "publish",
                vec![
                    attribute(
                        &async_transition,
                        php_array!["from" => "draft", "to" => "published", "label" => "Publish"],
                    ),
                    attribute(
                        &async_transition,
                        php_array!["from" => extended_step, "to" => "published", "async" => false],
                    ),
                ],
            ),
    ]
}

/// The workflow classes that the reader refuses.
fn invalid_workflows() -> Vec<ClassMetadata> {
    let int_step = declare_enum("IntStep", &[("One", Value::Int(1))]).constants[0]
        .1
        .clone();
    let start = case("SeveralPlaceAttributesStep", &[("Start", "start")], "Start");
    vec![
        workflow("IntConstantWorkflow").constant("GO", 1, vec![transition("a", "b")]),
        workflow("InvalidArcWorkflow").constant("GO", "go", vec![transition("a", php_array![1])]),
        workflow("IntEnumWorkflow").constant("GO", "go", vec![transition(int_step, "b")]),
        workflow("JoinStateMachine").constant(
            "GO",
            "go",
            vec![transition(php_array!["a", "b"], "c")],
        ),
        workflow("SplitStateMachine").constant(
            "GO",
            "go",
            vec![transition("a", php_array!["b", "c"])],
        ),
        workflow_with(
            "EmptyNameWorkflow",
            php_array! { 0 => "", "supports" => "stdClass" },
        )
        .go(),
        workflow("DuplicatePlaceWorkflow")
            .constant("A", "a", vec![place(PhpArray::new())])
            .constant("B", "a", vec![place(PhpArray::new())])
            .go(),
        workflow("IntPlaceConstantWorkflow")
            .constant("ONE", 1, vec![place(PhpArray::new())])
            .go(),
        workflow_with(
            "PlacesFromClassWorkflow",
            php_array!["supports" => "stdClass", "places" => "stdClass"],
        )
        .go(),
        workflow_with(
            "PlaceNotInEnumWorkflow",
            php_array!["supports" => "stdClass", "places" => class_name("TaskStep")],
        )
        .constant("GO", "go", vec![transition(task("New"), "foreign")]),
        workflow("SeveralPlaceAttributesWorkflow")
            .constant(
                "START",
                "start",
                vec![
                    place(php_array!["initial" => true]),
                    attribute(&class_name("ColoredPlace"), php_array!["label" => "Start"]),
                ],
            )
            .constant("GO", "go", vec![transition("start", "end")]),
        workflow("SeveralPlaceAttributesOnCaseWorkflow").constant(
            "GO",
            "go",
            vec![transition(start, "end")],
        ),
    ]
}

const DEFINITION_VALIDATOR: &str =
    "Symfony\\Component\\Workflow\\Tests\\Fixtures\\DefinitionValidator";

/// `read($class)`.
fn read(class: &str) -> Result<PhpArray> {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    for class in [
        vec![colored_place(), async_transition()],
        enums(),
        workflows(),
        invalid_workflows(),
    ]
    .concat()
    {
        registry.add_class(class);
    }
    let class = registry.class(&class_name(class)).unwrap();
    let constructor = registry
        .class(AsWorkflow::CLASS)
        .unwrap()
        .constructor
        .clone()
        .unwrap();
    let attribute = constructor.call(&class.attributes[0].arguments)?;

    AttributeReader::new().read(
        &as_workflow_of(&attribute).unwrap(),
        &class,
        &registry,
        None,
    )
}

/// `$this->read($class)[$name]`.
fn read_workflow(class: &str, name: &str) -> PhpArray {
    read(class)
        .unwrap()
        .get(&Key::from(name))
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap()
}

/// `['name' => $name, 'metadata' => $metadata]`.
fn place_config(name: &str, metadata: PhpArray) -> PhpArray {
    php_array!["name" => name, "metadata" => metadata]
}

/// `['name' => $name, 'from' => [['place' => $from]], 'to' => [['place' => $to]], 'metadata' => $metadata]`.
fn transition_config(name: &str, from: &str, to: &str, metadata: PhpArray) -> PhpArray {
    php_array![
        "name" => name,
        "from" => php_array![php_array!["place" => from]],
        "to" => php_array![php_array!["place" => to]],
        "metadata" => metadata,
    ]
}

fn guarded(mut transition: PhpArray, guard: &str) -> PhpArray {
    transition.insert("guard", Value::from(guard));
    transition
}

#[test]
fn testMinimalDefinition() {
    assert_eq!(
        php_array!["task" => php_array![
            "type" => "state_machine",
            "supports" => "stdClass",
            "initial_marking" => PhpArray::new(),
            "metadata" => PhpArray::new(),
            "audit_trail" => php_array!["enabled" => false],
            "definition_validators" => PhpArray::new(),
            "places" => php_array![
                place_config("new", PhpArray::new()),
                place_config("processing", PhpArray::new()),
                place_config("done", PhpArray::new()),
            ],
            "transitions" => php_array![
                transition_config("start", "new", "processing", PhpArray::new()),
                transition_config("finish", "processing", "done", PhpArray::new()),
            ],
        ]],
        read("TaskWorkflow").unwrap()
    );
}

/// `provideNames()`.
#[rstest]
#[case("TaskWorkflow", "task")]
#[case("PullRequestStateMachine", "pull_request")]
#[case("OrderV2Workflow", "order_v2")]
#[case("HTMLPageWorkflow", "html_page")]
#[case("Reviewing", "reviewing")]
#[case("NamedWorkflow", "explicit.name")]
fn testNameIsDerivedFromTheClassName(#[case] class: &str, #[case] expected_name: &str) {
    let workflows = read(class).unwrap();

    assert_eq!(
        Some(&Key::from(expected_name)),
        workflows.iter().next().map(|(name, _)| name)
    );
}

#[test]
fn testFullDefinition() {
    let merge = guarded(
        php_array![
            "name" => "merge",
            "from" => php_array![
                php_array!["place" => "done", "weight" => 2],
                php_array!["place" => "extra"],
            ],
            "to" => php_array![php_array!["place" => "archived"]],
            "metadata" => php_array!["label" => "Merge"],
        ],
        "true",
    );
    let expected = php_array![
        "type" => "workflow",
        "supports" => php_array!["stdClass", "Countable"],
        "initial_marking" => php_array![task("New"), "extra"],
        "metadata" => php_array!["title" => "Full"],
        "audit_trail" => php_array!["enabled" => true],
        "definition_validators" => php_array![DEFINITION_VALIDATOR],
        // The places inferred from the transitions first, then the ones that no transition uses
        "places" => php_array![
            place_config("new", php_array!["label" => "New"]),
            place_config("processing", php_array!["label" => "Processing", "bg_color" => "#eee"]),
            place_config("done", PhpArray::new()),
            place_config("failed", PhpArray::new()),
            place_config("extra", php_array!["label" => "Extra"]),
            place_config("archived", PhpArray::new()),
            place_config("orphan", PhpArray::new()),
        ],
        "transitions" => php_array![
            guarded(
                transition_config("start", "new", "processing", php_array!["color" => "blue"]),
                "is_granted(\"ROLE_USER\")",
            ),
            transition_config("finish", "processing", "done", PhpArray::new()),
            transition_config("finish", "failed", "done", PhpArray::new()),
            merge,
        ],
        "marking_store" => php_array!["property" => "step"],
        "events_to_dispatch" => php_array!["!workflow.announce"],
    ];
    let mut actual = read_workflow("FullWorkflow", "full");

    // An enum case is compared by its name and value: each declaration here
    // makes its own objects.
    let marking = get(&actual, "initial_marking");
    assert_eq!(
        vec!["new", "extra"],
        marking
            .as_array()
            .unwrap()
            .values()
            .map(|place| match place.as_object() {
                Some(case) => case
                    .downcast_ref::<EnumCase>()
                    .and_then(EnumCase::value)
                    .and_then(Value::to_php_string),
                None => place.to_php_string(),
            })
            .map(|place| place.unwrap().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    );
    actual.insert("initial_marking", get(&expected, "initial_marking"));
    assert_eq!(expected, actual);
}

#[test]
fn testSupportStrategyAndMarkingStore() {
    let workflow = read_workflow("ServicesWorkflow", "services");

    assert_eq!(Value::Array(PhpArray::new()), get(&workflow, "supports"));
    assert_eq!(
        Value::from("app.support_strategy"),
        get(&workflow, "support_strategy")
    );
    assert_eq!(
        Value::Array(php_array!["service" => "app.marking_store"]),
        get(&workflow, "marking_store")
    );
}

#[test]
fn testPlacesFromAnEnum() {
    assert_eq!(
        Value::Array(php_array![
            place_config("new", php_array!["label" => "New"]),
            place_config(
                "processing",
                php_array!["label" => "Processing", "bg_color" => "#eee"]
            ),
            place_config("done", PhpArray::new()),
            place_config("failed", PhpArray::new()),
            place_config("archived", PhpArray::new()),
        ]),
        get(
            &read_workflow("EnumPlacesWorkflow", "enum_places"),
            "places"
        )
    );
}

#[test]
fn testPlacesFromTheConstantsOfTheClass() {
    assert_eq!(
        Value::Array(php_array![
            place_config("draft", php_array!["label" => "Draft"]),
            place_config("published", PhpArray::new()),
            place_config("archived", PhpArray::new()),
        ]),
        get(
            &read_workflow("PlaceConstantsWorkflow", "place_constants"),
            "places"
        )
    );
}

/// `provideInitialMarkings()`.
#[rstest]
#[case::no_initial_place("TaskWorkflow", &[])]
#[case::initial_enum_case("InitialCaseStateMachine", &["draft"])]
#[case::initial_constant("InitialConstantStateMachine", &["pending"])]
#[case::several_initial_places("InitialPlacesWorkflow", &["draft", "review"])]
#[case::initial_enum_case_not_used_by_the_workflow("UnusedInitialCaseStateMachine", &[])]
fn testInitialMarking(#[case] class: &str, #[case] expected_initial_marking: &[&str]) {
    let workflows = read(class).unwrap();
    let workflow = workflows.values().next().unwrap().as_array().unwrap();

    assert_eq!(
        Value::Array(PhpArray::list(
            expected_initial_marking
                .iter()
                .map(|&place| Value::from(place))
        )),
        get(workflow, "initial_marking")
    );
}

/// `testInitialMarking()` with the data set "explicit initial marking".
#[test]
fn initial_marking_explicit() {
    let marking = get(
        &read_workflow(
            "ExplicitInitialMarkingStateMachine",
            "explicit_initial_marking",
        ),
        "initial_marking",
    );
    let case = marking.as_object().unwrap();
    let case = case.downcast_ref::<EnumCase>().unwrap();

    assert_eq!(
        ("Published", Some(&Value::from("published"))),
        (case.name(), case.value())
    );
}

#[test]
fn testExtendedAttributes() {
    let workflow = read_workflow("ExtendedAttributesWorkflow", "extended_attributes");

    assert_eq!(
        Value::Array(php_array!["reviewed"]),
        get(&workflow, "initial_marking")
    );
    assert_eq!(
        Value::Array(php_array![
            place_config(
                "draft",
                php_array!["label" => "Draft", "bg_color" => "#eee"]
            ),
            place_config("published", PhpArray::new()),
            place_config("reviewed", php_array!["label" => "Reviewed"]),
        ]),
        get(&workflow, "places")
    );
    assert_eq!(
        Value::Array(php_array![
            transition_config(
                "publish",
                "draft",
                "published",
                php_array!["label" => "Publish", "async" => true],
            ),
            transition_config(
                "publish",
                "reviewed",
                "published",
                php_array!["async" => false],
            ),
        ]),
        get(&workflow, "transitions")
    );
}

#[test]
fn testDescriptions() {
    let workflow = read_workflow("ArticleWorkflow", "article");

    assert_eq!(
        Value::Array(php_array!["title" => "Articles", "description" => "Manages the articles"]),
        get(&workflow, "metadata")
    );
    assert_eq!(
        Value::Array(php_array![
            place_config("draft", php_array!["description" => "Being written"]),
            place_config(
                "published",
                php_array!["label" => "Published", "description" => "Visible by everyone"],
            ),
            place_config("archived", PhpArray::new()),
        ]),
        get(&workflow, "places")
    );
    assert_eq!(
        Value::Array(php_array![
            guarded(
                transition_config(
                    "publish",
                    "draft",
                    "published",
                    php_array!["description" => "Makes the article public"],
                ),
                "true",
            ),
            transition_config("archive", "published", "archived", PhpArray::new()),
        ]),
        get(&workflow, "transitions")
    );
}

/// `provideInvalidDefinitions()`; `%` is the namespace of the test.
#[rstest]
#[case::empty_name(
    "EmptyNameWorkflow",
    r#"The name of the workflow defined by "%EmptyNameWorkflow" cannot be empty."#
)]
#[case::non_string_transition_constant("IntConstantWorkflow", r#"The value of "%IntConstantWorkflow::GO" must be a string to be used as the name of a transition, "int" given."#)]
#[case::state_machine_transition_from_several_places("JoinStateMachine", r##"The "go" transition of the state machine defined by "%JoinStateMachine" must have exactly one input and one output place; repeat the "#[Symfony\Component\Workflow\Attribute\Transition]" attribute to define several transitions with the same name."##)]
#[case::state_machine_transition_to_several_places("SplitStateMachine", r##"The "go" transition of the state machine defined by "%SplitStateMachine" must have exactly one input and one output place; repeat the "#[Symfony\Component\Workflow\Attribute\Transition]" attribute to define several transitions with the same name."##)]
#[case::invalid_arc("InvalidArcWorkflow", r#"The places of the "go" transition of the workflow defined by "%InvalidArcWorkflow" must be "Symfony\Component\Workflow\Arc" instances, enum cases or strings, "int" given."#)]
#[case::int_backed_enum("IntEnumWorkflow", r#"Only string-backed enums can be used as places of the workflow defined by "%IntEnumWorkflow", "%IntStep" is not."#)]
#[case::non_string_place_constant("IntPlaceConstantWorkflow", r#"The value of "%IntPlaceConstantWorkflow::ONE" must be a string or a string-backed enum case to be used as the name of a place, "int" given."#)]
#[case::duplicate_place("DuplicatePlaceWorkflow", r#"The place "a" of the workflow defined by "%DuplicatePlaceWorkflow" is defined by both "%DuplicatePlaceWorkflow::A" and "%DuplicatePlaceWorkflow::B"."#)]
#[case::places_from_a_class("PlacesFromClassWorkflow", r##"The "places" argument of "#[Symfony\Component\Workflow\Attribute\AsWorkflow]" on "%PlacesFromClassWorkflow" must be the name of a string-backed enum, "stdClass" given."##)]
#[case::place_not_in_the_enum("PlaceNotInEnumWorkflow", r#"The place "foreign" of the workflow defined by "%PlaceNotInEnumWorkflow" is not a case of "%TaskStep"."#)]
#[case::several_place_attributes_on_a_constant("SeveralPlaceAttributesWorkflow", r##""%SeveralPlaceAttributesWorkflow::START" cannot have several "#[Symfony\Component\Workflow\Attribute\Place]" attributes, including the ones extending it."##)]
#[case::several_place_attributes_on_an_enum_case("SeveralPlaceAttributesOnCaseWorkflow", r##""%SeveralPlaceAttributesStep::Start" cannot have several "#[Symfony\Component\Workflow\Attribute\Place]" attributes, including the ones extending it."##)]
fn testInvalidDefinition(#[case] class: &str, #[case] expected_message: &str) {
    let error = read(class).unwrap_err();

    assert_eq!(
        (
            "Symfony\\Component\\DependencyInjection\\Exception\\LogicException".to_owned(),
            expected_message.replace('%', NS)
        ),
        (error.class(), error.message())
    );
}

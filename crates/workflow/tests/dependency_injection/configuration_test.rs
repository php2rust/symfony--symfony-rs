//! Port of Tests/DependencyInjection/ConfigurationTest.php.
//!
//! Upstream: symfony/workflow Tests/DependencyInjection/ConfigurationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::bundle::WorkflowBundle;
use rstest::rstest;
use symfony_config::Error;
use symfony_config::definition::{Configuration, Processor};

use super::places::{case, cases};

/// `self::class`.
const SELF: &str = "Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\ConfigurationTest";

/// `process($config)`: a tree without a container.
fn try_process(config: PhpArray) -> Result<PhpArray, Error> {
    Processor::new().process_configuration(
        &Configuration::new(Arc::new(WorkflowBundle), None, "workflow"),
        &PhpArray::list([Value::Array(config)]),
    )
}

#[track_caller]
fn process(config: PhpArray) -> PhpArray {
    try_process(config).unwrap()
}

/// `expectException(InvalidConfigurationException::class)` with a message
/// that contains `message`.
#[track_caller]
fn assert_invalid(message: &str, config: PhpArray) {
    let error = try_process(config).unwrap_err();
    assert!(error.class().is_invalid_configuration(), "{error:?}");
    let actual = String::from_utf8_lossy(error.get_message());
    assert!(actual.contains(message), "{actual}");
}

/// `$config[...$path]`.
#[track_caller]
fn at(config: &PhpArray, path: &[Key]) -> Value {
    path.iter()
        .fold(Value::Array(config.clone()), |value, key| {
            value
                .as_array()
                .and_then(|array| array.get(key))
                .unwrap_or_else(|| panic!("no {key:?} of {path:?}"))
                .clone()
        })
}

/// `$config['workflows'][$workflow]`.
#[track_caller]
fn workflow(config: &PhpArray, workflow: &str) -> PhpArray {
    let value = at(config, &["workflows".into(), workflow.into()]);
    value.as_array().unwrap().clone()
}

/// `array_column($config[$key], 'name')`.
#[track_caller]
fn names(config: &PhpArray, key: &str) -> PhpArray {
    PhpArray::list(
        at(config, &[key.into()])
            .as_array()
            .unwrap()
            .values()
            .map(|entry| at(entry.as_array().unwrap(), &["name".into()])),
    )
}

/// `array_keys($array)`.
fn keys(array: &Value) -> PhpArray {
    PhpArray::list(array.as_array().unwrap().keys().map(Key::to_value))
}

#[test]
fn testWorkflowEnumArcsNormalization() {
    let config = process(php_array!["workflows" => php_array!["enum" => php_array![
        "supports" => php_array![SELF],
        "places" => cases(),
        "initial_marking" => case("A"),
        "transitions" => php_array![
            php_array![
                "name" => "one",
                "from" => php_array![case("A")],
                "to" => php_array![php_array!["place" => case("B"), "weight" => 2]],
            ],
            php_array![
                "name" => "two",
                "from" => php_array!["place" => case("B"), "weight" => 3],
                "to" => php_array!["place" => case("C")],
            ],
        ],
    ]]]);
    let config = workflow(&config, "enum");

    assert_eq!(
        Value::Array(php_array!["a"]),
        at(&config, &["initial_marking".into()])
    );

    let transition =
        |i: i64, key: &str| at(&config, &["transitions".into(), Key::Int(i), key.into()]);
    let arcs = |place: &str, weight: i64| {
        Value::Array(php_array![php_array!["place" => place, "weight" => weight]])
    };

    assert_eq!(Value::from("one"), transition(0, "name"));
    assert_eq!(arcs("a", 1), transition(0, "from"));
    assert_eq!(arcs("b", 2), transition(0, "to"));

    assert_eq!(Value::from("two"), transition(1, "name"));
    assert_eq!(arcs("b", 3), transition(1, "from"));
    assert_eq!(arcs("c", 1), transition(1, "to"));
}

#[test]
fn testWorkflowPlacesAndTransitionsGivenAsMaps() {
    let config = process(php_array![
        "workflows" => php_array![
            "blog" => php_array![
                "supports" => php_array![SELF],
                "places" => php_array![
                    "draft" => Value::Null,
                    "review" => php_array!["metadata" => php_array!["description" => "Human review"]],
                ],
                "transitions" => php_array![
                    "to_review" => php_array!["from" => "draft", "to" => "review"],
                    "reopen" => php_array!["from" => "review", "to" => "draft"],
                ],
            ],
        ],
    ]);
    let config = workflow(&config, "blog");

    let places = at(&config, &["places".into()]);
    let expected = Value::Array(php_array![
        php_array!["name" => "draft", "metadata" => PhpArray::new()],
        php_array![
            "name" => "review",
            "metadata" => php_array!["description" => "Human review"],
        ],
    ]);
    assert!(
        php2rs_compatibility_tools::value::compare::loose_equals(&expected, &places),
        "{places:?}"
    );
    assert_eq!(
        php_array!["to_review", "reopen"],
        keys(&at(&config, &["transitions".into()]))
    );
    assert_eq!(
        php_array!["to_review", "reopen"],
        names(&config, "transitions")
    );
}

#[test]
fn testPlaceAndTransitionNamesWithDashesAreNotNormalized() {
    let config = process(php_array![
        "workflows" => php_array![
            "blog" => php_array![
                "supports" => php_array![SELF],
                "places" => php_array!["in-review" => Value::Null, "done" => Value::Null],
                "transitions" => php_array![
                    "to-done" => php_array!["from" => "in-review", "to" => "done"],
                ],
            ],
        ],
    ]);
    let config = workflow(&config, "blog");

    assert_eq!(php_array!["in-review", "done"], names(&config, "places"));
    assert_eq!(php_array!["to-done"], names(&config, "transitions"));
}

/// The workflow `name` that dispatches `events`.
fn dispatching(name: &str, events: PhpArray) -> PhpArray {
    php_array!["workflows" => php_array![name => php_array![
        "supports" => php_array![SELF],
        "places" => php_array!["a", "b"],
        "initial_marking" => "a",
        "events_to_dispatch" => events,
        "transitions" => php_array![php_array![
            "name" => "go", "from" => php_array!["a"], "to" => php_array!["b"],
        ]],
    ]]]
}

#[test]
fn testWorkflowEventsToDispatchRejectsMixedAllowListAndBlockList() {
    assert_invalid(
        "Cannot mix allow-list and block-list entries in \"events_to_dispatch\": every entry must start with \"!\" (block-list mode) or none of them must (allow-list mode).",
        dispatching("mixed", php_array!["workflow.enter", "!workflow.announce"]),
    );
}

#[test]
fn testWorkflowEventsToDispatchAcceptsBlockListOnlyList() {
    let config = process(dispatching("block_list", php_array!["!workflow.announce"]));

    assert_eq!(
        Value::Array(php_array!["!workflow.announce"]),
        at(
            &workflow(&config, "block_list"),
            &["events_to_dispatch".into()]
        )
    );
}

#[test]
fn testWorkflowEventsToDispatchRejectsBlockListedGuardEvent() {
    assert_invalid(
        "The \"workflow.guard\" event cannot be disabled in \"events_to_dispatch\": it is always dispatched.",
        dispatching("guard_block", php_array!["!workflow.guard"]),
    );
}

#[test]
fn testWorkflowNamedWorkflowsCanSetAnyOption() {
    let config = process(php_array![
        "workflows" => php_array![
            "type" => "workflow",
            "supports" => php_array![SELF],
            "places" => php_array!["draft", "published"],
            "transitions" => php_array![
                php_array![
                    "name" => "publish",
                    "from" => "draft",
                    "to" => "published",
                ],
            ],
            "events_to_dispatch" => PhpArray::new(),
            "metadata" => php_array!["title" => "Workflows"],
        ],
    ]);

    assert_eq!(
        php_array!["workflows"],
        keys(&at(&config, &["workflows".into()]))
    );
    assert_eq!(
        Value::Array(php_array!["title" => "Workflows"]),
        at(&workflow(&config, "workflows"), &["metadata".into()])
    );
}

#[test]
fn testWorkflowMustBeAnArray() {
    assert_invalid(
        "Invalid type for path \"workflow.workflows.blog\". Expected \"array\", but got \"string\"",
        php_array!["blog" => "foo"],
    );
}

fn plain_workflow() -> PhpArray {
    php_array![
        "supports" => php_array![SELF],
        "places" => php_array!["a", "b"],
        "transitions" => php_array![
            php_array![
                "name" => "go",
                "from" => php_array!["a"],
                "to" => php_array!["b"],
            ],
        ],
    ]
}

/// `['name' => 'blog'] + $workflow`.
fn named_workflow() -> PhpArray {
    let mut workflow = php_array!["name" => "blog"];
    workflow.union(&plain_workflow());
    workflow
}

#[rstest]
#[case::directly(php_array!["enabled" => true, "blog" => plain_workflow()], php_array!["blog"])]
#[case::under_workflows(
    php_array!["enabled" => true, "workflows" => php_array!["blog" => plain_workflow()]],
    php_array!["blog"]
)]
#[case::named_workflows(
    php_array!["enabled" => true, "workflows" => plain_workflow()],
    php_array!["workflows"]
)]
#[case::as_a_list(php_array![named_workflow()], php_array!["blog"])]
#[case::as_a_list_that_only_enables_them(php_array![php_array!["enabled" => true]], PhpArray::new())]
#[case::with_dashes_directly(php_array!["my-blog" => plain_workflow()], php_array!["my-blog"])]
#[case::with_dashes_under_workflows(
    php_array!["workflows" => php_array!["my-blog" => plain_workflow()]],
    php_array!["my-blog"]
)]
fn testWorkflowsGivenUnderTheRoot(#[case] config: PhpArray, #[case] expected_names: PhpArray) {
    assert_eq!(
        expected_names,
        keys(&at(&process(config), &["workflows".into()]))
    );
}

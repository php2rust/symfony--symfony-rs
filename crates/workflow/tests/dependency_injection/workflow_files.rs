//! The configurations of the PHP files of
//! `Tests/DependencyInjection/Fixtures`: what each gives
//! `$container->loadFromExtension('workflow', ...)`.
//!
//! Upstream: symfony/workflow Tests/DependencyInjection/Fixtures/workflow_base_config.php Tests/DependencyInjection/Fixtures/workflow_enum_places.php Tests/DependencyInjection/Fixtures/workflow_glob_places.php Tests/DependencyInjection/Fixtures/workflow_not_valid.php Tests/DependencyInjection/Fixtures/workflow_override_config.php Tests/DependencyInjection/Fixtures/workflow_with_complex_place_follow_by_simplistic_place_config.php Tests/DependencyInjection/Fixtures/workflow_with_complex_place_follow_by_simplistic_place_config_with_alternative_syntax.php Tests/DependencyInjection/Fixtures/workflow_with_disabled_events.php Tests/DependencyInjection/Fixtures/workflow_with_guard_expression.php Tests/DependencyInjection/Fixtures/workflow_with_multiple_transitions_with_same_name.php Tests/DependencyInjection/Fixtures/workflow_with_no_events_to_dispatch.php Tests/DependencyInjection/Fixtures/workflow_with_simplistic_place_follow_by_complex_place_config.php Tests/DependencyInjection/Fixtures/workflow_with_simplistic_place_follow_by_complex_place_config_with_alternative_syntax.php Tests/DependencyInjection/Fixtures/workflow_with_specified_events_to_dispatch.php Tests/DependencyInjection/Fixtures/workflow_with_support_and_support_strategy.php Tests/DependencyInjection/Fixtures/workflow_without_support_and_support_strategy.php Tests/DependencyInjection/Fixtures/workflows.php Tests/DependencyInjection/Fixtures/workflows_enabled.php Tests/DependencyInjection/Fixtures/workflows_explicitly_enabled.php Tests/DependencyInjection/Fixtures/workflows_explicitly_enabled_named_workflows.php
#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use super::places::{case, cases};

/// `WorkflowBundleExtensionTest::class`.
pub const EXTENSION_TEST: &str =
    "Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\WorkflowBundleExtensionTest";
/// `Tests\Fixtures\DefinitionValidator::class`.
pub const DEFINITION_VALIDATOR: &str =
    "Symfony\\Component\\Workflow\\Tests\\Fixtures\\DefinitionValidator";
/// `Tests\Fixtures\Places::class`.
pub const PLACES: &str = "Symfony\\Component\\Workflow\\Tests\\Fixtures\\Places";

/// `workflow_base_config.php`.
pub fn workflow_base_config() -> PhpArray {
    php_array![
        "test_workflow" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["start"],
            "places" => php_array!["start", "middle", "end", "alternative"],
            "transitions" => php_array![
                "base_transition" => php_array!["from" => php_array!["start"], "to" => php_array!["end"]],
            ],
        ],
    ]
}

/// `workflow_enum_places.php`.
pub fn workflow_enum_places() -> PhpArray {
    php_array![
        "enum" => php_array![
            "supports" => php_array![EXTENSION_TEST],
            "places" => cases(),
            "transitions" => php_array![
                "one" => php_array!["from" => case("A"), "to" => case("B")],
                "two" => php_array!["from" => case("B"), "to" => case("C")],
            ],
        ],
    ]
}

/// `workflow_glob_places.php`.
pub fn workflow_glob_places() -> PhpArray {
    php_array![
        "enum" => php_array![
            "supports" => php_array![EXTENSION_TEST],
            "places" => format!("{PLACES}::*"),
            "transitions" => php_array![
                "one" => php_array!["from" => case("A"), "to" => case("B")],
                "two" => php_array!["from" => case("B"), "to" => case("C")],
            ],
        ],
    ]
}

/// `workflow_not_valid.php`.
pub fn workflow_not_valid() -> PhpArray {
    php_array![
        "my_workflow" => php_array![
            "type" => "state_machine",
            "supports" => php_array![EXTENSION_TEST],
            "places" => php_array!["first", "middle", "last"],
            "transitions" => php_array![
                "go" => php_array![
                    "from" => php_array!["first"],
                    "to" => php_array!["middle", "last"],
                ],
            ],
        ],
    ]
}

/// `workflow_override_config.php`.
pub fn workflow_override_config() -> PhpArray {
    php_array![
        "test_workflow" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["start"],
            "places" => php_array!["start", "middle", "end", "alternative"],
            "transitions" => php_array![
                "base_transition" => php_array![
                    "from" => php_array!["middle"],
                    "to" => php_array!["alternative"],
                ],
            ],
        ],
    ]
}

/// `workflow_with_complex_place_follow_by_simplistic_place_config.php`.
pub fn workflow_with_complex_place_follow_by_simplistic_place_config() -> PhpArray {
    php_array![
        "article" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["draft"],
            "metadata" => php_array![
                "title" => "article workflow",
                "description" => "workflow for articles",
            ],
            "places" => php_array![
                "draft" => php_array!["metadata" => php_array!["foo" => "bar"]],
                0 => "wait_for_journalist",
                "approved_by_journalist" => php_array!["name" => "approved_by_journalist"],
                1 => "wait_for_spellchecker",
                2 => "approved_by_spellchecker",
                3 => "published",
            ],
            "transitions" => php_array![
                "request_review" => php_array![
                    "from" => "draft",
                    "to" => php_array!["wait_for_journalist", "wait_for_spellchecker"],
                ],
                "journalist_approval" => php_array![
                    "from" => "wait_for_journalist",
                    "to" => "approved_by_journalist",
                ],
                "spellchecker_approval" => php_array![
                    "from" => "wait_for_spellchecker",
                    "to" => "approved_by_spellchecker",
                ],
                "publish" => php_array![
                    "from" => php_array!["approved_by_journalist", "approved_by_spellchecker"],
                    "to" => "published",
                ],
            ],
        ],
    ]
}

/// `workflow_with_complex_place_follow_by_simplistic_place_config_with_alternative_syntax.php`.
pub fn workflow_with_complex_place_follow_by_simplistic_place_config_with_alternative_syntax()
-> PhpArray {
    php_array![
        "article" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["draft"],
            "metadata" => php_array![
                "title" => "article workflow",
                "description" => "workflow for articles",
            ],
            "places" => php_array![
                php_array![
                    "draft" => php_array!["metadata" => php_array!["foo" => "bar"]],
                ],
                "wait_for_journalist",
                "approved_by_journalist",
                "wait_for_spellchecker",
                "approved_by_spellchecker",
                "published",
            ],
            "transitions" => php_array![
                "request_review" => php_array![
                    "from" => php_array!["draft"],
                    "to" => php_array!["wait_for_journalist", "wait_for_spellchecker"],
                ],
                "journalist_approval" => php_array![
                    "from" => php_array!["wait_for_journalist"],
                    "to" => php_array!["approved_by_journalist"],
                ],
                "spellchecker_approval" => php_array![
                    "from" => php_array!["wait_for_spellchecker"],
                    "to" => php_array!["approved_by_spellchecker"],
                ],
                "publish" => php_array![
                    "from" => php_array!["approved_by_journalist", "approved_by_spellchecker"],
                    "to" => php_array!["published"],
                ],
            ],
        ],
    ]
}

/// `workflow_with_disabled_events.php`.
pub fn workflow_with_disabled_events() -> PhpArray {
    php_array![
        "my_workflow" => php_array![
            "type" => "state_machine",
            "marking_store" => php_array!["property" => "state"],
            "supports" => php_array![EXTENSION_TEST],
            "events_to_dispatch" => php_array!["!workflow.announce"],
            "places" => php_array!["one", "two", "three"],
            "transitions" => php_array![
                "count_to_two" => php_array!["from" => php_array!["one"], "to" => php_array!["two"]],
                "count_to_three" => php_array!["from" => php_array!["two"], "to" => php_array!["three"]],
            ],
        ],
    ]
}

/// `workflow_with_guard_expression.php`.
pub fn workflow_with_guard_expression() -> PhpArray {
    php_array![
        "article" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["draft"],
            "places" => php_array![
                "draft",
                "wait_for_journalist",
                "approved_by_journalist",
                "wait_for_spellchecker",
                "approved_by_spellchecker",
                "published",
            ],
            "transitions" => php_array![
                "request_review" => php_array![
                    "from" => "draft",
                    "to" => php_array!["wait_for_journalist", "wait_for_spellchecker"],
                ],
                "journalist_approval" => php_array![
                    "from" => "wait_for_journalist",
                    "to" => "approved_by_journalist",
                ],
                "spellchecker_approval" => php_array![
                    "from" => "wait_for_spellchecker",
                    "to" => "approved_by_spellchecker",
                ],
                "publish" => php_array![
                    "from" => php_array!["approved_by_journalist", "approved_by_spellchecker"],
                    "to" => "published",
                    "guard" => "!!true",
                ],
                "publish_editor_in_chief" => php_array![
                    "name" => "publish",
                    "from" => "draft",
                    "to" => "published",
                    "guard" => "!!false",
                ],
            ],
        ],
    ]
}

/// `workflow_with_multiple_transitions_with_same_name.php`.
pub fn workflow_with_multiple_transitions_with_same_name() -> PhpArray {
    php_array![
        "article" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["draft"],
            "places" => php_array![
                "draft",
                "wait_for_journalist",
                "approved_by_journalist",
                "wait_for_spellchecker",
                "approved_by_spellchecker",
                "published",
            ],
            "transitions" => php_array![
                "request_review" => php_array![
                    "from" => "draft",
                    "to" => php_array!["wait_for_journalist", "wait_for_spellchecker"],
                ],
                "journalist_approval" => php_array![
                    "from" => php_array!["wait_for_journalist"],
                    "to" => "approved_by_journalist",
                ],
                "spellchecker_approval" => php_array![
                    "from" => "wait_for_spellchecker",
                    "to" => "approved_by_spellchecker",
                ],
                "publish" => php_array![
                    "from" => php_array![
                        php_array!["place" => "approved_by_journalist", "weight" => 1],
                        "approved_by_spellchecker",
                    ],
                    "to" => "published",
                ],
                "publish_editor_in_chief" => php_array![
                    "name" => "publish",
                    "from" => "draft",
                    "to" => php_array![php_array!["place" => "published", "weight" => 2]],
                ],
            ],
        ],
    ]
}

/// `workflow_with_no_events_to_dispatch.php`.
pub fn workflow_with_no_events_to_dispatch() -> PhpArray {
    php_array![
        "my_workflow" => php_array![
            "type" => "state_machine",
            "marking_store" => php_array!["type" => "method", "property" => "state"],
            "supports" => php_array![EXTENSION_TEST],
            "events_to_dispatch" => PhpArray::new(),
            "places" => php_array!["one", "two", "three"],
            "transitions" => php_array![
                "count_to_two" => php_array!["from" => php_array!["one"], "to" => php_array!["two"]],
                "count_to_three" => php_array!["from" => php_array!["two"], "to" => php_array!["three"]],
            ],
        ],
    ]
}

/// `workflow_with_simplistic_place_follow_by_complex_place_config.php`.
pub fn workflow_with_simplistic_place_follow_by_complex_place_config() -> PhpArray {
    php_array![
        "article" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["draft"],
            "metadata" => php_array![
                "title" => "article workflow",
                "description" => "workflow for articles",
            ],
            "places" => php_array![
                0 => "draft",
                "wait_for_journalist" => php_array![
                    "metadata" => php_array![
                        "description" => "The article is awaiting approval of an authorized journalist.",
                    ],
                ],
                "approved_by_journalist" => php_array!["name" => "approved_by_journalist"],
                1 => "wait_for_spellchecker",
                2 => "approved_by_spellchecker",
                3 => "published",
            ],
            "transitions" => php_array![
                "request_review" => php_array![
                    "from" => "draft",
                    "to" => php_array!["wait_for_journalist", "wait_for_spellchecker"],
                ],
                "journalist_approval" => php_array![
                    "from" => "wait_for_journalist",
                    "to" => "approved_by_journalist",
                ],
                "spellchecker_approval" => php_array![
                    "from" => "wait_for_spellchecker",
                    "to" => "approved_by_spellchecker",
                ],
                "publish" => php_array![
                    "from" => php_array!["approved_by_journalist", "approved_by_spellchecker"],
                    "to" => "published",
                ],
            ],
        ],
    ]
}

/// `workflow_with_simplistic_place_follow_by_complex_place_config_with_alternative_syntax.php`.
pub fn workflow_with_simplistic_place_follow_by_complex_place_config_with_alternative_syntax()
-> PhpArray {
    php_array![
        "article" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["draft"],
            "metadata" => php_array![
                "title" => "article workflow",
                "description" => "workflow for articles",
            ],
            "places" => php_array![
                "draft",
                php_array![
                    "wait_for_journalist" => php_array![
                        "metadata" => php_array![
                            "description" => "The article is awaiting approval of an authorized journalist.",
                        ],
                    ],
                ],
                "approved_by_journalist",
                "wait_for_spellchecker",
                "approved_by_spellchecker",
                "published",
            ],
            "transitions" => php_array![
                "request_review" => php_array![
                    "from" => php_array!["draft"],
                    "to" => php_array!["wait_for_journalist", "wait_for_spellchecker"],
                ],
                "journalist_approval" => php_array![
                    "from" => php_array!["wait_for_journalist"],
                    "to" => php_array!["approved_by_journalist"],
                ],
                "spellchecker_approval" => php_array![
                    "from" => php_array!["wait_for_spellchecker"],
                    "to" => php_array!["approved_by_spellchecker"],
                ],
                "publish" => php_array![
                    "from" => php_array!["approved_by_journalist", "approved_by_spellchecker"],
                    "to" => php_array!["published"],
                ],
            ],
        ],
    ]
}

/// `workflow_with_specified_events_to_dispatch.php`.
pub fn workflow_with_specified_events_to_dispatch() -> PhpArray {
    php_array![
        "my_workflow" => php_array![
            "type" => "state_machine",
            "marking_store" => php_array!["property" => "state"],
            "supports" => php_array![EXTENSION_TEST],
            "events_to_dispatch" => php_array!["workflow.leave", "workflow.completed"],
            "places" => php_array!["one", "two", "three"],
            "transitions" => php_array![
                "count_to_two" => php_array!["from" => php_array!["one"], "to" => php_array!["two"]],
                "count_to_three" => php_array!["from" => php_array!["two"], "to" => php_array!["three"]],
            ],
        ],
    ]
}

/// `workflow_with_support_and_support_strategy.php`.
pub fn workflow_with_support_and_support_strategy() -> PhpArray {
    php_array![
        "my_workflow" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "support_strategy" => "foobar",
            "places" => php_array!["first", "last"],
            "transitions" => php_array![
                "go" => php_array!["from" => php_array!["first"], "to" => php_array!["last"]],
            ],
        ],
    ]
}

/// `workflow_without_support_and_support_strategy.php`.
pub fn workflow_without_support_and_support_strategy() -> PhpArray {
    php_array![
        "my_workflow" => php_array![
            "type" => "workflow",
            "places" => php_array!["first", "last"],
            "transitions" => php_array![
                "go" => php_array!["from" => php_array!["first"], "to" => php_array!["last"]],
            ],
        ],
    ]
}

/// `workflows.php`.
pub fn workflows() -> PhpArray {
    php_array![
        "article" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "definition_validators" => php_array![DEFINITION_VALIDATOR],
            "initial_marking" => php_array!["draft"],
            "metadata" => php_array![
                "title" => "article workflow",
                "description" => "workflow for articles",
            ],
            "places" => php_array![
                "draft",
                "wait_for_journalist",
                "approved_by_journalist",
                "wait_for_spellchecker",
                "approved_by_spellchecker",
                "published",
            ],
            "transitions" => php_array![
                "request_review" => php_array![
                    "from" => "draft",
                    "to" => php_array!["wait_for_journalist", "wait_for_spellchecker"],
                ],
                "journalist_approval" => php_array![
                    "from" => "wait_for_journalist",
                    "to" => "approved_by_journalist",
                ],
                "spellchecker_approval" => php_array![
                    "from" => "wait_for_spellchecker",
                    "to" => "approved_by_spellchecker",
                ],
                "publish" => php_array![
                    "from" => php_array!["approved_by_journalist", "approved_by_spellchecker"],
                    "to" => "published",
                ],
            ],
        ],
        "pull_request" => php_array![
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => "start",
            "metadata" => php_array!["title" => "workflow title"],
            "places" => php_array![
                "start_name_not_used" => php_array![
                    "name" => "start",
                    "metadata" => php_array!["title" => "place start title"],
                ],
                "coding" => Value::Null,
                "travis" => Value::Null,
                "review" => Value::Null,
                "merged" => Value::Null,
                "closed" => Value::Null,
            ],
            "transitions" => php_array![
                "submit" => php_array![
                    "from" => "start",
                    "to" => "travis",
                    "metadata" => php_array!["title" => "transition submit title"],
                ],
                "update" => php_array![
                    "from" => php_array!["coding", "travis", "review"],
                    "to" => "travis",
                ],
                "wait_for_review" => php_array!["from" => "travis", "to" => "review"],
                "request_change" => php_array!["from" => "review", "to" => "coding"],
                "accept" => php_array!["from" => "review", "to" => "merged"],
                "reject" => php_array!["from" => "review", "to" => "closed"],
                "reopen" => php_array!["from" => "closed", "to" => "review"],
            ],
        ],
        "service_marking_store_workflow" => php_array![
            "type" => "workflow",
            "marking_store" => php_array!["service" => "workflow_service"],
            "supports" => php_array![EXTENSION_TEST],
            "places" => php_array![
                php_array!["name" => "first"],
                php_array!["name" => "last"],
            ],
            "transitions" => php_array!["go" => php_array!["from" => "first", "to" => "last"]],
        ],
    ]
}

/// `workflows_explicitly_enabled.php`.
pub fn workflows_explicitly_enabled() -> PhpArray {
    php_array![
        "enabled" => true,
        "foo" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["bar"],
            "places" => php_array!["bar", "baz"],
            "transitions" => php_array![
                "bar_baz" => php_array!["from" => php_array!["bar"], "to" => php_array!["baz"]],
            ],
        ],
    ]
}

/// `workflows_explicitly_enabled_named_workflows.php`.
pub fn workflows_explicitly_enabled_named_workflows() -> PhpArray {
    php_array![
        "enabled" => true,
        "workflows" => php_array![
            "type" => "workflow",
            "supports" => php_array![EXTENSION_TEST],
            "initial_marking" => php_array!["bar"],
            "places" => php_array!["bar", "baz"],
            "transitions" => php_array![
                "bar_baz" => php_array!["from" => php_array!["bar"], "to" => php_array!["baz"]],
            ],
        ],
    ]
}

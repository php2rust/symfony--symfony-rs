//! Port of Tests/Attribute/AsWorkflowTest.php.
//!
//! Upstream: symfony/workflow Tests/Attribute/AsWorkflowTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_workflow::attribute::{AsWorkflow, AsWorkflowArguments};

/// The `LogicException` of `new AsWorkflow(...)`.
fn error_of(arguments: AsWorkflowArguments) -> String {
    let error = AsWorkflow::new(arguments).unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Workflow\\Exception\\LogicException",
        error.class_name()
    );
    error.message().to_owned()
}

#[test]
fn testSupportsAndSupportStrategyCannotBeUsedTogether() {
    assert_eq!(
        "The \"supports\" and \"supportStrategy\" arguments of \"#[Symfony\\Component\\Workflow\\Attribute\\AsWorkflow]\" cannot be used together.",
        error_of(AsWorkflowArguments {
            supports: Value::from("stdClass"),
            support_strategy: Some("app.support_strategy".to_owned()),
            ..Default::default()
        })
    );
}

#[test]
fn testMarkingPropertyAndMarkingStoreCannotBeUsedTogether() {
    assert_eq!(
        "The \"markingProperty\" and \"markingStore\" arguments of \"#[Symfony\\Component\\Workflow\\Attribute\\AsWorkflow]\" cannot be used together.",
        error_of(AsWorkflowArguments {
            marking_property: Some("status".to_owned()),
            marking_store: Some("app.marking_store".to_owned()),
            ..Default::default()
        })
    );
}

#[test]
fn testDescriptionIsStoredInTheMetadata() {
    let arguments = AsWorkflowArguments {
        metadata: php_array!["title" => "Articles"],
        ..Default::default()
    };
    let attribute = AsWorkflow::new(AsWorkflowArguments {
        description: Some("Manages the articles".to_owned()),
        ..arguments.clone()
    })
    .unwrap();

    assert_eq!(
        php_array!["title" => "Articles", "description" => "Manages the articles"],
        attribute.metadata
    );
    assert_eq!(
        php_array!["title" => "Articles"],
        AsWorkflow::new(arguments).unwrap().metadata
    );
}

#[test]
fn testDescriptionAndDescriptionMetadataCannotBeUsedTogether() {
    assert_eq!(
        "The \"description\" argument of \"#[Symfony\\Component\\Workflow\\Attribute\\AsWorkflow]\" cannot be used together with a \"description\" key in its \"metadata\" argument.",
        error_of(AsWorkflowArguments {
            description: Some("Manages the articles".to_owned()),
            metadata: php_array!["description" => "Manages the posts"],
            ..Default::default()
        })
    );
}

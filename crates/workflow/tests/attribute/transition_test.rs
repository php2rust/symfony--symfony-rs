//! Port of Tests/Attribute/TransitionTest.php.
//!
//! Upstream: symfony/workflow Tests/Attribute/TransitionTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_workflow::attribute::Transition;

/// `new Transition('draft', 'published', $description, metadata: $metadata)`.
fn transition(
    description: Option<&str>,
    metadata: PhpArray,
) -> php2rs_rustfony_workflow::Result<Transition> {
    Transition::new("draft", "published", description, None, metadata)
}

#[test]
fn testDescriptionIsStoredInTheMetadata() {
    let metadata = php_array!["label" => "Publish"];
    let attribute = transition(Some("Makes the article public"), metadata.clone()).unwrap();

    assert_eq!(
        php_array!["label" => "Publish", "description" => "Makes the article public"],
        attribute.metadata
    );
    assert_eq!(
        metadata.clone(),
        transition(None, metadata).unwrap().metadata
    );
}

#[test]
fn testDescriptionIsTheThirdArgument() {
    let attribute = transition(Some("Makes the article public"), PhpArray::new()).unwrap();

    assert_eq!(
        php_array!["description" => "Makes the article public"],
        attribute.metadata
    );
    assert_eq!(None, attribute.guard);
}

#[test]
fn testDescriptionAndDescriptionMetadataCannotBeUsedTogether() {
    let error = transition(
        Some("Makes the article public"),
        php_array!["description" => "Publishes the article"],
    )
    .unwrap_err();

    assert_eq!(
        (
            "Symfony\\Component\\Workflow\\Exception\\LogicException",
            "The \"description\" argument of \"#[Symfony\\Component\\Workflow\\Attribute\\Transition]\" cannot be used together with a \"description\" key in its \"metadata\" argument."
        ),
        (error.class_name(), error.message())
    );
}

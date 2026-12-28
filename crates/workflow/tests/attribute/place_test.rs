//! Port of Tests/Attribute/PlaceTest.php.
//!
//! Upstream: symfony/workflow Tests/Attribute/PlaceTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_workflow::attribute::Place;

#[test]
fn testDescriptionIsStoredInTheMetadata() {
    let metadata = php_array!["label" => "Draft"];
    let attribute = Place::new(Some("Waiting for a review"), metadata.clone(), false).unwrap();

    assert_eq!(
        php_array!["label" => "Draft", "description" => "Waiting for a review"],
        attribute.metadata
    );
    assert_eq!(
        metadata.clone(),
        Place::new(None, metadata, false).unwrap().metadata
    );
}

#[test]
fn testDescriptionAndDescriptionMetadataCannotBeUsedTogether() {
    let error = Place::new(
        Some("Waiting for a review"),
        php_array!["description" => "Waiting for a reviewer"],
        false,
    )
    .unwrap_err();

    assert_eq!(
        (
            "Symfony\\Component\\Workflow\\Exception\\LogicException",
            "The \"description\" argument of \"#[Symfony\\Component\\Workflow\\Attribute\\Place]\" cannot be used together with a \"description\" key in its \"metadata\" argument."
        ),
        (error.class_name(), error.message())
    );
}

//! Replays `data/attributes.json` (`oracle/recorders/di_attributes.php`,
//! `scripts/record.sh di-attributes`): the objects the attribute classes
//! `AsAlias`, `AsDecorator`, `AsTagDecorator`, `AsTaggedItem`,
//! `Autoconfigure`, `AutoconfigureTag`, `AutoconfigureResourceTag`,
//! `Exclude`, `When` and `WhenNot` build from their arguments.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_rustfony_dependency_injection::attribute::new_instance;
use php2rs_rustfony_dependency_injection::class_metadata::AttributeMetadata;
use rstest::{fixture, rstest};
use serde_json::Value as Json;

/// The recorded cases.
#[fixture]
#[once]
fn recorded() -> Vec<Json> {
    serde_json::from_str(include_str!("data/attributes.json")).unwrap()
}

#[rstest]
#[case::as_alias_default("as_alias_default")]
#[case::as_alias_id("as_alias_id")]
#[case::as_alias_all_named("as_alias_all_named")]
#[case::as_alias_when_string("as_alias_when_string")]
#[case::as_alias_positional("as_alias_positional")]
#[case::as_decorator("as_decorator")]
#[case::as_decorator_named("as_decorator_named")]
#[case::as_tag_decorator("as_tag_decorator")]
#[case::as_tag_decorator_named("as_tag_decorator_named")]
#[case::as_tagged_item_default("as_tagged_item_default")]
#[case::as_tagged_item("as_tagged_item")]
#[case::as_tagged_item_named("as_tagged_item_named")]
#[case::autoconfigure_default("autoconfigure_default")]
#[case::autoconfigure_named("autoconfigure_named")]
#[case::autoconfigure_positional("autoconfigure_positional")]
#[case::autoconfigure_tag_default("autoconfigure_tag_default")]
#[case::autoconfigure_tag("autoconfigure_tag")]
#[case::autoconfigure_tag_named("autoconfigure_tag_named")]
#[case::autoconfigure_resource_tag_default("autoconfigure_resource_tag_default")]
#[case::autoconfigure_resource_tag("autoconfigure_resource_tag")]
#[case::exclude("exclude")]
#[case::when("when")]
#[case::when_named("when_named")]
#[case::when_not("when_not")]
#[case::when_not_named("when_not_named")]
fn new_instance_builds_the_object_php_builds(recorded: &[Json], #[case] name: &str) {
    let case = recorded.iter().find(|c| c["name"] == name).unwrap();
    let text = |key: &str| case[key].as_str().unwrap().to_string();
    let Some(Value::Array(arguments)) = unserialize(
        text("arguments").as_bytes(),
        &Classes::default(),
        &Registry::default(),
    ) else {
        panic!("the arguments of {name} are an array");
    };
    let attribute = AttributeMetadata {
        class: text("class"),
        arguments,
    };
    let instance = new_instance(&attribute).unwrap();
    assert_eq!(serialize(&instance).to_string_lossy(), text("instance"));
}

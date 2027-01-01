//! Replays `data/interface_order.json` (`oracle/recorders/di_interface_order.php`,
//! `scripts/record.sh di-interface-order`): the order of
//! `ReflectionClass::getInterfaceNames()`, which decides the order of the
//! services that are made for each interface. `CachingIterator` is not
//! compared: PHP puts its `Stringable` first.
//!
//! Upstream: none

use std::sync::LazyLock;

use rstest::rstest;
use serde_json::Value as Json;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::recorded_classes;

static DATA: LazyLock<Json> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/interface_order.json")).unwrap());
static CLASSES: LazyLock<ClassRegistry> =
    LazyLock::new(|| recorded_classes::registry(&DATA["classes"], "/"));

#[rstest]
#[case::direct("Direct")]
#[case::nested("Nested")]
#[case::interface("IDeep")]
#[case::inherits("Inherits")]
#[case::inherits_twice("InheritsTwice")]
#[case::adds("Adds")]
#[case::adds_to_inherited("AddsToInherited")]
#[case::repeats_one("RepeatsOne")]
#[case::inherits_repeated("InheritsRepeated")]
#[case::inherits_nested("InheritsNested")]
#[case::array_object("ArrayObject")]
#[case::recursive_array_iterator("RecursiveArrayIterator")]
#[case::recursive_directory_iterator("RecursiveDirectoryIterator")]
#[case::spl_temp_file_object("SplTempFileObject")]
#[case::error_exception("ErrorException")]
fn the_interfaces_are_in_the_order_of_php(#[case] name: &str) {
    let classes = DATA["classes"].as_array().unwrap();
    let recorded = classes.iter().find(|c| c["name"] == name).unwrap();
    let class = CLASSES.class(name).unwrap();

    assert_eq!(
        Json::from(CLASSES.interface_names(&class)),
        recorded["names"]
    );
}

//! Port of symfony/json-streamer Tests/StreamerDumperTest.php.
//!
//! Each test dumps into a directory of its own (upstream's tests share
//! one and run one at a time).
//!
//! Upstream: symfony/json-streamer Tests/StreamerDumperTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_rustfony_json_streamer::mapping::PropertyMetadataLoader;
use php2rs_rustfony_json_streamer::streamer_dumper::StreamerDumper;
use symfony_type_info::Type;
use symfony_type_info::type_resolver::TypeResolver;

/// `sys_get_temp_dir().'/symfony_json_streamer_test/any'`, one per test,
/// emptied.
fn cache_dir(case: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("streamer_dumper")
        .join(case);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// `$this->createStub(PropertyMetadataLoaderInterface::class)`: no
/// method is called on it.
fn dumper(dir: &std::path::Path) -> StreamerDumper {
    StreamerDumper::new(
        Arc::new(PropertyMetadataLoader::new(Arc::new(TypeResolver::create(
            None,
        )))),
        dir.to_string_lossy().as_bytes(),
    )
}

fn bytes(path: &std::path::Path) -> Vec<u8> {
    path.to_string_lossy().as_bytes().to_vec()
}

#[cfg(feature = "config")]
#[test]
fn testDumpWithConfigCache() {
    let dir = cache_dir("config_cache");
    let path = dir.join("streamer.php");
    let dumper = dumper(&dir).with_cache_factory(Some(Arc::new(
        symfony_config::ConfigCacheFactory::new(true),
    )));
    dumper
        .dump(&Type::int(), &bytes(&path), || Ok("CONTENT".to_owned()))
        .unwrap();
    assert!(path.exists());
    assert!(dir.join("streamer.php.meta").exists());
    assert!(dir.join("streamer.php.meta.json").exists());
    assert_eq!("CONTENT", std::fs::read_to_string(&path).unwrap());
}

#[test]
fn testDumpWithoutConfigCache() {
    let dir = cache_dir("without_config_cache");
    let path = dir.join("streamer.php");
    dumper(&dir)
        .dump(&Type::int(), &bytes(&path), || Ok("CONTENT".to_owned()))
        .unwrap();
    assert!(path.exists());
    assert_eq!("CONTENT", std::fs::read_to_string(&path).unwrap());
}

#[test]
fn testDumpDoesNotOverwriteExistingFile() {
    let dir = cache_dir("does_not_overwrite");
    let path = dir.join("streamer.php");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "EXISTING").unwrap();
    let generated = Mutex::new(false);
    dumper(&dir)
        .dump(&Type::int(), &bytes(&path), || {
            *generated.lock().unwrap() = true;
            Ok("CONTENT".to_owned())
        })
        .unwrap();
    assert!(!*generated.lock().unwrap());
    assert_eq!("EXISTING", std::fs::read_to_string(&path).unwrap());
}

/// `getCacheResourcesDataProvider()`: the type, and the classes of the
/// `.meta.json` file's resources.
#[cfg(feature = "config")]
fn cache_resources_case(case: &str) -> (Type, Vec<String>) {
    use crate::declared::model;

    let classic = || Type::object_of(&model("ClassicDummy"));
    let with_array = || Type::object_of(&model("DummyWithArray"));
    let names = |names: &[&str]| names.iter().map(|n| model(n)).collect::<Vec<_>>();
    match case {
        "scalar" => (Type::int(), vec![]),
        "enum" => {
            let class = crate::declared::fixture("Enum\\DummyBackedEnum");
            (Type::enum_of(&class, None).unwrap(), vec![class])
        }
        "object" => (classic(), names(&["ClassicDummy"])),
        "collection of objects" => (
            Type::list(Some(classic())).unwrap(),
            names(&["ClassicDummy"]),
        ),
        "nullable collection of objects" => (
            Type::nullable(Type::list(Some(classic())).unwrap()).unwrap(),
            names(&["ClassicDummy"]),
        ),
        "union with collection of objects" => (
            Type::union(vec![Type::int(), Type::list(Some(classic())).unwrap()]).unwrap(),
            names(&["ClassicDummy"]),
        ),
        "object with nullable collection properties" => (
            Type::object_of(&model("SelfReferencingDummyWithCollections")),
            names(&["SelfReferencingDummyWithCollections", "ClassicDummy"]),
        ),
        "generic with objects" => (
            Type::generic(classic(), vec![with_array()]).unwrap(),
            names(&["DummyWithArray", "ClassicDummy"]),
        ),
        "union with objects" => (
            Type::union(vec![Type::int(), classic(), with_array()]).unwrap(),
            names(&["ClassicDummy", "DummyWithArray"]),
        ),
        "intersection with objects" => (
            Type::intersection(vec![classic(), with_array()]).unwrap(),
            names(&["ClassicDummy", "DummyWithArray"]),
        ),
        "object with object properties" => (
            Type::object_of(&model("DummyWithOtherDummies")),
            names(&[
                "DummyWithOtherDummies",
                "DummyWithNameAttributes",
                "ClassicDummy",
            ]),
        ),
        "object with repeated object properties" => (
            Type::object_of(&model("DummyWithRepeatedOtherDummy")),
            names(&["DummyWithRepeatedOtherDummy", "ClassicDummy"]),
        ),
        "object with self reference" => (
            Type::object_of(&model("SelfReferencingDummy")),
            names(&["SelfReferencingDummy"]),
        ),
        other => panic!("no case {other}"),
    }
}

#[cfg(feature = "config")]
#[rstest::rstest]
#[case::scalar("scalar")]
#[case::enum_("enum")]
#[case::object("object")]
#[case::collection_of_objects("collection of objects")]
#[case::nullable_collection_of_objects("nullable collection of objects")]
#[case::union_with_collection_of_objects("union with collection of objects")]
#[case::generic_with_objects("generic with objects")]
#[case::union_with_objects("union with objects")]
#[case::intersection_with_objects("intersection with objects")]
#[case::object_with_object_properties("object with object properties")]
#[case::object_with_repeated_object_properties("object with repeated object properties")]
#[case::object_with_self_reference("object with self reference")]
#[case::object_with_nullable_collection_properties("object with nullable collection properties")]
fn testGetCacheResources(#[case] case: &str) {
    crate::declared::declare();
    let (r#type, expected_class_names) = cache_resources_case(case);
    let dir = cache_dir(&format!("cache_resources_{}", case.replace(' ', "_")));
    let path = dir.join("streamer.php");

    let dumper = dumper(&dir).with_cache_factory(Some(Arc::new(
        symfony_config::ConfigCacheFactory::new(true),
    )));
    dumper
        .dump(&r#type, &bytes(&path), || Ok("CONTENT".to_owned()))
        .unwrap();

    assert_eq!(expected_class_names, class_names(&dir));
}

/// `array_column($resources, 'className')` of `streamer.php.meta.json`.
#[cfg(feature = "config")]
fn class_names(dir: &std::path::Path) -> Vec<String> {
    let meta: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("streamer.php.meta.json")).unwrap())
            .unwrap();
    meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|resource| resource["className"].as_str().map(str::to_owned))
        .collect()
}

#[cfg(feature = "config")]
#[test]
fn testGetCacheResourcesOfObjectCollection() {
    crate::declared::declare();
    let dir = cache_dir("cache_resources_of_object_collection");
    let path = dir.join("streamer.php");
    let dumper = StreamerDumper::new(
        crate::write::stream_writer_generator_test::generic_loader(),
        dir.to_string_lossy().as_bytes(),
    )
    .with_cache_factory(Some(Arc::new(symfony_config::ConfigCacheFactory::new(
        true,
    ))));
    let dummy = crate::declared::model("ClassicDummy");
    let ty = Type::collection(
        Type::object_of("ArrayObject"),
        Some(Type::object_of(&dummy)),
        Some(Type::int()),
        symfony_type_info::IsList::No,
    )
    .unwrap();
    dumper
        .dump(&ty, &bytes(&path), || Ok("CONTENT".to_owned()))
        .unwrap();

    assert_eq!(vec![dummy], class_names(&dir));
}

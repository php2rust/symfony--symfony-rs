//! Port of Tests/DependencyInjection/StreamablePassTest.php.
//!
//! Upstream: symfony/json-streamer Tests/DependencyInjection/StreamablePassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_json_streamer::dependency_injection::streamable_pass::StreamablePass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, ErrorKind};

/// The container both tests start from.
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .register("json_streamer.stream_writer", None)
        .unwrap();
    container
        .register(".json_streamer.cache_warmer.streamer", None)
        .unwrap()
        .set_arguments(php_array![Value::Null]);
    container
}

#[test]
fn testSetStreamable() {
    let mut container = container();
    container
        .register("streamable", None)
        .unwrap()
        .set_class(Some("Foo"))
        .add_resource_tag(
            "json_streamer.streamable",
            php_array!["object" => true, "list" => true],
        );
    container
        .register("notStreamable", None)
        .unwrap()
        .set_class(Some("Baz"));

    let mut pass = StreamablePass::new();
    pass.process(&mut container).unwrap();

    let streamer_cache_warmer = container
        .get_definition(".json_streamer.cache_warmer.streamer")
        .unwrap();
    assert_eq!(
        Value::Array(php_array!["Foo" => php_array!["object" => true, "list" => true]]),
        streamer_cache_warmer.argument(0).unwrap()
    );

    container
        .register("abstractStreamable", None)
        .unwrap()
        .set_class(Some("Bar"))
        .add_tag(
            "json_streamer.streamable",
            php_array!["object" => true, "list" => true],
        )
        .add_tag("container.excluded", PhpArray::new())
        .set_abstract(true);
    let error = pass.process(&mut container).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, error.kind());
}

#[test]
fn testKeepsStreamableResourcesForOtherPasses() {
    let mut container = container();
    container
        .register("streamable", None)
        .unwrap()
        .set_class(Some("Foo"))
        .add_resource_tag(
            "json_streamer.streamable",
            php_array!["object" => true, "list" => true],
        )
        .add_resource_tag("app.mapped", php_array!["target" => "Bar"]);

    StreamablePass::new().process(&mut container).unwrap();

    let ids = container
        .find_tagged_resource_ids("app.mapped", false)
        .unwrap();
    let ids: Vec<(String, PhpArray)> = ids
        .iter()
        .map(|(id, tags)| (id.to_owned(), tags.clone()))
        .collect();
    assert_eq!(
        vec![(
            "streamable".to_owned(),
            php_array![php_array!["target" => "Bar"]]
        )],
        ids
    );
}

#[test]
fn testRemoveCacheWarmerWhenNothingIsStreamable() {
    let mut container = container();

    StreamablePass::new().process(&mut container).unwrap();

    assert!(!container.has_definition(".json_streamer.cache_warmer.streamer"));
}

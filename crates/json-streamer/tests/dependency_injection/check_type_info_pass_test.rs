//! Port of Tests/DependencyInjection/CheckTypeInfoPassTest.php.
//!
//! Upstream: symfony/json-streamer Tests/DependencyInjection/CheckTypeInfoPassTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_json_streamer::dependency_injection::CheckTypeInfoPass;
use php2rs_rustfony_json_streamer::dependency_injection::services::JSON_STREAM_WRITER;
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, ErrorKind, Reference};
use symfony_type_info::services::TYPE_RESOLVER;

const ERROR: &str = "JsonStreamer support cannot be enabled as the TypeInfo component is not enabled. Try setting \"type_info.enabled\" to true.";

#[test]
fn testNothingIsAddedWhenTypeInfoIsAvailable() {
    let mut container = ContainerBuilder::new();
    container
        .register("json_streamer.stream_writer", Some(JSON_STREAM_WRITER))
        .unwrap();
    container
        .register("type_info.resolver", Some(TYPE_RESOLVER))
        .unwrap();

    CheckTypeInfoPass::new().process(&mut container).unwrap();

    assert!(
        !container
            .get_definition("type_info.resolver")
            .unwrap()
            .has_errors()
    );
    assert!(!container.has_definition("type_info.type_context_factory"));
}

#[test]
fn testNothingIsAddedWhenJsonStreamerIsNotWired() {
    let mut container = ContainerBuilder::new();

    CheckTypeInfoPass::new().process(&mut container).unwrap();

    assert!(!container.has_definition("type_info.resolver"));
}

#[test]
fn testErrorIsReportedWhenTypeInfoIsMissing() {
    let mut container = ContainerBuilder::new();
    container
        .register("json_streamer.stream_writer", Some(JSON_STREAM_WRITER))
        .unwrap();

    CheckTypeInfoPass::new().process(&mut container).unwrap();

    for id in ["type_info.resolver", "type_info.type_context_factory"] {
        let definition = container.get_definition(id).unwrap();
        assert_eq!(vec![ERROR.to_owned()], definition.errors());
    }
}

#[test]
fn testTheErrorIsRaisedWhileCompiling() {
    let mut container = ContainerBuilder::new();
    container
        .register("json_streamer.stream_writer", Some(JSON_STREAM_WRITER))
        .unwrap()
        .set_public(true)
        .set_arguments(php_array![Value::from(Reference::new(
            "type_info.resolver"
        ))]);
    container
        .add_compiler_pass(
            Pass::new(CheckTypeInfoPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();

    let error = container.compile(false).unwrap_err();
    assert_eq!(&ErrorKind::Runtime, error.kind());
    assert!(error.message().contains(ERROR), "{error}");
}

//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ContainerDumpTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ContainerDump` test case (`functional_app`): ESI, SSI, fragments, the
//! profiler, sessions, assets, the translator, validation, the serializer,
//! property info, CSRF protection and forms, with and without debug. PHP
//! booted the same kernels (`data/functional/ContainerDump.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ContainerDumpTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ContainerDumpTest";

/// `static::getContainer()->has($id)`.
fn has(case: &Case, id: &str) -> bool {
    let Value::Object(container) = case.get_container().expect("getContainer") else {
        panic!("the test container is an object");
    };
    match container
        .call_method("has", &[Value::from(id)])
        .expect("has")
        .unwrap_or_else(|e| panic!("has({id}): {e:?}"))
    {
        Value::Bool(has) => has,
        other => panic!("has({id}): {other:?}"),
    }
}

/// `$this->createClient(['test_case' => 'ContainerDump', 'root_config' =>
/// 'config.yml'] + $options)`, then the assertion.
fn test(name: &str, debug: Option<bool>, recording: &str) {
    assert!(
        !data("ContainerDump").expect("recorded")["kernels"][recording]["booted"].is_null(),
        "PHP booted {recording}"
    );
    with_test_case(CLASS, name, |case| {
        let mut options = php_array!["test_case" => "ContainerDump", "root_config" => "config.yml"];
        if let Some(debug) = debug {
            options.insert("debug", Value::Bool(debug));
        }
        case.create_client(&options, &PhpArray::new())
            .expect("createClient");

        assert!(has(case, "serializer"));
    });
}

#[test]
fn testContainerCompilationInDebug() {
    test("testContainerCompilationInDebug", None, "config.yml debug");
}

#[test]
fn testContainerCompilation() {
    test("testContainerCompilation", Some(false), "config.yml");
}

//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\BundlePathsTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `BundlePaths`
//! test case (`functional_app`): `FrameworkBundle`, `TwigBundle`,
//! `ModernBundle` and `LegacyBundle` (`functional_bundle_paths`). What
//! the tests check is also compared with PHP's
//! (`data/functional/BundlePaths.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/BundlePathsTest.php
#![allow(non_snake_case)]

use std::path::Path;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::command::assets_install_command::AssetsInstallCommand;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::WebTestCase;
use serde_json::Value as Json;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_filesystem::{Filesystem, php};
use symfony_serializer::Context;
use symfony_serializer::component_object::ComponentObject;
use symfony_validator::dependency_injection::validator_services::ValidatorObject;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::validator::ValidatorInterface;

use super::functional_app::{AbstractWebTestCase, data, with_test_case};
use super::functional_bundle_paths::{
    LEGACY_PERSON, MODERN_PERSON, declare_people, person, register_templates,
};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\BundlePathsTest";

/// What PHP gave for `bundle` (`Legacy` or `Modern`).
fn recorded(bundle: &str) -> &'static Json {
    &data("BundlePaths").expect("recorded")["kernels"]["config.yml"]["bundle_paths"]["bundles"]
        [bundle]
}

/// `static::bootKernel(['test_case' => 'BundlePaths'])`, then the
/// service `id` of `static::getContainer()`.
fn service(case: &WebTestCase<AbstractWebTestCase>, id: &str) -> Value {
    declare_people();
    case.boot_kernel(&php_array!["test_case" => "BundlePaths"])
        .expect("bootKernel");
    let container = case.get_container().expect("getContainer");
    let Value::Object(container) = container else {
        panic!("the test container is an object");
    };
    container
        .call_method("get", &[Value::from(id)])
        .expect("get()")
        .expect("the service")
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    let Value::Object(object) = object else {
        panic!("{method}() on a non-object");
    };
    object
        .call_method(method, arguments)
        .unwrap_or_else(|| panic!("no method {method}()"))
        .unwrap_or_else(|e| panic!("{method}(): {e:?}"))
}

#[test]
fn testBundlePublicDir() {
    with_test_case(CLASS, "testBundlePublicDir", |case| {
        declare_people();
        case.boot_kernel(&php_array!["test_case" => "BundlePaths"])
            .expect("bootKernel");
        let kernel = case.kernel().expect("static::$kernel");
        let fs = Filesystem::new();
        let project_dir = fs
            .tempnam(&php::sys_get_temp_dir(), b"sf_bundle_paths_")
            .expect("tempnam");
        let path = |suffix: &str| {
            let mut path = project_dir.clone();
            path.extend_from_slice(suffix.as_bytes());
            path
        };

        fs.remove(&[&project_dir]).expect("remove");
        fs.mkdir(&path("/public"), 0o777).expect("mkdir");
        let mut application = Application::new(kernel).expect("new Application");
        application
            .add_command(
                AssetsInstallCommand::command(fs, &String::from_utf8_lossy(&project_dir))
                    .expect("new AssetsInstallCommand"),
            )
            .expect("addCommand");
        let mut tester =
            CommandTester::new(application.find("assets:install").expect("assets:install"));
        let target = String::from_utf8_lossy(&path("/public")).into_owned();
        tester
            .execute(php_array!["target" => target], ExecuteOptions::default())
            .expect("execute");
        let exit_code = tester.get_status_code().expect("the status code");

        assert_eq!(0, exit_code);
        assert!(
            Path::new(&*String::from_utf8_lossy(&path(
                "/public/bundles/modern/modern.css"
            )))
            .exists()
        );
        assert!(
            Path::new(&*String::from_utf8_lossy(&path(
                "/public/bundles/legacy/legacy.css"
            )))
            .exists()
        );

        let recorded = &data("BundlePaths").expect("recorded")["kernels"]["config.yml"]["bundle_paths"]
            ["assets_install"];
        assert_eq!(recorded["status"], 0);
        let mut display = recorded["display"]
            .as_str()
            .expect("the display")
            .to_owned();
        if cfg!(windows) {
            // recorded on Linux; the command writes "OK" for its check mark
            // on Windows, so the first column is one character wider
            display = display
                .replace(" --- ", " ---- ")
                .replace("      Bundle", "       Bundle")
                .replace('\u{2714}', "OK");
        }
        assert_eq!(display, tester.get_display(false).expect("the display"));

        fs.remove(&[&project_dir]).expect("remove");
    });
}

#[test]
fn testBundleTranslationsDir() {
    with_test_case(CLASS, "testBundleTranslationsDir", |case| {
        let translator = service(case, "translator.alias");

        for bundle in ["Legacy", "Modern"] {
            let domain = bundle.to_ascii_lowercase();
            let translated = call(
                &translator,
                "trans",
                &[
                    Value::from("ok_label"),
                    Value::Array(PhpArray::new()),
                    Value::from(domain.as_str()),
                ],
            );
            assert_eq!(Value::from("OK"), translated);
            assert_eq!(recorded(bundle)["trans"], "OK");
        }
    });
}

/// `$bundlesMetadata[$bundle]['path']` of the booted kernel.
fn bundle_path(case: &WebTestCase<AbstractWebTestCase>, bundle: &str) -> Value {
    let container = case.get_container().expect("getContainer");
    let Value::Object(container) = container else {
        panic!("the test container is an object");
    };
    let metadata = container
        .call_method("getParameter", &[Value::from("kernel.bundles_metadata")])
        .expect("getParameter()")
        .expect("kernel.bundles_metadata");
    let Value::Array(metadata) = metadata else {
        panic!("kernel.bundles_metadata is an array");
    };
    let Some(Value::Array(bundle)) = metadata.get(&bundle.into()) else {
        panic!("no metadata for {bundle}");
    };
    bundle.get(&"path".into()).cloned().expect("path")
}

fn concat(path: &Value, suffix: &str) -> Value {
    let mut path = path.to_php_string().expect("a path").as_bytes().to_vec();
    path.extend_from_slice(suffix.as_bytes());
    Value::String(path.into())
}

#[test]
fn testBundleTwigTemplatesDir() {
    register_templates();
    with_test_case(CLASS, "testBundleTwigTemplatesDir", |case| {
        let twig = service(case, "twig.alias");
        let loader = call(&twig, "getLoader", &[]);

        for (bundle, namespace, dir) in [
            ("LegacyBundle", "Legacy", "/Resources/views"),
            ("ModernBundle", "Modern", "/templates"),
        ] {
            let expected = Value::Array(PhpArray::list([concat(&bundle_path(case, bundle), dir)]));
            assert!(expected.identical(&call(&loader, "getPaths", &[Value::from(namespace)])));
            let rendered = call(
                &twig,
                "render",
                &[Value::from(format!("@{namespace}/index.html.twig"))],
            );
            assert_eq!(Value::from("OK\n"), rendered);
            assert_eq!(recorded(namespace)["render"], "OK\n");
        }
    });
}

#[test]
fn testBundleValidationConfigDir() {
    with_test_case(CLASS, "testBundleValidationConfigDir", |case| {
        let validator =
            ValidatorObject::of(&service(case, "validator.alias")).expect("a validator");

        for (bundle, class) in [("Legacy", LEGACY_PERSON), ("Modern", MODERN_PERSON)] {
            assert!(validator.has_metadata_for(&Value::from(class)));
            let list = validator
                .validate(&person(class, "john", 5), None, None)
                .expect("validate()");
            assert_eq!(1, list.iter().count());
            let violation = list.get(0).expect("a violation");
            assert_eq!(
                "This value should be greater than 18.",
                violation.get_message().to_php_string().to_string_lossy()
            );
            assert_eq!(
                recorded(bundle)["violations"][0][1],
                "This value should be greater than 18."
            );
        }
    });
}

#[test]
fn testBundleSerializationConfigDir() {
    with_test_case(CLASS, "testBundleSerializationConfigDir", |case| {
        let serializer =
            ComponentObject::of(&service(case, "serializer.alias")).expect("a serializer");
        let normalizer = serializer.as_normalizer().expect("a normalizer");

        for (bundle, class) in [("Legacy", LEGACY_PERSON), ("Modern", MODERN_PERSON)] {
            let data = normalizer
                .normalize(&person(class, "john", 5), Some("json"), &Context::new())
                .expect("normalize()");
            // assertEquals(['full_name' => 'john', 'age' => 5], ...)
            let expected = php_array!["full_name" => "john", "age" => 5];
            assert!(loose_equals(&Value::Array(expected), &data), "{data:?}");
            assert_eq!(recorded(bundle)["normalized"]["full_name"], "john");
        }
    });
}

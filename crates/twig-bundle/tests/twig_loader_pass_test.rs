//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\Compiler\TwigLoaderPassTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/Compiler/TwigLoaderPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::TwigLoaderPass;
use php2rs_rustfony_twig_bundle::register_classes;
use php2rs_rustfony_twig_bundle::resources::config::{CONFIG_DIR, php_files};
use rstest::rstest;
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::loader::{PhpFileLoader, shared};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference,
};
use symfony_twig_bridge::service::{ArrayLoaderObject, CHAIN_LOADER, FILESYSTEM_LOADER};

const ARRAY_LOADER: &str = "Twig\\Loader\\ArrayLoader";

/// `setUp()`: the builder, the chain loader and the pass.
fn set_up() -> (ContainerBuilder, Definition, TwigLoaderPass) {
    let mut builder = ContainerBuilder::new();
    builder.register("twig", None).unwrap();
    let chain_loader = Definition::new(Some("loader"), PhpArray::new());
    (builder, chain_loader, TwigLoaderPass::new())
}

/// `[$calls[$i][0], (string) $calls[$i][1][0]]`.
fn call(definition: &Definition, i: i64) -> (String, String) {
    let calls = definition.method_calls();
    let call = calls.get(&Key::Int(i)).and_then(Value::as_array).unwrap();
    let method = call
        .get(&Key::Int(0))
        .and_then(Value::as_string)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let reference = call
        .get(&Key::Int(1))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::Int(0)))
        .and_then(Reference::from_value)
        .unwrap()
        .to_string();
    (method, reference)
}

#[test]
fn testMapperPassWithOneTaggedLoader() {
    let (mut builder, _, mut pass) = set_up();
    builder
        .register("test_loader_1", None)
        .unwrap()
        .add_tag("twig.loader", PhpArray::new());

    pass.process(&mut builder).unwrap();

    assert_eq!(
        "test_loader_1",
        builder.get_alias("twig.loader").unwrap().to_string()
    );
}

#[test]
fn testMapperPassWithTwoTaggedLoaders() {
    let (mut builder, chain_loader, mut pass) = set_up();
    builder
        .set_definition("twig.loader.chain", chain_loader.clone())
        .unwrap();
    builder
        .register("test_loader_1", None)
        .unwrap()
        .add_tag("twig.loader", PhpArray::new());
    builder
        .register("test_loader_2", None)
        .unwrap()
        .add_tag("twig.loader", PhpArray::new());

    pass.process(&mut builder).unwrap();

    assert_eq!(
        "twig.loader.chain",
        builder.get_alias("twig.loader").unwrap().to_string()
    );
    assert_eq!(2, chain_loader.method_calls().len());
    let (method0, reference0) = call(&chain_loader, 0);
    let (method1, reference1) = call(&chain_loader, 1);
    assert_eq!("addLoader", method0);
    assert_eq!("addLoader", method1);
    assert_eq!("test_loader_1", reference0);
    assert_eq!("test_loader_2", reference1);
}

#[test]
fn testMapperPassWithTwoTaggedLoadersWithPriority() {
    let (mut builder, chain_loader, mut pass) = set_up();
    builder
        .set_definition("twig.loader.chain", chain_loader.clone())
        .unwrap();
    builder
        .register("test_loader_1", None)
        .unwrap()
        .add_tag("twig.loader", php_array!["priority" => 100]);
    builder
        .register("test_loader_2", None)
        .unwrap()
        .add_tag("twig.loader", php_array!["priority" => 200]);

    pass.process(&mut builder).unwrap();

    assert_eq!(
        "twig.loader.chain",
        builder.get_alias("twig.loader").unwrap().to_string()
    );
    assert_eq!(2, chain_loader.method_calls().len());
    let (method0, reference0) = call(&chain_loader, 0);
    let (method1, reference1) = call(&chain_loader, 1);
    assert_eq!("addLoader", method0);
    assert_eq!("addLoader", method1);
    assert_eq!("test_loader_2", reference0);
    assert_eq!("test_loader_1", reference1);
}

#[test]
fn testMapperPassWithZeroTaggedLoaders() {
    let (mut builder, _, mut pass) = set_up();
    let error = pass.process(&mut builder).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::Logic),
        "a LogicException: {error:?}"
    );
}

/// `\\dirname(__DIR__, 2).\\DIRECTORY_SEPARATOR.'Fixtures'`.
const PROJECT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// The classes of the services, with an `ArrayLoader`.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class(ARRAY_LOADER).with_constructor(|_| Ok(ArrayLoaderObject::value(&[]))),
    );
    Arc::new(registry)
}

#[rstest]
#[case(false)]
#[case(true)]
fn testDebugCommandFindsFilesystemLoaders(#[case] decorate_loader: bool) {
    let (mut builder, _, mut pass) = set_up();
    builder.set_class_registry(classes());
    builder
        .set_parameter("kernel.project_dir", PROJECT_DIR)
        .unwrap();
    builder
        .set_parameter("kernel.bundles_metadata", PhpArray::new())
        .unwrap();
    builder
        .set_parameter("twig.default_path", Value::Null)
        .unwrap();
    builder
        .register("twig", Some("Twig\\Environment"))
        .unwrap()
        .set_arguments(php_array![Value::from(Reference::new("twig.loader"))]);
    builder
        .register("twig.loader.chain", Some(CHAIN_LOADER))
        .unwrap();
    let filesystem_loader = |path: &str| php_array![php_array![path], PROJECT_DIR];
    builder
        .register("filesystem_loader", Some(FILESYSTEM_LOADER))
        .unwrap()
        .set_arguments(filesystem_loader("templates/Foo"))
        .add_tag("twig.loader", PhpArray::new());
    builder
        .register("priority_filesystem_loader", Some(FILESYSTEM_LOADER))
        .unwrap()
        .set_arguments(filesystem_loader("templates/BarBundle/Resources/views"))
        .add_tag("twig.loader", php_array!["priority" => 100]);
    builder
        .register("array_loader", Some(ARRAY_LOADER))
        .unwrap()
        .add_tag("twig.loader", PhpArray::new());

    if decorate_loader {
        builder
            .register("decorated_loader", Some(CHAIN_LOADER))
            .unwrap()
            .set_decorated_service(Some("twig.loader"), None, 0, InvalidBehavior::Exception)
            .unwrap()
            .set_arguments(php_array![php_array![Value::from(Reference::new(
                "decorated_loader.inner"
            ))]]);
    }

    let builder = shared(builder);
    let dir = format!("vendor://{CONFIG_DIR}");
    let locator = Arc::new(FileLocator::new([dir.as_bytes()]));
    let loader = PhpFileLoader::new(builder.clone(), locator, None, false);
    for (path, php) in php_files() {
        loader.register(&path, php);
    }
    loader.load(&Value::from("console.php"), None).unwrap();

    let this = Arc::downgrade(&builder);
    let mut builder = builder.lock().unwrap();
    builder.set_shared(this);
    builder
        .get_definition("twig.command.debug")
        .unwrap()
        .set_public(true);
    pass.process(&mut builder).unwrap();
    builder.compile(false).unwrap();

    let command = builder
        .get("twig.command.debug", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    drop(builder);
    let mut tester = CommandTester::new(SharedCommand::from_value(&command).unwrap());
    let options = ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    };
    let status = tester.execute(php_array!["name" => "index.html.twig"], options);
    assert_eq!(0, status.unwrap());
    let display = tester.get_display(false).unwrap().replace('\\', "/");
    assert!(
        display.contains("[OK] templates/BarBundle/Resources/views/index.html.twig"),
        "{display}"
    );
    assert!(
        display.contains("* templates/Foo/index.html.twig"),
        "{display}"
    );
}

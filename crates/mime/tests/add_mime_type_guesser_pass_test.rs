//! Port of Symfony\Component\Mime\Tests\DependencyInjection\AddMimeTypeGuesserPassTest.php.
//!
//! Upstream: symfony/mime Tests/DependencyInjection/AddMimeTypeGuesserPassTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_mime::dependency_injection::AddMimeTypeGuesserPass;
use symfony_dependency_injection::compiler::{CompilerPassInterface as _, Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const FILEINFO_MIME_TYPE_GUESSER: &str = "Symfony\\Component\\Mime\\FileinfoMimeTypeGuesser";
const MIME_TYPES: &str = "Symfony\\Component\\Mime\\MimeTypes";

#[test]
fn testTags() {
    let mut container = ContainerBuilder::new();
    container
        .add_compiler_pass(
            Pass::new(AddMimeTypeGuesserPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();

    let definition = Definition::new(Some(FILEINFO_MIME_TYPE_GUESSER), PhpArray::new());
    definition.add_argument(Value::from("/path/to/magic/file"));
    definition.add_tag("mime.mime_type_guesser", PhpArray::new());
    definition.set_public(true);
    container
        .set_definition("some_mime_type_guesser", definition)
        .unwrap();
    container
        .register("mime_types", Some(MIME_TYPES))
        .unwrap()
        .set_public(true);
    container.compile(false).unwrap();

    let router = container.get_definition("mime_types").unwrap();
    let calls = router.method_calls();
    assert_eq!(1, calls.len());
    let Value::Array(call) = calls.get(&Key::Int(0)).unwrap() else {
        panic!("a call is an array");
    };
    assert_eq!(
        &Value::from("registerGuesser"),
        call.get(&Key::Int(0)).unwrap()
    );
    let Value::Array(arguments) = call.get(&Key::Int(1)).unwrap() else {
        panic!("the call's arguments are an array");
    };
    assert_eq!(
        Some(&Reference::new("some_mime_type_guesser")),
        Reference::from_value(arguments.get(&Key::Int(0)).unwrap())
    );
}

#[test]
fn testMimeTypesIsMadePublicWhenGuessersAreTagged() {
    let mut container = ContainerBuilder::new();

    let guesser = Definition::new(Some(FILEINFO_MIME_TYPE_GUESSER), PhpArray::new());
    guesser.add_tag("mime.mime_type_guesser", PhpArray::new());
    container
        .set_definition("some_mime_type_guesser", guesser)
        .unwrap();
    container.register("mime_types", Some(MIME_TYPES)).unwrap();

    AddMimeTypeGuesserPass::new()
        .process(&mut container)
        .unwrap();

    assert!(container.get_definition("mime_types").unwrap().is_public());
}

#[test]
fn testMimeTypesStaysPrivateWhenNoGuesserIsTagged() {
    let mut container = ContainerBuilder::new();
    container.register("mime_types", Some(MIME_TYPES)).unwrap();

    AddMimeTypeGuesserPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!container.get_definition("mime_types").unwrap().is_public());
}

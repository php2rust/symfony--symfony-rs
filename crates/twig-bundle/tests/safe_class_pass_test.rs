//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\Compiler\SafeClassPassTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/Compiler/SafeClassPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::SafeClassPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, ErrorKind};

const ESCAPER_RUNTIME: &str = "Twig\\Runtime\\EscaperRuntime";
const STD_CLASS: &str = "stdClass";

/// `setUp()`: the container, with the escaper runtime, and the pass.
fn set_up() -> (ContainerBuilder, SafeClassPass) {
    let mut container = ContainerBuilder::new();
    container
        .register("twig.runtime.escaper", Some(ESCAPER_RUNTIME))
        .unwrap();
    (container, SafeClassPass::new())
}

/// `register('my_class')->setClass(\stdClass::class)` with a
/// `twig.safe_class` resource tag per attribute set.
fn my_class(container: &mut ContainerBuilder, tags: &[PhpArray]) {
    let definition = container.register("my_class", None).unwrap();
    definition.set_class(Some(STD_CLASS));
    for attributes in tags {
        definition.add_resource_tag("twig.safe_class", attributes.clone());
    }
}

/// `['addSafeClass', [\stdClass::class, $strategies]]`.
fn safe_class_call(strategies: &[&str]) -> Value {
    Value::Array(php_array![
        "addSafeClass",
        php_array![
            STD_CLASS,
            PhpArray::list(strategies.iter().map(|s| Value::from(*s)))
        ],
    ])
}

/// `getMethodCalls()` of the escaper.
fn escaper_calls(container: &ContainerBuilder) -> PhpArray {
    container
        .get_definition("twig.runtime.escaper")
        .unwrap()
        .method_calls()
}

/// `assertSame([...], getMethodCalls())` with one call.
fn assert_single_call(container: &ContainerBuilder, strategies: &[&str]) {
    assert_eq!(
        PhpArray::list([safe_class_call(strategies)]),
        escaper_calls(container)
    );
}

/// Processes and expects an `InvalidArgumentException` whose message
/// contains `message`.
fn assert_throws(container: &mut ContainerBuilder, pass: &mut SafeClassPass, message: &str) {
    let error = pass.process(container).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::InvalidArgument),
        "an InvalidArgumentException: {error:?}"
    );
    assert!(
        error.message().contains(message),
        "{:?} contains {message:?}",
        error.message()
    );
}

const NOT_A_LIST: &str = "The \"strategy\" attribute of the \"twig.safe_class\" tag on \"my_class\" must be a string or a list of strings.";

#[test]
fn testSafeClassWithStringStrategy() {
    let (mut container, mut pass) = set_up();
    my_class(&mut container, &[php_array!["strategy" => "html"]]);
    pass.process(&mut container).unwrap();
    assert_single_call(&container, &["html"]);
}

#[test]
fn testSafeClassWithArrayStrategy() {
    let (mut container, mut pass) = set_up();
    my_class(
        &mut container,
        &[php_array!["strategy" => php_array!["html", "js"]]],
    );
    pass.process(&mut container).unwrap();
    assert_single_call(&container, &["html", "js"]);
}

#[test]
fn testSafeClassWithMultipleTags() {
    let (mut container, mut pass) = set_up();
    my_class(
        &mut container,
        &[
            php_array!["strategy" => "html"],
            php_array!["strategy" => "js"],
        ],
    );
    pass.process(&mut container).unwrap();
    let calls = escaper_calls(&container);
    assert!(calls.values().any(|c| *c == safe_class_call(&["html"])));
    assert!(calls.values().any(|c| *c == safe_class_call(&["js"])));
}

#[test]
fn testSafeClassWithAllSentinel() {
    let (mut container, mut pass) = set_up();
    my_class(&mut container, &[php_array!["strategy" => "all"]]);
    pass.process(&mut container).unwrap();
    assert_single_call(&container, &["all"]);
}

#[test]
fn testSafeClassWithCustomStrategy() {
    let (mut container, mut pass) = set_up();
    my_class(&mut container, &[php_array!["strategy" => "markdown"]]);
    pass.process(&mut container).unwrap();
    assert_single_call(&container, &["markdown"]);
}

#[test]
fn testThrowsOnMissingStrategy() {
    let (mut container, mut pass) = set_up();
    my_class(&mut container, &[PhpArray::new()]);
    assert_throws(&mut container, &mut pass, NOT_A_LIST);
}

#[test]
fn testThrowsOnInvalidStrategy() {
    let (mut container, mut pass) = set_up();
    my_class(&mut container, &[php_array!["strategy" => 123]]);
    assert_throws(&mut container, &mut pass, NOT_A_LIST);
}

#[test]
fn testThrowsOnMixedStrategyArray() {
    let (mut container, mut pass) = set_up();
    my_class(
        &mut container,
        &[php_array!["strategy" => php_array!["html", 123]]],
    );
    assert_throws(&mut container, &mut pass, NOT_A_LIST);
}

#[test]
fn testThrowsOnEmptyStrategyArray() {
    let (mut container, mut pass) = set_up();
    my_class(&mut container, &[php_array!["strategy" => PhpArray::new()]]);
    assert_throws(
        &mut container,
        &mut pass,
        "The \"strategy\" attribute of the \"twig.safe_class\" tag on \"my_class\" must not be empty; use \"all\" to mark the class safe for every strategy.",
    );
}

#[test]
fn testThrowsOnUppercaseStrategy() {
    let (mut container, mut pass) = set_up();
    my_class(&mut container, &[php_array!["strategy" => "JS"]]);
    assert_throws(
        &mut container,
        &mut pass,
        "The \"strategy\" attribute of the \"twig.safe_class\" tag on \"my_class\" contains the invalid strategy \"JS\"",
    );
}

#[test]
fn testDoesNothingWhenNoEscaperService() {
    let mut container = ContainerBuilder::new();
    my_class(&mut container, &[php_array!["strategy" => "html"]]);
    SafeClassPass::new().process(&mut container).unwrap();
    assert!(!container.has_definition("twig.runtime.escaper"));
}

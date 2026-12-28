//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\UnusedTagsPassTest.php.
//!
//! testMissingKnownTags runs only from the symfony/symfony monorepo (it
//! scans every package's sources for the tags they use) and is skipped
//! upstream otherwise; it is `n/a` here.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/UnusedTagsPassTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::UnusedTagsPass;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;

#[test]
fn testProcess() {
    let mut pass = UnusedTagsPass::new();

    let mut container = ContainerBuilder::new();
    container
        .register("foo", None)
        .unwrap()
        .add_tag("kenrel.event_subscriber", PhpArray::new());
    container
        .register("bar", None)
        .unwrap()
        .add_tag("kenrel.event_subscriber", PhpArray::new());

    pass.process(&mut container).unwrap();

    assert_eq!(
        vec![format!(
            "{}: Tag \"kenrel.event_subscriber\" was defined on service(s) \"foo\", \"bar\", but was never used. Did you mean \"kernel.event_subscriber\"?",
            UnusedTagsPass::CLASS
        )],
        container.get_compiler().get_log()
    );
}

//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\AddSecurityVotersPassTest.php.
//!
//! The classes the test names are in the container's class registry:
//! `Voter` (abstract, a `VoterInterface`), `stdClass`, and the two
//! fixture voters with their `#[AsTaggedItem]` priorities.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/AddSecurityVotersPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::compiler::AddSecurityVotersPass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::compiler::{AS_TAGGED_ITEM, CompilerPassInterface};
use symfony_dependency_injection::{ContainerBuilder, Definition, ErrorKind, Reference};

const ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager";
const VOTER: &str = "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\Voter";
const VOTER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface";
const NS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\Compiler\\";

fn voter_with_as_tagged_item() -> String {
    format!("{NS}VoterWithAsTaggedItem")
}

fn voter_with_low_as_tagged_item() -> String {
    format!("{NS}VoterWithLowAsTaggedItem")
}

/// A final voter class with `#[AsTaggedItem(priority: $priority)]`.
fn tagged_voter(name: &str, priority: i64) -> ClassMetadata {
    let mut class = ClassMetadata::class(name).with_interfaces(&[VOTER_INTERFACE]);
    class.is_final = true;
    class.attributes = vec![AttributeMetadata {
        class: AS_TAGGED_ITEM.to_owned(),
        arguments: php_array!["priority" => priority],
    }];
    class
}

/// `new ContainerBuilder()`, with the test's classes.
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(VOTER_INTERFACE));
    registry.add_class(
        ClassMetadata::class(VOTER)
            .with_abstract(true)
            .with_interfaces(&[VOTER_INTERFACE]),
    );
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(ClassMetadata::class(ACCESS_DECISION_MANAGER));
    registry.add_class(tagged_voter(&voter_with_as_tagged_item(), 200));
    registry.add_class(tagged_voter(&voter_with_low_as_tagged_item(), 50));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// `->register('security.access.decision_manager', ...)->addArgument($voters)`.
fn register_decision_manager(container: &mut ContainerBuilder, voters: PhpArray) {
    container
        .register(
            "security.access.decision_manager",
            Some(ACCESS_DECISION_MANAGER),
        )
        .unwrap()
        .add_argument(Value::Array(voters));
}

/// The ids of `security.access.decision_manager`'s first argument.
fn voter_refs(container: &ContainerBuilder) -> Vec<String> {
    let argument = container
        .get_definition("security.access.decision_manager")
        .unwrap()
        .argument(0)
        .unwrap();
    IteratorArgument::from_value(&argument)
        .unwrap()
        .values()
        .values()
        .map(|v| Reference::from_value(v).unwrap().id().to_owned())
        .collect()
}

#[test]
fn testNoVoters() {
    let mut container = container();
    register_decision_manager(&mut container, PhpArray::new());

    let error = AddSecurityVotersPass::new()
        .process(&mut container)
        .unwrap_err();

    assert_eq!(&ErrorKind::Logic, error.kind());
    assert_eq!(
        "No security voters found. You need to tag at least one with \"security.voter\".",
        error.message()
    );
}

#[test]
fn testThatSecurityVotersAreProcessedInPriorityOrder() {
    let mut container = container();
    container.set_parameter("kernel.debug", false).unwrap();
    register_decision_manager(&mut container, PhpArray::new());
    let register = |container: &mut ContainerBuilder, id: &str, attributes: PhpArray| {
        container
            .register(id, Some(VOTER))
            .unwrap()
            .add_tag("security.voter", attributes);
    };
    register(&mut container, "no_prio_service", PhpArray::new());
    register(
        &mut container,
        "lowest_prio_service",
        php_array!["priority" => 100],
    );
    register(
        &mut container,
        "highest_prio_service",
        php_array!["priority" => 200],
    );
    register(
        &mut container,
        "zero_prio_service",
        php_array!["priority" => 0],
    );

    AddSecurityVotersPass::new()
        .process(&mut container)
        .unwrap();

    let refs = voter_refs(&container);
    assert_eq!("highest_prio_service", refs[0]);
    assert_eq!("lowest_prio_service", refs[1]);
    assert_eq!(4, refs.len());
}

/// The two voter definitions, tagged, and the decision manager with them.
fn two_voters(container: &mut ContainerBuilder) {
    let voter_def1 = Definition::new(Some(VOTER), PhpArray::new());
    voter_def1.add_tag("security.voter", PhpArray::new());
    container
        .set_definition("voter1", voter_def1.clone())
        .unwrap();

    let voter_def2 = Definition::new(Some(VOTER), PhpArray::new());
    voter_def2.add_tag("security.voter", PhpArray::new());
    container
        .set_definition("voter2", voter_def2.clone())
        .unwrap();

    register_decision_manager(
        container,
        PhpArray::list([Value::from(voter_def1), Value::from(voter_def2)]),
    );
}

#[test]
fn testThatVotersAreTraceableInDebugMode() {
    let mut container = container();
    two_voters(&mut container);
    container.set_parameter("kernel.debug", true).unwrap();

    AddSecurityVotersPass::new()
        .process(&mut container)
        .unwrap();

    for voter in ["voter1", "voter2"] {
        let def = container
            .get_definition(&format!(".debug.security.voter.{voter}"))
            .unwrap();
        assert!(
            def.decorated_service().is_none(),
            "{voter}: should not be decorated"
        );
        let argument = def.argument(0).unwrap();
        assert_eq!(
            voter,
            Reference::from_value(&argument).unwrap().id(),
            "{voter}: wrong argument"
        );
    }

    let voters = container
        .find_tagged_service_ids("security.voter", false)
        .unwrap();
    assert_eq!(2, voters.len(), "Incorrect count of voters");
}

#[test]
fn testThatVotersAreNotTraceableWithoutDebugMode() {
    let mut container = container();
    container.set_parameter("kernel.debug", false).unwrap();
    two_voters(&mut container);

    AddSecurityVotersPass::new()
        .process(&mut container)
        .unwrap();

    assert!(
        !container.has("debug.security.voter.voter1"),
        "voter1 should not be traced"
    );
    assert!(
        !container.has("debug.security.voter.voter2"),
        "voter2 should not be traced"
    );
}

#[test]
fn testVoterMissingInterface() {
    let mut container = container();
    container.set_parameter("kernel.debug", false).unwrap();
    register_decision_manager(&mut container, PhpArray::new());
    container
        .register("without_interface", Some("stdClass"))
        .unwrap()
        .add_tag("security.voter", PhpArray::new());

    let error = AddSecurityVotersPass::new()
        .process(&mut container)
        .unwrap_err();

    assert_eq!(&ErrorKind::Logic, error.kind());
    assert_eq!(
        "\"stdClass\" must implement the \"Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface\" when used as a voter.",
        error.message()
    );
}

#[test]
fn testVotersWithAsTaggedItemAndTagPriorities() {
    let mut container = container();
    container.set_parameter("kernel.debug", false).unwrap();
    register_decision_manager(&mut container, PhpArray::new());

    // Voter with AsTaggedItem attribute priority (highest)
    container
        .register("voter_with_attribute", Some(&voter_with_as_tagged_item()))
        .unwrap()
        .set_autoconfigured(true)
        .add_tag("security.voter", PhpArray::new());
    // Voter with tag-based priority (middle)
    container
        .register("voter_with_tag", Some(VOTER))
        .unwrap()
        .add_tag("security.voter", php_array!["priority" => 100]);
    // Voter with AsTaggedItem attribute priority (lowest)
    container
        .register(
            "voter_with_low_attribute",
            Some(&voter_with_low_as_tagged_item()),
        )
        .unwrap()
        .set_autoconfigured(true)
        .add_tag("security.voter", PhpArray::new());

    AddSecurityVotersPass::new()
        .process(&mut container)
        .unwrap();

    // Priority order: 200 (attribute) > 100 (tag) > 50 (attribute)
    assert_eq!(
        vec![
            "voter_with_attribute",
            "voter_with_tag",
            "voter_with_low_attribute"
        ],
        voter_refs(&container)
    );
}

#[test]
fn testExplicitTagPriorityTakesPrecedenceOverAsTaggedItem() {
    let mut container = container();
    container.set_parameter("kernel.debug", false).unwrap();
    register_decision_manager(&mut container, PhpArray::new());

    // VoterWithAsTaggedItem declares priority 200 via the attribute, but
    // the explicit tag priority 10 must win.
    container
        .register("voter_explicit_low", Some(&voter_with_as_tagged_item()))
        .unwrap()
        .set_autoconfigured(true)
        .add_tag("security.voter", php_array!["priority" => 10]);
    container
        .register("voter_plain_high", Some(VOTER))
        .unwrap()
        .add_tag("security.voter", php_array!["priority" => 100]);

    AddSecurityVotersPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        vec!["voter_plain_high", "voter_explicit_low"],
        voter_refs(&container)
    );
}

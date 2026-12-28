//! Upstream: symfony/workflow Tests/DependencyInjection/WorkflowGuardListenerPassTest.php

use php2rs_rustfony_workflow::dependency_injection::WorkflowGuardListenerPass;
use rstest::{fixture, rstest};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, ErrorKind};

const TOKEN_STORAGE_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface";
const AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface";
const TRUST_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface";
const ROLE_HIERARCHY: &str = "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy";
const VALIDATOR_INTERFACE: &str = "Symfony\\Component\\Validator\\Validator\\ValidatorInterface";

/// `setUp()`: the container.
#[fixture]
fn container() -> ContainerBuilder {
    ContainerBuilder::new()
}

/// Registers the services `services` (`[id, class]`) and sets
/// `workflow.has_guard_listeners`.
fn with_services(container: &mut ContainerBuilder, services: &[(&str, &str)]) {
    container
        .set_parameter("workflow.has_guard_listeners", true)
        .unwrap();
    for (id, class) in services {
        container.register(id, Some(class)).unwrap();
    }
}

/// `process()` fails with the `LogicException` `message`.
fn assert_logic_exception(container: &mut ContainerBuilder, message: &str) {
    let error = WorkflowGuardListenerPass::new()
        .process(container)
        .expect_err("a LogicException");
    assert_eq!(
        (&ErrorKind::Logic, message.to_owned()),
        (error.kind(), error.message())
    );
}

#[rstest]
fn testNoExeptionIfParameterIsNotSet(mut container: ContainerBuilder) {
    WorkflowGuardListenerPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!container.has_parameter("workflow.has_guard_listeners"));
}

#[rstest]
fn testNoExeptionIfAllDependenciesArePresent(mut container: ContainerBuilder) {
    with_services(
        &mut container,
        &[
            ("security.token_storage", TOKEN_STORAGE_INTERFACE),
            (
                "security.authorization_checker",
                AUTHORIZATION_CHECKER_INTERFACE,
            ),
            (
                "security.authentication.trust_resolver",
                TRUST_RESOLVER_INTERFACE,
            ),
            ("security.role_hierarchy", ROLE_HIERARCHY),
            ("validator", VALIDATOR_INTERFACE),
        ],
    );

    WorkflowGuardListenerPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!container.has_parameter("workflow.has_guard_listeners"));
}

#[rstest]
fn testExceptionIfTheTokenStorageServiceIsNotPresent(mut container: ContainerBuilder) {
    with_services(
        &mut container,
        &[
            (
                "security.authorization_checker",
                AUTHORIZATION_CHECKER_INTERFACE,
            ),
            (
                "security.authentication.trust_resolver",
                TRUST_RESOLVER_INTERFACE,
            ),
            ("security.role_hierarchy", ROLE_HIERARCHY),
        ],
    );

    assert_logic_exception(
        &mut container,
        "The \"security.token_storage\" service is needed to be able to use the workflow guard listener.",
    );
}

#[rstest]
fn testExceptionIfTheAuthorizationCheckerServiceIsNotPresent(mut container: ContainerBuilder) {
    with_services(
        &mut container,
        &[
            ("security.token_storage", TOKEN_STORAGE_INTERFACE),
            (
                "security.authentication.trust_resolver",
                TRUST_RESOLVER_INTERFACE,
            ),
            ("security.role_hierarchy", ROLE_HIERARCHY),
        ],
    );

    assert_logic_exception(
        &mut container,
        "The \"security.authorization_checker\" service is needed to be able to use the workflow guard listener.",
    );
}

#[rstest]
fn testExceptionIfTheAuthenticationTrustResolverServiceIsNotPresent(
    mut container: ContainerBuilder,
) {
    with_services(
        &mut container,
        &[
            ("security.token_storage", TOKEN_STORAGE_INTERFACE),
            (
                "security.authorization_checker",
                AUTHORIZATION_CHECKER_INTERFACE,
            ),
            ("security.role_hierarchy", ROLE_HIERARCHY),
        ],
    );

    assert_logic_exception(
        &mut container,
        "The \"security.authentication.trust_resolver\" service is needed to be able to use the workflow guard listener.",
    );
}

#[rstest]
fn testExceptionIfTheRoleHierarchyServiceIsNotPresent(mut container: ContainerBuilder) {
    with_services(
        &mut container,
        &[
            ("security.token_storage", TOKEN_STORAGE_INTERFACE),
            (
                "security.authorization_checker",
                AUTHORIZATION_CHECKER_INTERFACE,
            ),
            (
                "security.authentication.trust_resolver",
                TRUST_RESOLVER_INTERFACE,
            ),
        ],
    );

    assert_logic_exception(
        &mut container,
        "The \"security.role_hierarchy\" service is needed to be able to use the workflow guard listener.",
    );
}

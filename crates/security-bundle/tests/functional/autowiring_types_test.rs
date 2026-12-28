//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\AutowiringTypesTest.php.
//!
//! The classes `AutowiredServices` received are also compared with PHP's
//! (`data/functional/AutowiringTypesTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/AutowiringTypesTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;

use super::app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\AutowiringTypesTest";

/// `AccessDecisionManager::class`.
const ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager";

/// `TraceableAccessDecisionManager::class`.
const TRACEABLE_ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\TraceableAccessDecisionManager";

/// `static::bootKernel(['debug' => $debug])` (`createKernel()` adds the
/// test case), then `static::getContainer()
/// ->get('test.autowiring_types.autowired_services')
/// ->getAccessDecisionManager()`.
fn access_decision_manager(case: &Case, debug: bool) -> Value {
    case.boot_kernel(&php_array!["test_case" => "AutowiringTypes", "debug" => debug])
        .expect("bootKernel");
    let services = case
        .with_test_container(|container| {
            container.get(
                "test.autowiring_types.autowired_services",
                InvalidBehavior::Exception,
            )
        })
        .expect("getContainer")
        .expect("the service");
    let Value::Object(services) = services else {
        panic!("AutowiredServices is an object");
    };
    services
        .call_method("getAccessDecisionManager", &[])
        .expect("getAccessDecisionManager()")
        .expect("the manager")
}

/// `$value instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    matches!(value, Value::Object(object) if object.class().eq_ignore_ascii_case(class) || object.instance_of(class))
}

/// `get_class($value)`.
fn class(value: &Value) -> String {
    let Value::Object(object) = value else {
        panic!("an object: {value:?}");
    };
    object.class().to_owned()
}

#[test]
fn testAccessDecisionManagerAutowiring() {
    with_test_case(CLASS, "testAccessDecisionManagerAutowiring", |case| {
        let manager = access_decision_manager(case, false);
        assert!(
            instance_of(&manager, ACCESS_DECISION_MANAGER),
            "The security.access.decision_manager service should be injected in debug mode"
        );

        let manager = access_decision_manager(case, true);
        assert!(
            instance_of(&manager, TRACEABLE_ACCESS_DECISION_MANAGER),
            "The debug.security.access.decision_manager service should be injected in non-debug mode"
        );
    });
}

#[test]
fn the_classes_are_php_s() {
    with_test_case(CLASS, "recorded", |case| {
        let kernels = &data(CLASS).expect("recorded")["kernels"];
        for (key, debug) in [("config.yml", false), ("config.yml debug", true)] {
            assert_eq!(
                kernels[key]["access_decision_manager"].as_str(),
                Some(class(&access_decision_manager(case, debug)).as_str()),
                "{key}"
            );
        }
    });
}

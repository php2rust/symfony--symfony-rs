//! Port of `Tests/Security/UserAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Security/UserAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, php_array};
use php2rs_rustfony_security_bundle::security::user_authenticator::USER_AUTHENTICATOR;
use php2rs_rustfony_security_bundle::security::{
    FirewallContextInterface, FirewallContextLocator, FirewallMap, UserAuthenticator,
};
use php2rs_rustfony_security_bundle::services::ServiceObject;
use rstest::rstest;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::authentication::{AuthenticatorInterface, UserAuthenticatorInterface};
use symfony_security_http::authenticator::HttpBasicAuthenticator;

/// `new Container()`: no context.
struct NoContexts;

impl FirewallContextLocator for NoContexts {
    fn get(&self, context_id: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        Err(Arc::new(Error::php(
            "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
            format!("You have requested a non-existent service \"{context_id}\"."),
        )))
    }
}

#[rstest]
fn testThrowsLogicExceptionIfCurrentRequestIsNull() {
    let container = Arc::new(ServiceLocator::new(Vec::new()));
    let firewall_map = Arc::new(FirewallMap::new(Arc::new(NoContexts), Vec::new()));
    let request_stack = RequestStack::default();
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some("username"), Some("password"), Vec::new(), true).unwrap());
    let user_provider = Arc::new(InMemoryUserProvider::new(&PhpArray::new()).unwrap());
    let authenticator: Arc<dyn AuthenticatorInterface> =
        Arc::new(HttpBasicAuthenticator::new("name", user_provider, None));
    let request = Handle::new(Request::new(Parameters::default()).unwrap());

    let user_authenticator = UserAuthenticator::new(firewall_map, container, request_stack);

    let error = user_authenticator
        .authenticate_user(user, &authenticator, &request, Vec::new(), PhpArray::new())
        .unwrap_err();
    let error = error.downcast_ref::<Error>().expect("a LogicException");
    assert!(error.is_a("\\LogicException"), "{error}");
    assert_eq!(
        "Cannot determine the correct Symfony\\Bundle\\SecurityBundle\\Security\\UserAuthenticator to use: there is no active Request and so, the firewall cannot be determined. Try using a specific Symfony\\Bundle\\SecurityBundle\\Security\\UserAuthenticator service.",
        error.message
    );
}

/// The `security.user_authenticator` service. Not upstream's: PHP's
/// container runs `new UserAuthenticator(...)`.
#[test]
fn the_container_makes_the_user_authenticator() {
    let registry = php2rs_rustfony_security_bundle::run_time_classes();
    let class = registry.class(USER_AUTHENTICATOR).unwrap();
    let constructor = class.constructor.as_ref().unwrap();
    let map = Arc::new(FirewallMap::new(Arc::new(NoContexts), Vec::new()));
    let map = ServiceObject::value(
        "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap",
        &[],
        map,
    );
    let locator = ServiceLocator::new(Vec::new()).into_value();
    let stack = RequestStackObject::value(RequestStack::default());
    let service = constructor
        .call(&php_array![map.clone(), locator.clone(), stack])
        .unwrap();
    assert_eq!(service.debug_type(), USER_AUTHENTICATOR);
    assert!(ServiceObject::<dyn UserAuthenticatorInterface>::of(&service).is_some());

    let refused = constructor.call(&php_array![map, locator, "stack"]);
    assert_eq!(refused.unwrap_err().class(), "TypeError");
}

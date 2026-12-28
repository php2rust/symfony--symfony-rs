//! Port of `Tests/LoginLink/FirewallAwareLoginLinkHandlerTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/LoginLink/FirewallAwareLoginLinkHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{Handle, PhpArray};
use php2rs_rustfony_security_bundle::login_link::FirewallAwareLoginLinkHandler;
use php2rs_rustfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap,
};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use rstest::rstest;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::login_link::{LoginLinkDetails, LoginLinkHandlerInterface};

/// `createMock(LoginLinkHandlerInterface::class)`: records the calls and
/// returns the details and the user.
struct MockLoginLinkHandler {
    link_details: LoginLinkDetails,
    user: UserRef,
    created: Mutex<Vec<(UserRef, Option<RequestHandle>)>>,
    consumed: Mutex<Vec<RequestHandle>>,
}

impl LoginLinkHandlerInterface for MockLoginLinkHandler {
    fn create_login_link(
        &self,
        user: &UserRef,
        request: Option<&RequestHandle>,
        _lifetime: Option<i64>,
        _parameters: &PhpArray,
    ) -> Result<LoginLinkDetails, Error> {
        self.created
            .lock()
            .unwrap()
            .push((Arc::clone(user), request.cloned()));
        Ok(self.link_details.clone())
    }

    fn consume_login_link(&self, request: &RequestHandle) -> Result<UserRef, Error> {
        self.consumed.lock().unwrap().push(request.clone());
        Ok(Arc::clone(&self.user))
    }
}

/// `new Container()` with the firewall's context set.
struct Contexts(String, Arc<dyn FirewallContextInterface>);

impl FirewallContextLocator for Contexts {
    fn get(&self, context_id: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        assert_eq!(self.0, context_id);
        Ok(Arc::clone(&self.1))
    }
}

/// `createFirewallMap($firewallName)`.
fn create_firewall_map(firewall_name: &str) -> Arc<FirewallMap> {
    let context = Arc::new(FirewallContext::new(
        Vec::new(),
        None,
        None,
        Some(Arc::new(FirewallConfig::new(
            firewall_name,
            "user_checker",
            FirewallConfigOptions::default(),
        ))),
    ));
    Arc::new(FirewallMap::new(
        Arc::new(Contexts(firewall_name.to_owned(), context)),
        vec![(firewall_name.to_owned(), None)],
    ))
}

#[rstest]
fn testSuccessfulDecoration() {
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some("John"), Some("password"), Vec::new(), true).unwrap());
    let link_details =
        LoginLinkDetails::new("http://example.com", DateTimeImmutable::now(TimeZone::Utc));
    let request = Handle::new(Request::create("http://example.com/verify").unwrap());

    let firewall_map = create_firewall_map("main_firewall");
    let login_link_handler = Arc::new(MockLoginLinkHandler {
        link_details: link_details.clone(),
        user: Arc::clone(&user),
        created: Mutex::new(Vec::new()),
        consumed: Mutex::new(Vec::new()),
    });
    let handler_value = ServiceObject::value(
        "MockLoginLinkHandler",
        &["Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandlerInterface"],
        Arc::clone(&login_link_handler) as Arc<dyn LoginLinkHandlerInterface>,
    );
    let locator = Arc::new(ServiceLocator::new(vec![(
        "main_firewall".to_owned(),
        LocatorEntry::new(move |_| Ok(handler_value.clone())),
    )]));
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let linker = FirewallAwareLoginLinkHandler::new(firewall_map, locator, request_stack);
    let actual_link_details = linker
        .create_login_link(&user, Some(&request), None, &PhpArray::new())
        .unwrap();
    assert_eq!(link_details.get_url(), actual_link_details.get_url());
    assert_eq!(
        link_details.get_expires_at().format("U.u"),
        actual_link_details.get_expires_at().format("U.u")
    );

    let actual_user = linker.consume_login_link(&request).unwrap();
    assert!(Arc::ptr_eq(&user, &actual_user));

    let created = login_link_handler.created.lock().unwrap();
    assert_eq!(1, created.len());
    assert!(Arc::ptr_eq(&user, &created[0].0));
    assert!(created[0].1.as_ref().expect("a request").same(&request));
    let consumed = login_link_handler.consumed.lock().unwrap();
    assert_eq!(1, consumed.len());
    assert!(consumed[0].same(&request));
}

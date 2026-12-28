//! Port of `Tests/Security/FirewallContextTest.php`.
//!
//! The stubs of `ExceptionListener` and `LogoutListener` are
//! [`StubListener`]s; `assertEquals()` of them is `Arc::ptr_eq`.
//!
//! Upstream: symfony/security-bundle Tests/Security/FirewallContextTest.php

use std::sync::Arc;

use php2rs_rustfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
};
use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::firewall_map::FirewallExceptionListener;

use super::firewall_map_test::StubListener;

#[test]
fn testGetters() {
    let config = Arc::new(FirewallConfig::new(
        "main",
        "user_checker",
        FirewallConfigOptions {
            request_matcher: Some("request_matcher".to_owned()),
            ..FirewallConfigOptions::default()
        },
    ));
    let exception_listener: Arc<dyn FirewallExceptionListener> = Arc::new(StubListener);
    let logout_listener: Arc<dyn FirewallListenerInterface> = Arc::new(StubListener);
    let listeners: Vec<Arc<dyn FirewallListenerInterface>> = vec![Arc::new(StubListener)];

    let context = FirewallContext::new(
        listeners.clone(),
        Some(exception_listener.clone()),
        Some(logout_listener.clone()),
        Some(config.clone()),
    );

    let got = context.get_listeners().unwrap();
    assert_eq!(listeners.len(), got.len());
    assert!(Arc::ptr_eq(&listeners[0], &got[0]));
    assert!(Arc::ptr_eq(
        &exception_listener,
        &context.get_exception_listener().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &logout_listener,
        &context.get_logout_listener().unwrap()
    ));
    assert_eq!(*config, *context.get_config().unwrap());
}

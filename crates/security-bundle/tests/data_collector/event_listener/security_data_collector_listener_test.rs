//! Port of `Tests/DataCollector/EventListener/SecurityDataCollectorListenerTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DataCollector/EventListener/SecurityDataCollectorListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::data_collector::SecurityDataCollector;
use php2rs_rustfony_security_bundle::data_collector::event_listener::SecurityDataCollectorListener;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::DataCollectorInterface as _;
use symfony_http_kernel::profiler::Collector;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_core::user::InMemoryUser;
use symfony_security_http::event::TokenDeauthenticatedEvent;

const PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider";

#[test]
fn testDeauthenticationEventIsForwardedToTheCollector() {
    let collector: Collector = Arc::new(Mutex::new(Box::new(SecurityDataCollector::new(
        Some(Arc::new(TokenStorage::new())),
        None,
        None,
        None,
        None,
        None,
    ))));
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(SecurityDataCollectorListener::new(Arc::clone(
            &collector,
        ))))
        .unwrap();

    let user = InMemoryUser::new(Some("jane"), Some("password"), Vec::new(), true).unwrap();
    let token =
        UsernamePasswordToken::new(Arc::new(user), "main", vec!["ROLE_USER".to_owned()]).unwrap();
    let mut event =
        TokenDeauthenticatedEvent::new(token.into_ref(), Handle::new(Request::default()))
            .with_reason(
                Some("the user has changed".to_owned()),
                vec![PROVIDER.to_owned()],
                None,
            );
    dispatcher.dispatch(&mut event, None).unwrap();

    let mut collector = collector.lock().unwrap();
    let collector = collector
        .as_any_mut()
        .downcast_mut::<SecurityDataCollector>()
        .unwrap();
    collector.collect(&Request::default(), &Response::default(), None);

    let expected: PhpArray = php_array![
        "reason" => "the user has changed",
        "providers" => php_array![PROVIDER],
        "user" => "jane",
    ];
    assert!(Value::Array(expected).identical(&collector.get_deauthentication()));
}
